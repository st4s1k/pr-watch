use prw_answers::mineparts::LastRead;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::clock;
use serde_json::{json, Value};

const KINDS: [(&str, &[&str]); 6] = [
    ("slow", &["took over"]),
    (
        "auth",
        &["401", "bad credentials", "not logged in", "not signed in"],
    ),
    ("pause", &["asks for a pause"]),
    ("rate", &["rate limit"]),
    ("repo", &["404", "not found", "no access"]),
    (
        "down",
        &[
            "500",
            "502",
            "503",
            "504",
            "bad gateway",
            "unavailable",
            "could not finish the query",
        ],
    ),
];

const OFFLINE_SHOWN_AFTER: i64 = 60;

const KIND_ORDER: [&str; 8] = [
    "auth", "repo", "error", "offline", "down", "rate", "pause", "slow",
];

pub struct Failing {
    pub why: String,
    pub kind: &'static str,
    pub tried: i64,
    pub since: i64,
}

impl Failing {
    pub fn of(conn: &Db, repo: &str) -> Option<Failing> {
        let failing = keep::Keep::on(conn).read_failing(repo).ok()??;
        let tried = keep::Keep::on(conn)
            .note_get(keep::READ_TRIED, repo)
            .ok()
            .flatten()
            .and_then(|text| text.parse().ok())
            .unwrap_or_default();
        Some(Failing {
            kind: Self::kind_of(&failing.why, failing.network),
            why: failing.why,
            tried,
            since: failing.since,
        })
    }

    pub fn server_gone(conn: &Db, host: &str) -> Option<i64> {
        keep::Keep::on(conn)
            .note_get(keep::SERVER_GONE, host)
            .ok()
            .flatten()
            .and_then(|text| text.parse().ok())
    }

    pub fn is_slow(conn: &Db, repo: &str) -> bool {
        keep::Keep::on(conn)
            .note_get(keep::READ_SLOW, repo)
            .ok()
            .flatten()
            .and_then(|text| text.parse::<u32>().ok())
            .is_some_and(|misses| misses > 0)
    }

    pub fn last_good_read(
        conn: &Db,
        repo: &str,
        server_gone: bool,
        fallback: Option<i64>,
    ) -> Option<i64> {
        let notes = keep::Keep::on(conn);
        let failing = notes
            .note_get(keep::READ_FAILING, repo)
            .ok()
            .flatten()
            .is_some();
        if !server_gone && !Self::is_slow(conn, repo) && !failing {
            return None;
        }
        Self::read_well(conn, repo).or(fallback)
    }

    pub fn read_well(conn: &Db, repo: &str) -> Option<i64> {
        keep::Keep::on(conn)
            .note_get(keep::READ_WELL, repo)
            .ok()
            .flatten()
            .and_then(|text| text.parse().ok())
    }

    fn kind_of(why: &str, network: bool) -> &'static str {
        if network {
            return "offline";
        }
        let why = why.to_lowercase();
        KINDS
            .iter()
            .find(|(_, words)| words.iter().any(|word| why.contains(word)))
            .map_or("error", |(kind, _)| kind)
    }
}

pub fn block(repos: &[Value], since: &[Option<i64>], tried: Option<i64>, now: i64) -> Value {
    let broken: Vec<(&Value, Option<i64>)> = repos
        .iter()
        .enumerate()
        .filter_map(|(at, repo)| {
            if !repo["error"].is_string() {
                return None;
            }
            let repo_since = since.get(at).copied().flatten();
            let kind = repo["errorKind"].as_str().unwrap_or("error");
            if kind == "offline"
                && repo_since.is_some_and(|started| now - started < OFFLINE_SHOWN_AFTER)
            {
                return None;
            }
            Some((repo, repo_since))
        })
        .collect();
    if broken.is_empty() {
        return Value::Null;
    }
    let kind = KIND_ORDER
        .iter()
        .copied()
        .find(|wanted| {
            broken
                .iter()
                .any(|(repo, _)| repo["errorKind"].as_str().unwrap_or("error") == *wanted)
        })
        .unwrap_or("error");
    let chosen: Vec<(&Value, Option<i64>)> = broken
        .into_iter()
        .filter(|(repo, _)| repo["errorKind"].as_str().unwrap_or("error") == kind)
        .collect();
    let mut hosts: Vec<&str> = chosen
        .iter()
        .filter_map(|(repo, _)| repo["host"].as_str())
        .collect();
    hosts.sort_unstable();
    hosts.dedup();
    let as_of = chosen
        .iter()
        .filter_map(|(repo, _)| repo["asOf"].as_str())
        .min();
    let earliest = chosen
        .iter()
        .filter_map(|(_, at)| *at)
        .min()
        .map(clock::stamp);
    let until = chosen
        .iter()
        .filter_map(|(repo, _)| repo["error"].as_str().and_then(until_in))
        .max()
        .map(clock::stamp);
    let every = !repos.is_empty() && chosen.len() == repos.len();
    let detail = if matches!(kind, "error" | "down") {
        chosen
            .first()
            .and_then(|(repo, _)| repo["error"].as_str())
            .unwrap_or("")
    } else {
        ""
    };
    json!({
        "repos": chosen.iter().map(|(repo, _)| &repo["name"]).collect::<Vec<_>>(),
        "every": every,
        "kind": kind,
        "hosts": hosts,
        "since": earliest,
        "asOf": as_of,
        "until": until,
        "detail": detail,
        "triedAt": tried.map(clock::stamp),
    })
}

fn until_in(error: &str) -> Option<i64> {
    error
        .rsplit_once("until ")
        .and_then(|(_, rest)| rest.split_whitespace().next())
        .and_then(clock::parse)
}

pub(crate) fn last_read(last_read: &Value, now: i64) -> Option<LastRead> {
    let at = last_read.as_str().and_then(clock::parse)?;
    Some(LastRead {
        age: clock::span((now - at).max(0)),
        when: clock::when(at, now),
    })
}

pub(crate) fn last_read_json(last_read: &Value, now: i64) -> Value {
    self::last_read(last_read, now)
        .and_then(|read| serde_json::to_value(read).ok())
        .unwrap_or(Value::Null)
}

#[cfg(test)]
#[path = "tests/github.rs"]
mod tests;
