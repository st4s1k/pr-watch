use super::flight::Flight;
use super::git::Git;
use super::release::ShipRelease;
use super::ShipWorld;

pub const KEPT: [&str; 5] = [
    "WORK.md: queued",
    "WORK.md: groomed",
    "tests-work.md: queued",
    "tests-work.md: groomed",
    "Skills: edits from other sessions",
];

#[derive(Debug, PartialEq)]
pub struct ToPark {
    pub sha: String,
    pub title: String,
    pub why: String,
}

#[derive(Debug, PartialEq)]
pub struct Each {
    pub sha: String,
    pub parks: Vec<ToPark>,
    pub shipped: Option<Vec<String>>,
}

impl Each {
    pub fn of(w: &dyn ShipWorld, lane: &str, sha: &str) -> Each {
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
            return same;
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

    pub fn titles_of(
        each: &Each,
        git: &dyn Git,
        release: &dyn ShipRelease,
        folder: &str,
        sha: &str,
        title: &str,
    ) -> Vec<String> {
        let own = if title.is_empty() {
            git.subject(sha)
        } else {
            title.to_string()
        };
        let recorded = || Flight::record_of(git, release, folder, sha).map(|record| record.titles);
        each.shipped
            .clone()
            .or_else(recorded)
            .unwrap_or_else(|| vec![own])
            .into_iter()
            .filter(|t| !t.is_empty())
            .collect()
    }
}
