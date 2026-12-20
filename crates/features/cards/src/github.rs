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
        &["500", "502", "503", "504", "bad gateway", "unavailable"],
    ),
];

pub struct Failing {
    pub why: String,
    pub kind: &'static str,
    pub tried: i64,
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
        })
    }

    pub fn is_slow(conn: &Db, repo: &str) -> bool {
        keep::Keep::on(conn)
            .note_get(keep::READ_SLOW, repo)
            .ok()
            .flatten()
            .and_then(|text| text.parse::<u32>().ok())
            .is_some_and(|misses| misses > 0)
    }

    pub fn last_good_read(conn: &Db, repo: &str, fallback: Option<i64>) -> Option<i64> {
        let notes = keep::Keep::on(conn);
        let failing = notes
            .note_get(keep::READ_FAILING, repo)
            .ok()
            .flatten()
            .is_some();
        if !Self::is_slow(conn, repo) && !failing {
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

pub fn block(repos: &[Value], tried: Option<i64>) -> Value {
    let broken: Vec<&Value> = repos
        .iter()
        .filter(|repo| repo["error"].is_string())
        .collect();
    let Some(first) = broken.first() else {
        return Value::Null;
    };
    let kinds: std::collections::BTreeSet<&str> = broken
        .iter()
        .filter_map(|repo| repo["errorKind"].as_str())
        .collect();
    let kind = if kinds.len() == 1 {
        first["errorKind"].as_str().unwrap_or("error")
    } else if kinds.iter().all(|kind| ["down", "offline"].contains(kind)) {
        "down"
    } else {
        "error"
    };
    let mut hosts: Vec<&str> = broken
        .iter()
        .filter_map(|repo| repo["host"].as_str())
        .collect();
    hosts.sort_unstable();
    hosts.dedup();
    let as_of = broken.iter().filter_map(|repo| repo["asOf"].as_str()).min();
    let until = broken
        .iter()
        .filter_map(|repo| repo["error"].as_str().and_then(until_in))
        .max()
        .map(clock::stamp);
    json!({
        "repos": broken.iter().map(|repo| &repo["name"]).collect::<Vec<_>>(), "kind": kind, "hosts": hosts,
        "asOf": as_of, "until": until, "triedAt": tried.map(clock::stamp),
    })
}

fn until_in(error: &str) -> Option<i64> {
    error
        .rsplit_once("until ")
        .and_then(|(_, rest)| rest.split_whitespace().next())
        .and_then(clock::parse)
}

pub(crate) fn last_read_json(last_read: &Value, now: i64) -> Value {
    let Some(at) = last_read.as_str().and_then(clock::parse) else {
        return Value::Null;
    };
    json!({
        "age": clock::span((now - at).max(0)),
        "when": clock::when(at, now),
    })
}

#[cfg(test)]
#[path = "tests/github.rs"]
mod tests;
