// A tests runner batch before its push (what is left of the old runner/ts/shipeach.ts; the maintainer, 2026-10-24: one session fixes
// up to 5 items, each its own commit): with 2 or more commits that items name, every commit's item leaves the queue with the
// push. A commit no item names parks the whole batch. A batch of one, and the other lanes, go as they are. The items' own
// tests are not run here any more (tests/run.sh left with the Python app): the cargo check runs the whole suite on the batch.
use super::ShipWorld;

/// The commits of a tests batch's base that are no item's, by their subject's start (it was `KEPT` in runner/ts/park.ts)
pub const KEPT: [&str; 5] = [
    "WORK.md: queued",
    "WORK.md: groomed",
    "tests-work.md: queued",
    "tests-work.md: groomed",
    "Skills: edits from other sessions",
];

/// An item to park: its commit, its title and why
#[derive(Debug, PartialEq)]
pub struct ToPark {
    pub sha: String,
    pub title: String,
    pub why: String,
}

/// What to push ("": nothing), the items to park, and the titles to mark done (none: the ship's own title)
#[derive(Debug, PartialEq)]
pub struct Each {
    pub sha: String,
    pub parks: Vec<ToPark>,
    pub shipped: Option<Vec<String>>,
}

impl Each {
    /// The batch of `sha` for the runner of `lane` (LANE)
    pub fn of(w: &mut dyn ShipWorld, lane: &str, sha: &str) -> Each {
        let same = Each {
            sha: sha.to_string(),
            parks: vec![],
            shipped: None,
        };
        if lane != "testfix" {
            return same;
        }
        let all: Vec<_> = w
            .base_commits(sha)
            .into_iter()
            .filter(|c| !KEPT.iter().any(|kept| c.subject.starts_with(kept)))
            .collect();
        let named: Vec<bool> = all.iter().map(|c| w.names_item(&c.subject)).collect();
        if named.iter().filter(|named| **named).count() < 2 {
            return same; // one item, whatever its commits: as it always went
        }
        if let Some(at) = named.iter().position(|named| !named) {
            let why = format!(
                "no item of the queue names the commit \"{}\": its tests cannot be run",
                all[at].subject
            );
            let parks = all
                .iter()
                .map(|c| ToPark {
                    sha: c.sha.clone(),
                    title: c.subject.clone(),
                    why: why.clone(),
                })
                .collect();
            return Each {
                sha: String::new(),
                parks,
                shipped: None,
            };
        }
        Each {
            sha: sha.to_string(),
            parks: vec![],
            shipped: Some(all.into_iter().map(|c| c.subject).collect()),
        }
    }
}
