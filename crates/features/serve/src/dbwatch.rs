use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use arc_swap::ArcSwap;
use notify::event::{CreateKind, ModifyKind};
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher as _};
use serde_json::Value;
use tokio::sync::Notify;
use tokio::time::MissedTickBehavior;
use tokio_util::sync::CancellationToken;

use crate::dataversion::DataVersion;
use crate::slices::{Sent, Slices};

const POLL: Duration = Duration::from_millis(200);

pub type SliceReader = Arc<dyn Fn() -> Vec<(&'static str, Value)> + Send + Sync>;
pub type AsksHandler = Arc<dyn Fn() + Send + Sync>;
pub type Repaint = Arc<dyn Fn() + Send + Sync>;

pub struct DbWatch {
    db_path: PathBuf,
    slices: Arc<ArcSwap<Slices>>,
    repaint: Repaint,
    read_slices: SliceReader,
    on_asks: AsksHandler,
    watch_wal_file: bool,
}

impl DbWatch {
    pub fn new(
        db_path: PathBuf,
        slices: Arc<ArcSwap<Slices>>,
        repaint: Repaint,
        read_slices: SliceReader,
        on_asks: AsksHandler,
    ) -> DbWatch {
        DbWatch {
            db_path,
            slices,
            repaint,
            read_slices,
            on_asks,
            watch_wal_file: true,
        }
    }

    #[must_use]
    pub fn with_wal_watch(mut self, enabled: bool) -> DbWatch {
        self.watch_wal_file = enabled;
        self
    }

    fn wal_watcher(db_path: &Path, wake: Arc<Notify>) -> Option<RecommendedWatcher> {
        let folder = db_path.parent()?;
        let wal_name = format!(
            "{}-wal",
            db_path.file_name().and_then(|n| n.to_str()).unwrap_or("")
        );
        let db_name = db_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let mut watcher =
            notify::recommended_watcher(move |event: Result<notify::Event, notify::Error>| {
                let Ok(event) = event else {
                    return;
                };
                if !matches!(
                    event.kind,
                    EventKind::Modify(ModifyKind::Data(_) | ModifyKind::Any)
                        | EventKind::Create(CreateKind::File | CreateKind::Any)
                        | EventKind::Any
                ) {
                    return;
                }
                let hits = event.paths.iter().any(|path| {
                    path.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|name| name == wal_name || name == db_name)
                });
                if hits {
                    wake.notify_one();
                }
            })
            .ok()?;
        watcher.watch(folder, RecursiveMode::NonRecursive).ok()?;
        Some(watcher)
    }

    async fn refresh(&self, sent: &mut Sent) {
        let on_asks = Arc::clone(&self.on_asks);
        let reader = Arc::clone(&self.read_slices);
        let pairs = tokio::task::spawn_blocking(move || {
            on_asks();
            reader()
        })
        .await
        .unwrap_or_default();
        let changed = sent.diff(&pairs);
        if !changed.is_empty() {
            Slices::update(&self.slices, &changed);
            (self.repaint)();
        }
    }

    pub async fn run(self, stop: CancellationToken) {
        let Some(data) = DataVersion::open(&self.db_path) else {
            return;
        };
        let wake = Arc::new(Notify::new());
        let _wal_watcher = self
            .watch_wal_file
            .then(|| Self::wal_watcher(&self.db_path, Arc::clone(&wake)))
            .flatten();
        let mut seen = data.now();
        let mut sent = Sent::default();
        self.refresh(&mut sent).await;

        let mut tick = tokio::time::interval(POLL);
        tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
        tick.tick().await;
        loop {
            tokio::select! {
                () = stop.cancelled() => return,
                _ = tick.tick() => {}
                () = wake.notified() => {}
            }
            let now = data.now();
            if now != seen {
                seen = now;
                self.refresh(&mut sent).await;
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/dbwatch.rs"]
mod tests;
