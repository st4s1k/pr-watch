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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GithubKind {
    Auth,
    Repo,
    #[default]
    Error,
    Offline,
    Down,
    Rate,
    Pause,
    Slow,
}

impl GithubKind {
    const ORDER: [GithubKind; 8] = [
        GithubKind::Auth,
        GithubKind::Repo,
        GithubKind::Error,
        GithubKind::Offline,
        GithubKind::Down,
        GithubKind::Rate,
        GithubKind::Pause,
        GithubKind::Slow,
    ];

    pub fn of(word: &str) -> GithubKind {
        match word {
            "auth" => GithubKind::Auth,
            "repo" => GithubKind::Repo,
            "offline" => GithubKind::Offline,
            "down" => GithubKind::Down,
            "rate" => GithubKind::Rate,
            "pause" => GithubKind::Pause,
            "slow" => GithubKind::Slow,
            _ => GithubKind::Error,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            GithubKind::Auth => "auth",
            GithubKind::Repo => "repo",
            GithubKind::Error => "error",
            GithubKind::Offline => "offline",
            GithubKind::Down => "down",
            GithubKind::Rate => "rate",
            GithubKind::Pause => "pause",
            GithubKind::Slow => "slow",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GithubIssue {
    pub repos: Vec<String>,
    pub every: bool,
    pub kind: GithubKind,
    pub hosts: Vec<String>,
    pub since: Option<i64>,
    pub as_of: Option<i64>,
    pub until: Option<i64>,
    pub detail: String,
    pub tried_at: Option<i64>,
}

impl GithubIssue {
    pub fn json(&self) -> Value {
        json!({
            "repos": self.repos,
            "every": self.every,
            "kind": self.kind.as_str(),
            "hosts": self.hosts,
            "since": self.since.map(clock::stamp),
            "asOf": self.as_of.map(clock::stamp),
            "until": self.until.map(clock::stamp),
            "detail": self.detail,
            "triedAt": self.tried_at.map(clock::stamp),
        })
    }
}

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

pub fn block(
    repos: &[Value],
    since: &[Option<i64>],
    tried: Option<i64>,
    now: i64,
) -> Option<GithubIssue> {
    let broken: Vec<(&Value, Option<i64>, GithubKind)> = repos
        .iter()
        .enumerate()
        .filter_map(|(at, repo)| {
            if !repo["error"].is_string() {
                return None;
            }
            let repo_since = since.get(at).copied().flatten();
            let kind = GithubKind::of(repo["errorKind"].as_str().unwrap_or("error"));
            if kind == GithubKind::Offline
                && repo_since.is_some_and(|started| now - started < OFFLINE_SHOWN_AFTER)
            {
                return None;
            }
            Some((repo, repo_since, kind))
        })
        .collect();
    if broken.is_empty() {
        return None;
    }
    let kind = GithubKind::ORDER
        .into_iter()
        .find(|wanted| broken.iter().any(|(_, _, kind)| kind == wanted))
        .unwrap_or(GithubKind::Error);
    let chosen: Vec<(&Value, Option<i64>)> = broken
        .into_iter()
        .filter(|(_, _, found)| *found == kind)
        .map(|(repo, at, _)| (repo, at))
        .collect();
    let mut hosts: Vec<String> = chosen
        .iter()
        .filter_map(|(repo, _)| repo["host"].as_str().map(str::to_string))
        .collect();
    hosts.sort_unstable();
    hosts.dedup();
    let as_of = chosen
        .iter()
        .filter_map(|(repo, _)| repo["asOf"].as_str().and_then(clock::parse))
        .min();
    let earliest = chosen.iter().filter_map(|(_, at)| *at).min();
    let until = chosen
        .iter()
        .filter_map(|(repo, _)| repo["error"].as_str().and_then(until_in))
        .max();
    let every = !repos.is_empty() && chosen.len() == repos.len();
    let detail = if matches!(kind, GithubKind::Error | GithubKind::Down) {
        chosen
            .first()
            .and_then(|(repo, _)| repo["error"].as_str())
            .unwrap_or("")
            .to_string()
    } else {
        String::new()
    };
    Some(GithubIssue {
        repos: chosen
            .iter()
            .filter_map(|(repo, _)| repo["name"].as_str().map(str::to_string))
            .collect(),
        every,
        kind,
        hosts,
        since: earliest,
        as_of,
        until,
        detail,
        tried_at: tried,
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

#[cfg(test)]
#[path = "tests/github.rs"]
mod tests;
