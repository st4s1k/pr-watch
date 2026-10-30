//! Every path prw writes, with its owner and its lifetime. A file prw writes is named here first.
use std::path::{Path, PathBuf};

/// One thing prw keeps in the state folder.
pub struct Entry {
    pub path: &'static str,
    pub owner: &'static str,
    pub lifetime: &'static str,
}

pub const ENTRIES: [Entry; 12] = [
    Entry {
        path: "pr-watch.db",
        owner: "prw-core's store",
        lifetime: "kept; a key's rows go N days after its end state",
    },
    Entry {
        path: "logs/<name>.log",
        owner: "prw-core's log",
        lifetime: "today; then archived",
    },
    Entry {
        path: "logs/archive/<name>-YYYY-MM-DD.log.gz",
        owner: "prw-core's log",
        lifetime: "Keep logs for N days (7 by default)",
    },
    Entry {
        path: "sessions/<id>.sock",
        owner: "prw-core's session host",
        lifetime: "while the session's host runs; a left-behind one is forgotten at the next `prw sessions`",
    },
    Entry {
        path: "macwait/<pid>.json",
        owner: "prw-core's macwait",
        lifetime: "while a session waits for the computer to be less loaded",
    },
    Entry {
        path: "hosts/<version>/",
        owner: "prw-core's session start (Windows only)",
        lifetime: "one copy of the host per version, so an update never waits for a session",
    },
    Entry {
        path: "docker/config.json",
        owner: "prw-core's session env",
        lifetime: "a session's own Docker config, made from yours at each start",
    },
    Entry {
        path: "jobs/<session>/",
        owner: "prw-sessions' launch",
        lifetime: "the folder of a session that has none given",
    },
    Entry {
        path: "checkouts/.repos/<repo>/",
        owner: "prw-core's checkouts",
        lifetime: "one clone per repo PR Watch fixes in; kept",
    },
    Entry {
        path: "checkouts/<repo>-<pr>/",
        owner: "prw-core's checkouts",
        lifetime: "a PR's worktree, removed once the PR is merged or closed and no session runs there",
    },
    Entry {
        path: "support/<stamp>.zip",
        owner: "prw-activity's support bundle",
        lifetime: "kept until you delete it; the logs, the error records and config.json with its tokens blanked",
    },
    Entry {
        path: "config.json",
        owner: "the maintainer's settings; prw only reads it",
        lifetime: "kept",
    },
];

pub fn config(state_dir: &Path) -> PathBuf {
    state_dir.join("config.json")
}

pub fn db(state_dir: &Path) -> PathBuf {
    state_dir.join("pr-watch.db")
}

pub fn checkouts(state_dir: &Path) -> PathBuf {
    state_dir.join("checkouts")
}

pub fn logs(state_dir: &Path) -> PathBuf {
    state_dir.join("logs")
}

pub fn log(state_dir: &Path, name: &str) -> PathBuf {
    logs(state_dir).join(format!("{name}.log"))
}

pub fn archive(state_dir: &Path) -> PathBuf {
    logs(state_dir).join("archive")
}
