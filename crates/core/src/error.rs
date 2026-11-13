//! What the core could not do. The pattern is the one of `crates/features/firstrun/src/error.rs`: one `Error` enum, a
//! variant for each error a caller acts on, the words people read today in each message (a test holds them).
use std::path::PathBuf;
use std::time::Duration;

use crate::checkouts::UNSAVED;
use crate::process::Failed;
use crate::wire;

/// What the core could not do.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("gh is not installed: PR Watch reads GitHub through it")]
    NoGh,
    #[error("gh did not answer in time")]
    GhTimedOut,
    /// GitHub has no such node: a thread or comment deleted since.
    #[error("{0}")]
    NoNode(String),
    /// GitHub answered 404: what was asked for is not there.
    #[error("{0}")]
    Gone(String),
    /// GitHub answered 304: nothing changed since the last look.
    #[error("{0}")]
    NotModified(String),
    /// Any other line gh printed.
    #[error("{0}")]
    Gh(String),
    #[error("{0}")]
    Json(#[from] serde_json::Error),
    /// GitHub's answer is not the JSON it should be: what was read, and why not.
    #[error("{what}: {why}")]
    Garbled {
        what: String,
        #[source]
        why: serde_json::Error,
    },
    #[error("GitHub's answer is not JSON")]
    NotJson,
    #[error("pr-watch.db: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("no random bytes: {0}")]
    NoRandom(#[from] getrandom::Error),
    /// A new chat id with no random bytes: only what the system said.
    #[error("{0}")]
    ChatId(#[source] getrandom::Error),
    /// The words a process printed when it failed.
    #[error("{0}")]
    Said(String),
    /// What an answer of the store's `Failure` said.
    #[error("{0}")]
    Stored(String),
    #[error("cannot make {}: {why}", folder.display())]
    NotMade {
        folder: PathBuf,
        #[source]
        why: std::io::Error,
    },
    #[error("{} cannot be opened: {why}", path.display())]
    NotOpened {
        path: PathBuf,
        #[source]
        why: rusqlite::Error,
    },
    #[error("{} cannot be read: {why}", path.display())]
    NotRead {
        path: PathBuf,
        #[source]
        why: rusqlite::Error,
    },
    /// What git said, with the repo's name in front where a checkout asked.
    #[error("{0}")]
    Git(String),
    #[error("git cannot run: {0}")]
    GitNotRun(#[source] std::io::Error),
    #[error("git is not installed: PR Watch pushes through it")]
    NoGit,
    #[error("claude is not installed: PR Watch's sessions run it")]
    NoClaude,
    #[error("Claude Code was not found")]
    NoClaudeCode,
    #[error("the home folder is not known: set PRW_STATE_DIR or pass --state-dir")]
    NoHome,
    #[error("the home folder is not known")]
    NoUserHome,
    #[error("{} is not a settings object", .0.display())]
    NotSettings(PathBuf),
    #[error("{} is not valid JSON ({why})", path.display())]
    NotValidJson {
        path: PathBuf,
        #[source]
        why: serde_json::Error,
    },
    #[error("{} is not valid JSON ({why})", path.display())]
    Unreadable {
        path: PathBuf,
        #[source]
        why: std::io::Error,
    },
    #[error("the backup is not kept: {0}")]
    BackupNotKept(#[source] std::io::Error),
    #[error("{} is not written: {why}", path.display())]
    NotWritten {
        path: PathBuf,
        #[source]
        why: std::io::Error,
    },
    #[error("{} cannot be written: {why}", path.display())]
    CannotWrite {
        path: PathBuf,
        #[source]
        why: std::io::Error,
    },
    #[error("which setting?")]
    NoSetting,
    #[error("{} is not saved: {why}", path.display())]
    NotSaved {
        path: PathBuf,
        #[source]
        why: std::io::Error,
    },
    #[error("the system's opener did not start: {0}")]
    OpenerNotStarted(#[source] std::io::Error),
    #[error("the system's opener failed for {}", .0.display())]
    OpenerFailed(PathBuf),
    #[error("prw's own place is not known: {0}")]
    NoOwnPlace(#[source] std::io::Error),
    #[error("this copy has a VERSION file but is in no .app: it cannot swap itself")]
    NoApp,
    #[error("this copy is neither the app nor a git checkout: it does not update itself")]
    NotHere,
    #[error("the current branch has no upstream; set update_branch (e.g. main)")]
    NoUpstream,
    #[error("no folder of yours for {name}: none at ~/Workspace/{short}, and none set in the repo's card in Settings › Repos & rules")]
    NoFolder { name: String, short: String },
    #[error("your folder of {name}, {folder}, is gone: set another in the repo's card in Settings › Repos & rules")]
    FolderGone { name: String, folder: String },
    #[error("the chat was not kept")]
    ChatNotKept,
    #[error("{} has changes: its owner is working there", .0.display())]
    OwnerWorking(PathBuf),
    #[error("{}: {}", UNSAVED, .0.display())]
    Unsaved(PathBuf),
    #[error("{0}: there is no checkout to move")]
    NoCheckout(String),
    #[error("{0}: your changes clash with the PR's new head; they are left as they were")]
    Clash(String),
    #[error("cannot remove {at}: {why}")]
    NotRemoved {
        at: String,
        #[source]
        why: std::io::Error,
    },
    #[error("{0} went past its time limit")]
    TurnTimedOut(String),
    #[error("{table}: row '{event}' names {id}, no state")]
    RowNamesNoState {
        table: String,
        event: String,
        id: String,
    },
    #[error("{table}: {state} is never reached")]
    Unreached { table: String, state: String },
    #[error("{table}: {state} is not an end and has no way out")]
    NoWayOut { table: String, state: String },
    #[error("{0}: two states share an id")]
    SharedId(String),
    #[error("{table}: {link} has no sender")]
    NoSender { table: String, link: String },
    #[error("{table}: {event} is no link's event")]
    NoLinkEvent { table: String, event: String },
    #[error("no network")]
    NoNetwork,
    #[error("HTTP {0}")]
    Http(u16),
    #[error("the answer changed")]
    AnswerChanged,
    #[error("not logged in to Claude Code")]
    NotLoggedIn,
    #[error("no installer here: download it from {0}")]
    NoInstaller(String),
    #[error("the installer did not end in time")]
    InstallerTimedOut,
    #[error("prw host needs a command after --")]
    NoCommand,
    #[error("session {0} is running")]
    AlreadyRunning(String),
    #[error("the host does not start: {0}")]
    HostNotStarted(#[source] std::io::Error),
    #[error("the session's program ended at once: {0}")]
    EndedAtOnce(String),
    #[error("the host ended at once ({0}) and kept no word on why")]
    HostEndedAtOnce(String),
    #[error("the host did not answer within {0:?}")]
    HostSilent(Duration),
    #[error("{0} is not next to prw")]
    HostMissing(String),
    #[error("prw attach needs a terminal")]
    NoTerminal,
    #[error("no session {0} is running")]
    NotRunning(String),
    #[error("session {id}: {why}")]
    Session {
        id: String,
        #[source]
        why: std::io::Error,
    },
    #[error("session {id}: {why}")]
    BadAnswer {
        id: String,
        #[source]
        why: serde_json::Error,
    },
    #[error("session {0} does not answer as a host")]
    NotAHost(String),
    #[error("session {0} closed without an answer")]
    NoAnswer(String),
    #[error("no terminal: {0}")]
    NoPty(String),
    #[error("cannot run {command}: {why}")]
    CannotRun { command: String, why: String },
    #[error("no reader: {0}")]
    NoReader(String),
    #[error("no writer: {0}")]
    NoWriter(String),
}

impl From<wire::Failure> for Error {
    fn from(failure: wire::Failure) -> Error {
        Error::Stored(failure.line)
    }
}

impl Error {
    /// What a failed gh call is, sorted for the callers that act on it.
    pub(crate) fn from_gh(failed: Failed) -> Error {
        match failed {
            Failed::TimedOut => Error::GhTimedOut,
            Failed::Said(line) => Error::from_line(line),
        }
    }

    /// What one line gh printed (or the time-out's words) is, sorted for the callers that act on it. A read and a
    /// write sort alike.
    pub(crate) fn from_line(line: String) -> Error {
        if line == Error::GhTimedOut.to_string() {
            Error::GhTimedOut
        } else if line.contains("Could not resolve to a node") {
            Error::NoNode(line)
        } else if says_gone(&line) {
            Error::Gone(line)
        } else if line.contains("304") {
            Error::NotModified(line)
        } else {
            Error::Gh(line)
        }
    }
}

/// A refusal that says what was asked for is not there (404).
pub(crate) fn says_gone(line: &str) -> bool {
    line.contains("404") || line.contains("Not Found")
}

#[cfg(test)]
#[path = "tests/error.rs"]
mod tests;
