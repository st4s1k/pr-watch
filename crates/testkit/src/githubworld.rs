use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::Value;

pub(crate) struct GithubWorld {
    path: PathBuf,
    kept: Mutex<(Vec<u8>, Arc<[Value]>)>,
    parses: AtomicUsize,
}

impl GithubWorld {
    pub(crate) fn at(path: PathBuf) -> Self {
        Self {
            path,
            kept: Mutex::new((Vec::new(), Arc::from(Vec::new()))),
            parses: AtomicUsize::new(0),
        }
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    pub(crate) fn parses(&self) -> usize {
        self.parses.load(Ordering::SeqCst)
    }

    pub(crate) fn entries(&self) -> Arc<[Value]> {
        let bytes = fs::read(&self.path).unwrap_or_default();
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        let (read, entries) = &mut *kept;
        if *read != bytes {
            *entries = Arc::from(self.parse(&bytes));
            *read = bytes;
        }
        Arc::clone(entries)
    }

    fn parse(&self, bytes: &[u8]) -> Vec<Value> {
        self.parses.fetch_add(1, Ordering::SeqCst);
        std::str::from_utf8(bytes)
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(text).ok())
            .and_then(|world| match world {
                Value::Object(mut fields) => match fields.remove("answers") {
                    Some(Value::Array(answers)) => Some(answers),
                    _ => None,
                },
                _ => None,
            })
            .unwrap_or_default()
            .into_iter()
            .filter(|entry| entry["call"].is_string())
            .collect()
    }
}
