use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::Value;

#[derive(Clone)]
pub(crate) enum WorldFault {
    Unread(Arc<io::Error>),
    NotJson(Arc<serde_json::Error>),
    NoAnswers,
    NoCall(usize),
}

impl fmt::Display for WorldFault {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unread(why) => write!(out, "cannot be read: {why}"),
            Self::NotJson(why) => write!(out, "is not JSON: {why}"),
            Self::NoAnswers => out.write_str("has no answers array"),
            Self::NoCall(at) => write!(out, "has no text call in answers[{at}]"),
        }
    }
}

type Entries = Result<Arc<[Value]>, WorldFault>;

pub(crate) struct GithubWorld {
    path: PathBuf,
    kept: Mutex<Option<(Vec<u8>, Entries)>>,
    parses: AtomicUsize,
}

impl GithubWorld {
    pub(crate) fn at(path: PathBuf) -> Self {
        Self {
            path,
            kept: Mutex::new(None),
            parses: AtomicUsize::new(0),
        }
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    pub(crate) fn parses(&self) -> usize {
        self.parses.load(Ordering::SeqCst)
    }

    pub(crate) fn entries(&self) -> Entries {
        let bytes = fs::read(&self.path).map_err(|why| WorldFault::Unread(Arc::new(why)))?;
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((read, entries)) = &*kept {
            if *read == bytes {
                return entries.clone();
            }
        }
        let entries = self.parse(&bytes);
        *kept = Some((bytes, entries.clone()));
        entries
    }

    fn parse(&self, bytes: &[u8]) -> Entries {
        self.parses.fetch_add(1, Ordering::SeqCst);
        let mut world: Value =
            serde_json::from_slice(bytes).map_err(|why| WorldFault::NotJson(Arc::new(why)))?;
        let Some(Value::Array(answers)) = world.get_mut("answers").map(Value::take) else {
            return Err(WorldFault::NoAnswers);
        };
        match answers.iter().position(|entry| !entry["call"].is_string()) {
            Some(at) => Err(WorldFault::NoCall(at)),
            None => Ok(Arc::from(answers)),
        }
    }
}
