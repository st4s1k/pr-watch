use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use arc_swap::ArcSwap;
use notify::event::{CreateKind, ModifyKind};
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher as _};
use prw_answers::slices::Slices;
use tokio::sync::Notify;
use tokio::time::{Instant, MissedTickBehavior};
use tokio_util::sync::CancellationToken;

use crate::dataversion::DataVersion;
use crate::eyes::Eyes;
use crate::slices::{Sent, SliceStore};

const POLL: Duration = Duration::from_millis(200);
const NET: Duration = Duration::from_secs(30);

pub type SliceReader = Arc<dyn Fn() -> Slices + Send + Sync>;
pub type AsksHandler = Arc<dyn Fn() + Send + Sync>;
pub type Repaint = Arc<dyn Fn() + Send + Sync>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ReadKind {
    Full,
    Icon,
}

impl ReadKind {
    fn merge(self, next: ReadKind) -> ReadKind {
        match (self, next) {
            (ReadKind::Full, _) | (_, ReadKind::Full) => ReadKind::Full,
            (ReadKind::Icon, ReadKind::Icon) => ReadKind::Icon,
        }
    }
}

pub struct DbWatch {
    db_path: PathBuf,
    slices: Arc<ArcSwap<Slices>>,
    repaint: Repaint,
    read_slices: SliceReader,
    read_icon: Option<SliceReader>,
    on_asks: AsksHandler,
    watch_wal_file: bool,
    external_wake: Arc<Notify>,
    news: Arc<Notify>,
    eyes: Option<Eyes>,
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
            read_icon: None,
            on_asks,
            watch_wal_file: true,
            external_wake: Arc::new(Notify::new()),
            news: Arc::new(Notify::new()),
            eyes: None,
        }
    }

    #[must_use]
    pub fn with_wal_watch(mut self, enabled: bool) -> DbWatch {
        self.watch_wal_file = enabled;
        self
    }

    #[must_use]
    pub fn with_wake(mut self, wake: Arc<Notify>) -> DbWatch {
        self.external_wake = wake;
        self
    }

    #[must_use]
    pub fn with_news(mut self, news: Arc<Notify>) -> DbWatch {
        self.news = news;
        self
    }

    #[must_use]
    pub fn with_eyes(mut self, eyes: Eyes) -> DbWatch {
        self.eyes = Some(eyes);
        self
    }

    #[must_use]
    pub fn with_icon_read(mut self, reader: SliceReader) -> DbWatch {
        self.read_icon = Some(reader);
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

    fn spawn_read(&self, kind: ReadKind) -> tokio::task::JoinHandle<Slices> {
        let reader = match kind {
            ReadKind::Full => Arc::clone(&self.read_slices),
            ReadKind::Icon => Arc::clone(self.read_icon.as_ref().unwrap_or(&self.read_slices)),
        };
        tokio::task::spawn_blocking(move || reader())
    }

    fn apply_slices(&self, sent: &mut Sent, next: &Slices) {
        if sent.diff(next) {
            SliceStore::update(&self.slices, next);
            (self.repaint)();
        }
    }

    async fn next_slice(job: &mut Option<tokio::task::JoinHandle<Slices>>) -> Slices {
        let Some(handle) = job.as_mut() else {
            return std::future::pending().await;
        };
        let next = handle.await.unwrap_or_default();
        *job = None;
        next
    }

    async fn run_asks(&self, stop: &CancellationToken) -> bool {
        let on_asks = Arc::clone(&self.on_asks);
        let mut handle = tokio::task::spawn_blocking(move || on_asks());
        tokio::select! {
            () = stop.cancelled() => false,
            _ = &mut handle => !stop.is_cancelled(),
        }
    }

    fn ask_read(
        &self,
        kind: ReadKind,
        job: &mut Option<tokio::task::JoinHandle<Slices>>,
        dirty: &mut Option<ReadKind>,
    ) {
        if job.is_none() {
            *job = Some(self.spawn_read(kind));
        } else {
            *dirty = Some(match *dirty {
                Some(existing) => existing.merge(kind),
                None => kind,
            });
        }
    }

    fn looks_away(&self) -> bool {
        self.eyes.as_ref().is_some_and(|eyes| !eyes.is_seen())
    }

    async fn looked(&self) {
        match &self.eyes {
            Some(eyes) => eyes.looked().await,
            None => std::future::pending().await,
        }
    }

    async fn polled(tick: &mut tokio::time::Interval, wake: &Notify) {
        tokio::select! {
            _ = tick.tick() => {}
            () = wake.notified() => {}
        }
    }

    async fn net(old: Option<Instant>) {
        match old {
            Some(at) => tokio::time::sleep_until(at + NET).await,
            None => std::future::pending().await,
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
        if !self.run_asks(&stop).await {
            return;
        }
        let mut slice_job = Some(self.spawn_read(ReadKind::Full));
        let mut slice_dirty: Option<ReadKind> = None;
        let mut full_owed = false;
        let mut icon_at: Option<Instant> = None;

        let mut tick = tokio::time::interval(POLL);
        tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
        tick.tick().await;
        loop {
            let mut read: Option<ReadKind> = None;
            tokio::select! {
                () = stop.cancelled() => return,
                pairs = Self::next_slice(&mut slice_job) => {
                    self.apply_slices(&mut sent, &pairs);
                    if let Some(next_kind) = slice_dirty.take() {
                        slice_job = Some(self.spawn_read(next_kind));
                    }
                    continue;
                }
                () = Self::polled(&mut tick, &wake) => {
                    let now = data.now();
                    if now != seen {
                        seen = now;
                        if !self.run_asks(&stop).await {
                            return;
                        }
                        read = self.changed(&mut full_owed, &mut icon_at);
                    }
                }
                () = self.external_wake.notified() => {
                    seen = data.now();
                    if !self.run_asks(&stop).await {
                        return;
                    }
                    full_owed = false;
                    icon_at = None;
                    read = Some(ReadKind::Full);
                }
                () = self.news.notified() => {
                    read = self.changed(&mut full_owed, &mut icon_at);
                }
                () = self.looked() => {
                    if self.eyes.as_ref().is_some_and(Eyes::is_seen) && full_owed {
                        full_owed = false;
                        icon_at = None;
                        read = Some(ReadKind::Full);
                    }
                }
                () = Self::net(icon_at) => {
                    icon_at = None;
                    if self.looks_away() && self.read_icon.is_some() {
                        read = Some(ReadKind::Icon);
                    } else {
                        full_owed = false;
                        read = Some(ReadKind::Full);
                    }
                }
            }
            if let Some(kind) = read {
                self.ask_read(kind, &mut slice_job, &mut slice_dirty);
            }
        }
    }

    fn changed(&self, full_owed: &mut bool, icon_at: &mut Option<Instant>) -> Option<ReadKind> {
        if !self.looks_away() {
            *full_owed = false;
            *icon_at = None;
            return Some(ReadKind::Full);
        }
        *full_owed = true;
        icon_at.get_or_insert_with(Instant::now);
        (self.repaint)();
        None
    }
}

#[cfg(test)]
#[path = "tests/dbwatch.rs"]
mod tests;
