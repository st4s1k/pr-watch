//! The flow rule `truth`, read from the kept states and the tables' `truth` column: a kept state the world outside
//! contradicts, what GitHub says of a PR or Jira of a ticket's step. A state kept under 10 minutes ago is left (the
//! next look decides), and so is a key the world has said nothing fresh of (a picture or a read over 10 minutes old).

use prw_core::keep;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::Registry;
use prw_core::{claimed, clock, door, store};
use serde_json::Value;

use crate::problem::Problem;

/// Seconds a state, a picture or a read may be young or old.
const FRESH: i64 = 10 * 60;

/// What the world says of one key: its facts (the words of a table's `truth` column) and how to say them.
struct Said {
    facts: Vec<String>,
    words: String,
}

impl Said {
    /// What GitHub says of a PR, from the picture the check kept.
    fn of_pr(conn: &Connection, key: &str, now: i64) -> Option<(&'static str, Said)> {
        let at = keep::Keep::on(conn).picture_at("pr", key).ok().flatten()?;
        let pic: Value =
            serde_json::from_str(&keep::Keep::on(conn).picture("pr", key).ok().flatten()?).ok()?;
        if now - at > FRESH {
            return None;
        }
        let facts: Vec<&str> = if pic["merged"] == true {
            vec!["merged"]
        } else if pic["closed"] == true {
            vec!["gone"]
        } else {
            let mut open = vec!["open"];
            open.extend((pic["conflicts"] == true).then_some("conflicts"));
            open.extend((pic["checks"]["failing"].as_u64() > Some(0)).then_some("failing"));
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
                facts: facts.iter().map(|fact| fact.to_string()).collect(),
            },
        ))
    }

    /// What Jira says of a ticket, from the read the check kept.
    fn of_step(conn: &Connection, key: &str, now: i64) -> Option<(&'static str, Said)> {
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

type Facts = fn(&Connection, &str, i64) -> Option<(&'static str, Said)>;

/// Where a table's facts come from: one row per table that has a `truth` column.
const SOURCES: [(&str, Facts); 2] = [("pr", Said::of_pr), ("step", Said::of_step)];

/// The probe of the kept states against the world: the state folder and the tables' `truth` column.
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
                let Some((source, said)) = facts(&conn, &kept.key, now) else {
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
