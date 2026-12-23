use super::holds::iso;
use super::when::When;
use super::Kept;
use crate::Error;
use serde::{Deserialize, Serialize};
use std::path::Path;

const FREE: i64 = 1800;

#[derive(Serialize, Deserialize)]
pub(crate) struct LockFile {
    pub(crate) host: String,
    pub(crate) since: String,
    pub(crate) mine: bool,
    pub(crate) renewed: i64,
    pub(crate) offline: bool,
}

impl LockFile {
    pub(crate) fn parse(text: &str) -> Option<LockFile> {
        serde_json::from_str::<Option<LockFile>>(text)
            .ok()
            .flatten()
    }

    fn since(&self, now: &jiff::Zoned) -> String {
        iso(&self.since).map_or(String::new(), |at| {
            format!(" since {}", When::said(at, now))
        })
    }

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

    pub(crate) fn line(lock: Option<&LockFile>, now: &jiff::Zoned) -> String {
        let words = Self::words(lock, now);
        match lock {
            _ if !words.is_empty() => words,
            Some(l) if l.mine => format!("lock on origin: this Mac's ({}){}", l.host, l.since(now)),
            _ => "lock on origin: none held".into(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum BuildLock {
    NoneHeld,
    Here { since: String },
    Other { host: String, since: String },
    NoNetwork { mine: bool },
}

pub fn read(kept: &mut Kept, state: &Path, now: i64) -> Result<BuildLock, Error> {
    let Some(text) = kept.there(&state.join("origin-lock.json"), "state/origin-lock.json")? else {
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
