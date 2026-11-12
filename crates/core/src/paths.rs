//! Every path prw writes, with its owner and its lifetime. A file prw writes is named here first.
use std::path::{Path, PathBuf};

/// One thing prw keeps in the state folder.
pub struct Entry {
    pub path: &'static str,
    pub owner: &'static str,
    pub lifetime: &'static str,
}

pub const ENTRIES: [Entry; 29] = [
    Entry {
        path: "pr-watch.db",
        owner: "prw-core's store",
        lifetime: "kept; a key's rows go N days after its end state",
    },
    Entry {
        path: "pr-watch.db-wal, pr-watch.db-shm",
        owner: "prw-core's store: SQLite's write-ahead log and its shared memory",
        lifetime: "while a connection is open; SQLite removes them when the last one closes",
    },
    Entry {
        path: "wrong-findings.log",
        owner: "prw-reviews' wrongs: one JSON line for each finding that ended wrong, with its PR and head",
        lifetime: "kept; never in git, it holds PR names",
    },
    Entry {
        path: "serve.lock",
        owner: "prw-serve's single start",
        lifetime: "locked while prw serve runs; the system drops the lock with the process",
    },
    Entry {
        path: "rebase.lock",
        owner: "prw-rebase's turn",
        lifetime: "locked while a rebase runs, so one runs at a time; the system drops the lock with the process",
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
        path: "sessions/<id>.keys",
        owner: "prw-sessions' keys: the Jira keys a plan or build session may write on, one a line",
        lifetime: "written at each launch, renewed at each check while the session lives; removed at the first check after it ended",
    },
    Entry {
        path: "sessions/<id>.screen",
        owner: "prw-core's session host: the screen its program left, written as the host ends",
        lifetime: "Keep logs for N days (7 by default), so the page can show an ended session's last screen",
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
        path: "chats/<id>/",
        owner: "prw-chat's session start",
        lifetime: "the folder a chat's session works in, and the files you sent with a message (attach/<n>.<ext>); its thread is in pr-watch.db",
    },
    Entry {
        path: "exports/<session>-<time>.md",
        owner: "prw-activity's session export",
        lifetime: "kept until you delete it; the turns of a session's Claude Code log, one file for each Export",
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
        path: "checkouts/tickets/<repo>-<ticket>/",
        owner: "prw-core's checkouts",
        lifetime: "a ticket's worktree, removed once its work is done",
    },
    Entry {
        path: "support/<stamp>.zip",
        owner: "prw-activity's support bundle",
        lifetime: "kept until you delete it; the logs, the error records and config.json with its tokens blanked",
    },
    Entry {
        path: "config.json",
        owner: "prw-settings: Settings and the switch words write it whole at once",
        lifetime: "kept",
    },
    Entry {
        path: "config.json.bak, config.json.broken",
        owner: "prw-settings: the version before the last Save (a file that does not read goes to .broken)",
        lifetime: "kept until the next Save; Undo last save puts the .bak back",
    },
    Entry {
        path: "presets.json",
        owner: "prw-settings: your team presets and the built-in ones you hid",
        lifetime: "kept; the old app's file, the same format",
    },
    Entry {
        path: "refs.json",
        owner: "prw-settings: what the last sync of each reference repo recorded",
        lifetime: "kept; the next sync replaces a repo's record",
    },
    Entry {
        path: "refs.json.lock",
        owner: "prw-settings: one reference-repo sync at a time",
        lifetime: "locked while a sync runs; the system drops the lock with the process",
    },
    Entry {
        path: "looked-repos.json",
        owner: "prw-reviews: the repos a check has looked at, so a first look starts no review",
        lifetime: "kept",
    },
    Entry {
        path: "tidied-repos.json",
        owner: "prw-reviews: the repos whose holds the old Stale-main guard left were released by a first check",
        lifetime: "kept",
    },
    Entry {
        path: "skill-edits/<time>/<skill>/<file>",
        owner: "prw-updates: your edits to a checkout's skill files that an update replaced",
        lifetime: "kept until you delete it",
    },
    Entry {
        path: "backups/claude-settings-<stamp>.json",
        owner: "prw-settings: ~/.claude/settings.json as it was before Add them for me",
        lifetime: "kept until you delete it",
    },
];

pub fn config(state_dir: &Path) -> PathBuf {
    state_dir.join("config.json")
}

pub fn serve_lock(state_dir: &Path) -> PathBuf {
    state_dir.join("serve.lock")
}

pub fn rebase_lock(state_dir: &Path) -> PathBuf {
    state_dir.join("rebase.lock")
}

pub fn db(state_dir: &Path) -> PathBuf {
    state_dir.join("pr-watch.db")
}

/// The skills only the sessions PR Watch starts load: not linked into `~/.claude/skills`, they reach those sessions
/// through the plugin folder `session_skills`.
pub const SESSION_ONLY: [&str; 5] = [
    "prw-pr-check",
    "prw-pr-conflict",
    "prw-pr-fix",
    "prw-pr-implement",
    "prw-session-watch",
];

/// The plugin folder of the session-only skills (`skills/<name>` links to the copies); a session gets it with
/// `--plugin-dir`.
pub fn session_skills(state_dir: &Path) -> PathBuf {
    state_dir.join("session-skills")
}

pub fn checkouts(state_dir: &Path) -> PathBuf {
    state_dir.join("checkouts")
}

/// The last screen of a session, kept as its host ends (`session::last`).
pub fn session_screen(state_dir: &Path, id: &str) -> PathBuf {
    state_dir.join("sessions").join(format!("{id}.screen"))
}

/// The Jira keys a ticket's session may write on, one a line: its guard reads them at every call (`prw_sessions::keys`).
pub fn session_keys(state_dir: &Path, id: &str) -> PathBuf {
    state_dir.join("sessions").join(format!("{id}.keys"))
}

/// A ticket's own folder (`$WORK`): its plan, notes and drafts, in PR Watch's state folder. A part of the ticket in
/// another repo (`<KEY>@<repo>`) works in its ticket's folder.
pub fn ticket_work(state_dir: &Path, key: &str) -> PathBuf {
    state_dir
        .join("tickets")
        .join(ticket_of(key).replace(['/', '\\'], "_"))
}

/// The ticket of a unit key: `<KEY>` for `<KEY>@<repo>` (a part in another repo) and for `<KEY>` itself.
pub fn ticket_of(unit: &str) -> &str {
    unit.split_once('@').map_or(unit, |(key, _)| key)
}

/// The folder a chat's session works in.
pub fn chat_folder(state_dir: &Path, id: &str) -> PathBuf {
    state_dir.join("chats").join(id)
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
