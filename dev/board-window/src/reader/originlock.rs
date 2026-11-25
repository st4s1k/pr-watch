// The build lock on origin, from state/origin-lock.json (the read in Rust, part 13; control/originlock.rs writes it): one Mac
// builds at a time, the one that holds the lock. No file is none held, a lock not renewed for 30 min is free, and a file made
// offline (it has renewed 0) is read before that age. A file that is no JSON is an error, shown red: never "none held". Node's
// own `origin_lock` sentence could not tell "Here" from none, so nothing uses it any more.
use super::holds::iso;
use super::when::When;
use super::Kept;
use crate::Error;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Seconds after which a lock that is not renewed is free (control/originlock.rs has the same)
const FREE: i64 = 1800;

/// The file as the runner writes it: who holds the lock and since when (UTC), whether it is this Mac's, whether the last take or
/// renewal did not reach origin, and when it was renewed (seconds since 1970)
#[derive(Serialize, Deserialize)]
pub(crate) struct LockFile {
    pub(crate) host: String,
    pub(crate) since: String,
    pub(crate) mine: bool,
    pub(crate) renewed: i64,
    pub(crate) offline: bool,
}

impl LockFile {
    /// The file's text as read: none when there is none, it is no JSON or it holds no lock (prw-dev run status says it so)
    pub(crate) fn parse(text: &str) -> Option<LockFile> {
        serde_json::from_str::<Option<LockFile>>(text)
            .ok()
            .flatten()
    }

    /// " since 14:41" (pr-watch's way to say a time), "" when it has no time
    fn since(&self, now: &jiff::Zoned) -> String {
        iso(&self.since).map_or(String::new(), |at| {
            format!(" since {}", When::said(at, now))
        })
    }

    /// Why no build starts, "" while this Mac may build (or holds nothing)
    pub(crate) fn words(lock: Option<&LockFile>, now: &jiff::Zoned) -> String {
        match lock {
            None => String::new(),
            Some(l) if l.offline && l.mine => {
                "no network: the lock on origin is not renewed, so no new build starts".into()
            }
            Some(l) if l.offline => {
                "no network: the lock on origin cannot be taken, so no build starts".into()
            }
            Some(l) if l.mine => String::new(),
            Some(l) => format!("another Mac runs the builds: {}{}", l.host, l.since(now)),
        }
    }

    /// The words above, or who holds the lock here
    pub(crate) fn line(lock: Option<&LockFile>, now: &jiff::Zoned) -> String {
        let words = Self::words(lock, now);
        match lock {
            _ if !words.is_empty() => words,
            Some(l) if l.mine => format!("lock on origin: this Mac's ({}){}", l.host, l.since(now)),
            _ => "lock on origin: none held".into(),
        }
    }
}

/// Which Mac builds
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum BuildLock {
    /// No file, or a lock nobody renewed for 30 min
    NoneHeld,
    /// This Mac holds it, since (UTC)
    Here { since: String },
    /// Another Mac does: its name and since when (UTC)
    Other { host: String, since: String },
    /// This Mac cannot reach origin: it cannot take the lock, or (when `mine`) cannot renew the one it holds
    NoNetwork { mine: bool },
}

/// The lock as of `now` (seconds since 1970)
pub fn read(kept: &mut Kept, state: &Path, now: i64) -> Result<BuildLock, Error> {
    let Some(text) = kept.read(&state.join("origin-lock.json")) else {
        return Ok(BuildLock::NoneHeld);
    };
    let file: Option<LockFile> = serde_json::from_str(&text)
        .map_err(|e| Error::Unread(format!("state/origin-lock.json does not parse: {e}")))?;
    Ok(match file {
        None => BuildLock::NoneHeld,
        Some(f) if f.offline => BuildLock::NoNetwork { mine: f.mine },
        Some(f) if now - f.renewed >= FREE => BuildLock::NoneHeld,
        Some(f) if f.mine => BuildLock::Here { since: f.since },
        Some(f) => BuildLock::Other {
            host: f.host,
            since: f.since,
        },
    })
}
