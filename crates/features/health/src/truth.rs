use prw_pr::pictureshelf::PictureShelf;
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_store::{claimed, door, store};
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::problem::Problem;

const FRESH: i64 = 10 * 60;

struct Said {
    facts: Vec<String>,
    words: String,
}

impl Said {
    fn of_pr(conn: &Db, shelf: &PictureShelf, key: &str, now: i64) -> Option<(&'static str, Said)> {
        let at = keep::Keep::on(conn).picture_at("pr", key).ok().flatten()?;
        let pic = shelf.kept(conn, key)?;
        if now - at > FRESH {
            return None;
        }
        let facts: Vec<&str> = if pic.merged {
            vec!["merged"]
        } else if pic.closed {
            vec!["gone"]
        } else {
            let mut open = vec!["open"];
            open.extend(pic.main_diff.conflicts.then_some("conflicts"));
            open.extend((pic.checks.failing > 0).then_some("failing"));
            open
        };
        let says = |fact: &&str| match *fact {
            "merged" => "merged",
            "gone" => "not open",
            "open" => "open",
            "conflicts" => "conflicts with main",
            _ => "a check failing",
        };
        Some((
            "GitHub",
            Said {
                words: facts.iter().map(says).collect::<Vec<_>>().join(" and "),
                facts: facts.iter().map(std::string::ToString::to_string).collect(),
            },
        ))
    }

    fn of_step(
        conn: &Db,
        _shelf: &PictureShelf,
        key: &str,
        now: i64,
    ) -> Option<(&'static str, Said)> {
        let read: Value = serde_json::from_str(
            &keep::Keep::on(conn)
                .serve_get(claimed::READ)
                .ok()
                .flatten()?,
        )
        .ok()?;
        if now - clock::parse(read["at"].as_str()?)? > FRESH {
            return None;
        }
        let rows = ["rows", "family"]
            .iter()
            .flat_map(|name| read[name].as_array().into_iter().flatten());
        let row = rows.into_iter().find(|row| row["key"] == key)?;
        let category = row["category"].as_str()?;
        let words = row["status"].as_str().unwrap_or(category);
        Some((
            "Jira",
            Said {
                facts: vec![category.into()],
                words: words.into(),
            },
        ))
    }
}

type Facts = fn(&Db, &PictureShelf, &str, i64) -> Option<(&'static str, Said)>;

const SOURCES: [(&str, Facts); 2] = [("pr", Said::of_pr), ("step", Said::of_step)];

pub(crate) struct Truth<'a> {
    pub(crate) state_dir: &'a StateDir,
    pub(crate) registry: &'a Registry,
}

impl Truth<'_> {
    pub(crate) fn truth(&self) -> Vec<Problem> {
        let (state_dir, registry) = (self.state_dir, self.registry);
        let Ok(conn) = store::open(&state_dir.db()) else {
            return Vec::new();
        };
        let now = clock::now();
        let shelf = PictureShelf::new();
        let mut found = Vec::new();
        for (name, facts) in SOURCES {
            let Some(table) = registry.table(name) else {
                continue;
            };
            for kept in door::KeyState::list(&conn, registry, Some(name)).unwrap_or_default() {
                let (Some(allowed), Some(since)) =
                    (table.truth_of(&kept.state), clock::parse(&kept.since))
                else {
                    continue;
                };
                let Some((source, said)) = facts(&conn, &shelf, &kept.key, now) else {
                    continue;
                };
                if now - since <= FRESH
                    || said
                        .facts
                        .iter()
                        .all(|fact| allowed.contains(&fact.as_str()))
                {
                    continue;
                }
                found.push(
                    Problem::new(
                        &format!("truth:{name}:{}", kept.key),
                        format!("{}: the app says {}", kept.key, kept.word),
                    )
                    .since(since, &format!("{source} says {}", said.words)),
                );
            }
        }
        found.sort_by(|a, b| a.id.cmp(&b.id));
        found
    }
}
