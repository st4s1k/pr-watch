use std::collections::HashSet;

use prw_core::table::Expect;
use prw_pr::engine::PR;
use prw_pr::pictureshelf::PictureShelf;
use prw_store::door::{self, MoveRow};
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use prw_types::{clock, uncounted};

use crate::flow::DAY;
use crate::problem::Problem;

fn named<'a>(why: &'a str, keys: &HashSet<&str>) -> Vec<&'a str> {
    why.split(|c: char| c.is_whitespace() || ",;()".contains(c))
        .filter(|word| keys.contains(word))
        .collect()
}

fn waits(why: &str) -> bool {
    why.starts_with("waits for ") || why.contains(" · waits for ")
}

fn word(registry: &Registry, expect: &Expect) -> String {
    let state = expect.states.first().copied().unwrap_or_default();
    registry
        .table(expect.table)
        .and_then(|table| table.state(state))
        .map_or(state.to_string(), |state| state.word.to_string())
}

pub(crate) struct Missed<'a> {
    pub(crate) state_dir: &'a StateDir,
    pub(crate) registry: &'a Registry,
}

impl Missed<'_> {
    fn ticket_of(conn: &Db, shelf: &PictureShelf, tbl: &str, key: &str) -> Option<String> {
        if tbl != PR {
            return None;
        }
        let ticket = shelf.kept(conn, key)?.ticket.as_ref()?.to_string();
        (!ticket.is_empty()).then_some(ticket)
    }

    fn sibling_open(conn: &Db, shelf: &PictureShelf, tbl: &str, key: &str, ticket: &str) -> bool {
        if tbl != PR {
            return false;
        }
        keep::Keep::on(conn)
            .picture_keys(tbl)
            .unwrap_or_default()
            .iter()
            .any(|other| {
                other != key
                    && shelf.kept(conn, other).is_some_and(|pic| {
                        pic.ticket.as_ref().is_some_and(|t| t.as_str() == ticket)
                            && !pic.merged
                            && !pic.closed
                    })
            })
    }

    pub(crate) fn missed(&self) -> Vec<Problem> {
        let (state_dir, registry) = (self.state_dir, self.registry);
        let Ok(conn) = store::open(&state_dir.db()) else {
            return Vec::new();
        };
        let shelf = PictureShelf::new();
        let now = clock::now();
        let all = door::MoveRow::since(&conn, now - DAY).unwrap_or_default();
        let keys: HashSet<&str> = all.iter().map(|one| one.key.as_str()).collect();
        let kept: Vec<&MoveRow> = all.iter().filter(|one| !one.refused).collect();
        let mut found = Vec::new();
        for (i, one) in kept.iter().enumerate() {
            let Some(at) = clock::parse(&one.at) else {
                continue;
            };
            let minutes = uncounted::awake(at, now) / 60;
            let same: Vec<usize> = (0..kept.len())
                .filter(|&n| (kept[n].tbl.as_str(), kept[n].key.as_str()) == (&one.tbl, &one.key))
                .collect();
            if waits(&one.why) || same.iter().any(|&n| n > i) {
                continue;
            }
            let before = same.iter().filter(|&&n| n < i).max();
            let after = |n: &usize| before.is_none_or(|before| n > before) && *n != i;
            let Some(table) = registry.table(&one.tbl) else {
                continue;
            };
            let ticket = Self::ticket_of(&conn, &shelf, &one.tbl, &one.key);
            let mut tied: Vec<&str> = named(&one.why, &keys);
            tied.extend(ticket.as_deref());
            for expect in table.expected(&one.to) {
                let came = kept
                    .iter()
                    .enumerate()
                    .filter(|(n, _)| after(n))
                    .any(|(_, other)| {
                        other.tbl == expect.table
                            && expect.states.contains(&other.to.as_str())
                            && (other.key == one.key
                                || tied.contains(&other.key.as_str())
                                || named(&other.why, &keys).contains(&one.key.as_str()))
                    });
                if came || minutes <= i64::from(expect.minutes) || minutes > DAY / 60 {
                    continue;
                }
                let there = tied.iter().copied().chain([one.key.as_str()]).find(|key| {
                    let kept = door::Kept::read(&conn, expect.table, key).ok().flatten();
                    let table = registry.table(expect.table);
                    kept.zip(table).is_some_and(|(kept, table)| {
                        table
                            .next_from(&kept.state)
                            .any(|row| expect.states.contains(&row.to))
                    })
                });
                let open = ticket.as_deref().is_some_and(|ticket| {
                    Self::sibling_open(&conn, &shelf, &one.tbl, &one.key, ticket)
                });
                let Some(shown) = there.filter(|_| !open) else {
                    continue;
                };
                found.push(
                    Problem::new(
                        &format!("missed:{}:{}", one.tbl, one.key),
                        format!(
                            "{shown} {} {}",
                            one.tbl,
                            table.state(&one.to).map_or(one.to.as_str(), |s| s.word)
                        ),
                    )
                    .since(
                        at,
                        &format!(
                            "no {} {} after {} min",
                            expect.table,
                            word(registry, expect),
                            expect.minutes
                        ),
                    ),
                );
            }
        }
        found.sort_by(|a, b| a.id.cmp(&b.id));
        found
    }
}
