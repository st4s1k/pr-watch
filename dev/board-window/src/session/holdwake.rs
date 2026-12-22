use crate::control::start::STOPPED;
use crate::filechange::FileChange;
use notify::{Event, RecursiveMode, Watcher};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{sync_channel, Receiver, RecvTimeoutError};
use std::time::Duration;

pub struct HoldWake {
    heard: Receiver<()>,
    _watcher: Option<Box<dyn Watcher + Send>>,
}

impl HoldWake {
    pub fn unwatched(heard: Receiver<()>) -> HoldWake {
        HoldWake {
            heard,
            _watcher: None,
        }
    }
    pub fn on(state: &Path) -> HoldWake {
        let (tell, heard) = sync_channel(1);
        let on_event = move |event: notify::Result<Event>| {
            if Self::stirs(&event) {
                let _ = tell.try_send(());
            }
        };
        let watcher = notify::recommended_watcher(on_event)
            .ok()
            .and_then(|mut w| {
                w.watch(state, RecursiveMode::NonRecursive).ok()?;
                Some(Box::new(w) as Box<dyn Watcher + Send>)
            });
        HoldWake {
            heard,
            _watcher: watcher,
        }
    }

    pub fn stirs(event: &notify::Result<Event>) -> bool {
        let may_have_missed_some = event.as_ref().map_or(true, Event::need_rescan);
        may_have_missed_some || FileChange::of(event).is_some_and(|e| Self::wakes(&e.paths))
    }

    pub fn wakes(paths: &[PathBuf]) -> bool {
        paths.iter().any(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| {
                    name == "holds.json" || name == STOPPED || name.starts_with(".restart-")
                })
        })
    }

    pub fn wait(&self, seconds: u64) {
        let full = Duration::from_secs(seconds);
        if let Err(RecvTimeoutError::Disconnected) = self.heard.recv_timeout(full) {
            std::thread::sleep(full);
        }
    }
}
