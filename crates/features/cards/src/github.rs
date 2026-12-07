use prw_store::keep;
use prw_store::store::Connection;
use prw_types::clock;
use serde_json::{json, Value};

const KINDS: [(&str, &[&str]); 4] = [
    (
        "auth",
        &["401", "bad credentials", "not logged in", "gh auth"],
    ),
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
    pub fn of(conn: &Connection, repo: &str) -> Option<Failing> {
        let note = keep::Keep::on(conn)
            .note_get(keep::READ_FAILING, repo)
            .ok()??;
        let why = note.splitn(3, '|').nth(2)?.to_string();
        let tried = keep::Keep::on(conn)
            .note_get(keep::READ_TRIED, repo)
            .ok()
            .flatten()
            .and_then(|text| text.parse().ok())
            .or_else(|| clock::parse(note.split('|').nth(1)?))
            .unwrap_or_default();
        Some(Failing {
            kind: Self::kind_of(&why),
            why,
            tried,
        })
    }

    fn kind_of(why: &str) -> &'static str {
        let why = why.to_lowercase();
        if prw_core::reach::says_network(&why) {
            return "offline";
        }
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
    json!({
        "repos": broken.iter().map(|repo| &repo["name"]).collect::<Vec<_>>(), "kind": kind, "hosts": hosts,
        "asOf": as_of, "triedAt": tried.map(clock::stamp),
    })
}
