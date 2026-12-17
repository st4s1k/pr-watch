use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use arc_swap::ArcSwap;
use notify::event::{CreateKind, ModifyKind};
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher as _};
use serde_json::Value;
use tokio::sync::{watch, Notify};
use tokio::time::{Instant, MissedTickBehavior};
use tokio_util::sync::CancellationToken;

use crate::dataversion::DataVersion;
use crate::eyes::Eyes;
use crate::slices::{Sent, Slices};

const POLL: Duration = Duration::from_millis(200);
const NET: Duration = Duration::from_secs(30);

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
    external_wake: Arc<Notify>,
    news: Arc<Notify>,
    eyes: Option<Eyes>,
    checking: Option<watch::Receiver<bool>>,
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
            external_wake: Arc::new(Notify::new()),
            news: Arc::new(Notify::new()),
            eyes: None,
            checking: None,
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
    pub fn with_checking(mut self, checking: watch::Receiver<bool>) -> DbWatch {
        self.checking = Some(checking);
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

    fn spawn_slices(&self) -> tokio::task::JoinHandle<Vec<(&'static str, Value)>> {
        let reader = Arc::clone(&self.read_slices);
        tokio::task::spawn_blocking(move || reader())
    }

    fn apply_slices(&self, sent: &mut Sent, pairs: &[(&'static str, Value)]) {
        let changed = sent.diff(pairs);
        if !changed.is_empty() {
            Slices::update(&self.slices, &changed);
            (self.repaint)();
        }
    }

    async fn next_slice(
        job: &mut Option<tokio::task::JoinHandle<Vec<(&'static str, Value)>>>,
    ) -> Vec<(&'static str, Value)> {
        let Some(handle) = job.as_mut() else {
            return std::future::pending().await;
        };
        let pairs = handle.await.unwrap_or_default();
        *job = None;
        pairs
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
        job: &mut Option<tokio::task::JoinHandle<Vec<(&'static str, Value)>>>,
        dirty: &mut bool,
    ) {
        if job.is_none() {
            *job = Some(self.spawn_slices());
        } else {
            *dirty = true;
        }
    }

    fn looks_away(&self) -> bool {
        let unseen = self.eyes.as_ref().is_some_and(|eyes| !eyes.is_seen());
        unseen && self.checking.as_ref().is_some_and(|rx| *rx.borrow())
    }

    async fn looked(&self) {
        match &self.eyes {
            Some(eyes) => eyes.looked().await,
            None => std::future::pending().await,
        }
    }

    async fn check_ended(checking: &mut Option<watch::Receiver<bool>>) {
        let Some(rx) = checking.as_mut() else {
            return std::future::pending().await;
        };
        loop {
            if rx.changed().await.is_err() {
                return std::future::pending().await;
            }
            if !*rx.borrow_and_update() {
                return;
            }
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
        let mut slice_job = Some(self.spawn_slices());
        let mut slice_dirty = false;
        let mut old: Option<Instant> = None;
        let mut checking = self.checking.clone();

        let mut tick = tokio::time::interval(POLL);
        tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
        tick.tick().await;
        loop {
            let mut read = false;
            tokio::select! {
                () = stop.cancelled() => return,
                pairs = Self::next_slice(&mut slice_job) => {
                    self.apply_slices(&mut sent, &pairs);
                    if slice_dirty {
                        slice_dirty = false;
                        slice_job = Some(self.spawn_slices());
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
                        read = self.changed(&mut old);
                    }
                }
                () = self.external_wake.notified() => {
                    seen = data.now();
                    if !self.run_asks(&stop).await {
                        return;
                    }
                    old = None;
                    read = true;
                }
                () = self.news.notified() => {
                    read = self.changed(&mut old);
                }
                () = self.looked() => {
                    if self.eyes.as_ref().is_some_and(Eyes::is_seen) {
                        read = old.take().is_some();
                    }
                }
                () = Self::check_ended(&mut checking) => {
                    let now = data.now();
                    let moved = now != seen;
                    seen = now;
                    if moved && !self.run_asks(&stop).await {
                        return;
                    }
                    read = old.take().is_some() || moved;
                }
                () = Self::net(old) => {
                    old = None;
                    read = true;
                }
            }
            if read {
                self.ask_read(&mut slice_job, &mut slice_dirty);
            }
        }
    }

    fn changed(&self, old: &mut Option<Instant>) -> bool {
        if !self.looks_away() {
            *old = None;
            return true;
        }
        old.get_or_insert_with(Instant::now);
        (self.repaint)();
        false
    }
}

#[cfg(test)]
#[path = "tests/dbwatch.rs"]
mod tests;
