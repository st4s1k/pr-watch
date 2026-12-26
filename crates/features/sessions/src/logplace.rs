use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use prw_core::cli::log::SessionLog;

use crate::record::Record;

const RESCAN_AFTER: i64 = 10 * 60;

struct Scanned {
    at: i64,
    found: Option<PathBuf>,
}

static SCANNED: Mutex<Option<HashMap<String, Scanned>>> = Mutex::new(None);

pub struct LogPlace {
    paths: HashMap<String, PathBuf>,
}

impl LogPlace {
    pub fn of(sessions: &[&Record], now: i64) -> LogPlace {
        let mut paths = HashMap::new();
        let mut lost = Vec::new();
        for session in sessions {
            let Some(conv) = session.conversation.as_ref() else {
                continue;
            };
            let own = if SessionLog::may_be_elsewhere(session.cli) {
                session.cli.folder_log(Path::new(&session.folder), conv)
            } else {
                session
                    .cli
                    .conversation_log(Path::new(&session.folder), conv)
            };
            match own {
                Some(path) => {
                    paths.insert(session.id.to_string(), path);
                }
                None if SessionLog::may_be_elsewhere(session.cli) => lost.push(*session),
                None => {}
            }
        }
        Self::scan(&mut paths, &lost, now);
        LogPlace { paths }
    }

    pub fn keep_only(sessions: &[&Record]) {
        let live: Vec<String> = sessions
            .iter()
            .filter_map(|session| session.conversation.as_ref().map(ToString::to_string))
            .collect();
        if let Some(scanned) = Self::kept().as_mut() {
            scanned.retain(|conv, _| live.contains(conv));
        }
    }

    pub fn path(&self, session: &Record) -> Option<PathBuf> {
        self.paths.get(session.id.as_str()).cloned()
    }

    fn kept() -> std::sync::MutexGuard<'static, Option<HashMap<String, Scanned>>> {
        SCANNED
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn scan(paths: &mut HashMap<String, PathBuf>, lost: &[&Record], now: i64) {
        let mut asking = Vec::new();
        {
            let mut guard = Self::kept();
            let scanned = guard.get_or_insert_with(HashMap::new);
            for session in lost {
                let Some(conv) = session.conversation.as_ref() else {
                    continue;
                };
                let kept = scanned.get(conv.as_str());
                match kept {
                    Some(Scanned {
                        found: Some(path), ..
                    }) if path.is_file() => {
                        paths.insert(session.id.to_string(), path.clone());
                    }
                    Some(Scanned { found: None, at }) if now - *at < RESCAN_AFTER => {}
                    _ => asking.push(*session),
                }
            }
        }
        if asking.is_empty() {
            return;
        }
        let ids: Vec<_> = asking
            .iter()
            .filter_map(|session| session.conversation.as_ref())
            .collect();
        let found = SessionLog::claude_by_ids(&ids);
        let mut guard = Self::kept();
        let scanned = guard.get_or_insert_with(HashMap::new);
        for session in asking {
            let Some(conv) = session.conversation.as_ref() else {
                continue;
            };
            let path = found.get(conv.as_str()).cloned();
            if let Some(path) = &path {
                paths.insert(session.id.to_string(), path.clone());
            }
            scanned.insert(
                conv.to_string(),
                Scanned {
                    at: now,
                    found: path,
                },
            );
        }
    }
}
