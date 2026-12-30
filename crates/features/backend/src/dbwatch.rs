use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use arc_swap::ArcSwap;
use notify::event::{CreateKind, ModifyKind};
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher as _};
use prw_answers::slices::Slices;
use prw_core::log;
use prw_core::started::Started;
use prw_types::clock;
use prw_types::computer::Computer;
use tokio::sync::Notify;
use tokio::time::{Instant, MissedTickBehavior};
use tokio_util::sync::CancellationToken;

use crate::dataversion::DataVersion;
use crate::eyes::Eyes;
use crate::failedread::FailedRead;
use crate::owedread::OwedRead;
use crate::quietread::QuietRead;
use crate::readfaults::ReadFaults;
use crate::readhealth::ReadHealth;
use crate::slices::Sent;

const POLL: Duration = Duration::from_millis(200);
const NET: Duration = Duration::from_secs(30);
const REOPEN: Duration = Duration::from_secs(1);
const SPAN: &str = "page.read";

pub type SliceReader = Arc<dyn Fn() -> Result<Slices, FailedRead> + Send + Sync>;
pub type HealthHook = Arc<dyn Fn(ReadHealth) -> bool + Send + Sync>;
pub type AsksHandler = Arc<dyn Fn() + Send + Sync>;
pub type Repaint = Arc<dyn Fn() + Send + Sync>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ReadKind {
    #[default]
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

    fn by(self, why: &'static str) -> PageRead {
        PageRead { kind: self, why }
    }

    fn name(self) -> &'static str {
        match self {
            ReadKind::Full => "full",
            ReadKind::Icon => "icon",
        }
    }
}

#[derive(Clone, Copy)]
struct PageRead {
    kind: ReadKind,
    why: &'static str,
}

impl PageRead {
    fn merge(self, next: PageRead) -> PageRead {
        if self.kind.merge(next.kind) == next.kind {
            next
        } else {
            self
        }
    }

    fn timed(self, reader: &SliceReader) -> Result<Slices, FailedRead> {
        let (began, cpu) = (clock::begin(), Computer::thread_cpu());
        let answer = reader();
        let cpu_ms = Computer::thread_cpu_since(cpu).map(Self::ms);
        tracing::info!(
            target: "spans",
            span = SPAN,
            ms = Self::ms(began.elapsed()),
            cpu_ms,
            kind = self.kind.name(),
            why = self.why,
            ok = answer.is_ok(),
            v = Started::version(),
        );
        answer
    }

    fn ms(took: Duration) -> f64 {
        (took.as_secs_f64() * 10_000.0).round() / 10.0
    }
}

pub struct DbWatch {
    db_path: PathBuf,
    slices: Arc<ArcSwap<Slices>>,
    owed: Arc<OwedRead>,
    repaint: Repaint,
    read_slices: SliceReader,
    read_icon: Option<SliceReader>,
    on_asks: AsksHandler,
    watch_wal_file: bool,
    external_wake: Arc<Notify>,
    news: Arc<Notify>,
    eyes: Option<Eyes>,
    health: Option<HealthHook>,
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
            owed: Arc::default(),
            repaint,
            read_slices,
            read_icon: None,
            on_asks,
            watch_wal_file: true,
            external_wake: Arc::new(Notify::new()),
            news: Arc::new(Notify::new()),
            eyes: None,
            health: None,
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
    pub fn with_owed(mut self, owed: Arc<OwedRead>) -> DbWatch {
        self.owed = owed;
        self
    }

    #[must_use]
    pub fn with_eyes(mut self, eyes: Eyes) -> DbWatch {
        self.eyes = Some(eyes);
        self
    }

    #[must_use]
    pub fn with_health(mut self, hook: HealthHook) -> DbWatch {
        self.health = Some(hook);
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

    fn spawn_read(
        &self,
        read: PageRead,
        faults: &mut ReadFaults,
    ) -> tokio::task::JoinHandle<Result<Slices, FailedRead>> {
        faults.started(read.kind);
        let reader = match read.kind {
            ReadKind::Full => {
                self.owed.began();
                Arc::clone(&self.read_slices)
            }
            ReadKind::Icon => Arc::clone(self.read_icon.as_ref().unwrap_or(&self.read_slices)),
        };
        let dispatch = tracing::dispatcher::get_default(Clone::clone);
        tokio::task::spawn_blocking(move || {
            tracing::dispatcher::with_default(&dispatch, || read.timed(&reader))
        })
    }

    fn keep_slices(&self, sent: &mut Sent, next: Slices) -> bool {
        let Some(next) = sent.diff(next) else {
            return false;
        };
        self.slices.store(next);
        true
    }

    async fn next_slice(
        job: &mut Option<tokio::task::JoinHandle<Result<Slices, FailedRead>>>,
    ) -> Result<Slices, FailedRead> {
        let Some(handle) = job.as_mut() else {
            return std::future::pending().await;
        };
        let next = handle
            .await
            .unwrap_or_else(|ended| Err(FailedRead::ended(ended)));
        *job = None;
        next
    }

    async fn answered(
        &self,
        sent: &mut Sent,
        answer: Result<Slices, FailedRead>,
        faults: &mut ReadFaults,
        stop: &CancellationToken,
    ) -> bool {
        let (differs, health) = match answer {
            Ok(slices) => {
                let differs = self.keep_slices(sent, slices);
                if faults.reading() == ReadKind::Full {
                    self.owed.kept();
                }
                (differs, faults.worked())
            }
            Err(failed) => {
                let differs = self.keep_slices(sent, *failed.found);
                (differs, faults.failed(Instant::now(), failed.why))
            }
        };
        if differs {
            (self.repaint)();
        }
        match (health, &self.health) {
            (Some(health), Some(hook)) => self.tell(hook, health, faults, stop).await,
            _ => true,
        }
    }

    async fn tell(
        &self,
        hook: &HealthHook,
        health: ReadHealth,
        faults: &mut ReadFaults,
        stop: &CancellationToken,
    ) -> bool {
        let hook = Arc::clone(hook);
        let kept = tokio::task::spawn_blocking(move || hook(health)).await;
        if kept.unwrap_or(false) {
            faults.kept();
        }
        !stop.is_cancelled()
    }

    async fn run_asks(&self, stop: &CancellationToken) -> bool {
        let on_asks = Arc::clone(&self.on_asks);
        if let Err(why) = tokio::task::spawn_blocking(move || on_asks()).await {
            tracing::debug!(%why, "page reader: asks task failed");
        }
        !stop.is_cancelled()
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

    async fn until(at: Option<Instant>) {
        match at {
            Some(at) => tokio::time::sleep_until(at).await,
            None => std::future::pending().await,
        }
    }

    async fn opened(&self, stop: &CancellationToken) -> Option<DataVersion> {
        let mut failed = false;
        loop {
            match DataVersion::open(&self.db_path) {
                Ok(data) => {
                    if failed {
                        log::action("page reader: the database opened");
                    }
                    return Some(data);
                }
                Err(why) if !failed => {
                    failed = true;
                    log::action(&format!(
                        "page reader: the database could not be opened, trying again every second: {why}"
                    ));
                }
                Err(_) => {}
            }
            tokio::select! {
                () = stop.cancelled() => return None,
                () = tokio::time::sleep(REOPEN) => {}
            }
        }
    }

    pub async fn run(self, stop: CancellationToken) {
        let Some(data) = self.opened(&stop).await else {
            return;
        };
        let wake = Arc::new(Notify::new());
        let _wal_watcher = self
            .watch_wal_file
            .then(|| Self::wal_watcher(&self.db_path, Arc::clone(&wake)))
            .flatten();
        let seen = data.now();
        if !self.run_asks(&stop).await {
            return;
        }
        WatchLoop::start(self, stop, data, wake, seen)
            .await
            .drive()
            .await;
    }
}

struct WatchLoop {
    watch: DbWatch,
    stop: CancellationToken,
    data: DataVersion,
    wake: Arc<Notify>,
    seen: i64,
    sent: Sent,
    faults: ReadFaults,
    slice_job: Option<tokio::task::JoinHandle<Result<Slices, FailedRead>>>,
    slice_dirty: Option<PageRead>,
    icon_at: Option<Instant>,
    quiet: QuietRead,
    tick: tokio::time::Interval,
}

impl WatchLoop {
    async fn start(
        watch: DbWatch,
        stop: CancellationToken,
        data: DataVersion,
        wake: Arc<Notify>,
        seen: i64,
    ) -> WatchLoop {
        let mut faults = ReadFaults::default();
        let slice_job = Some(watch.spawn_read(ReadKind::Full.by("start"), &mut faults));
        let mut tick = tokio::time::interval(POLL);
        tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
        tick.tick().await;
        WatchLoop {
            watch,
            stop,
            data,
            wake,
            seen,
            sent: Sent::default(),
            faults,
            slice_job,
            slice_dirty: None,
            icon_at: None,
            quiet: QuietRead::default(),
            tick,
        }
    }

    async fn drive(mut self) {
        while self.step().await {}
        if let Some(job) = self.slice_job.take() {
            match job.await {
                Ok(Ok(_)) => {}
                Ok(Err(failed)) => {
                    tracing::debug!(why = %failed.why, "page reader: final slice read failed");
                }
                Err(why) => tracing::debug!(%why, "page reader: final slice task failed"),
            }
        }
    }

    async fn step(&mut self) -> bool {
        let icon_due = self.icon_at.map(|at| at + NET);
        let fault_due = self.faults.due();
        let quiet_due = self.quiet.due();
        tokio::select! {
            () = self.stop.cancelled() => false,
            answer = DbWatch::next_slice(&mut self.slice_job) => self.on_answer(answer).await,
            () = DbWatch::polled(&mut self.tick, &self.wake) => self.on_poll().await,
            () = self.watch.external_wake.notified() => self.on_nudge().await,
            () = self.watch.news.notified() => {
                self.changed("news");
                true
            }
            () = self.watch.looked() => {
                self.on_looked();
                true
            }
            () = DbWatch::until(icon_due) => {
                self.on_net();
                true
            }
            () = DbWatch::until(fault_due) => {
                self.on_retry();
                true
            }
            () = DbWatch::until(quiet_due) => {
                self.on_quiet();
                true
            }
        }
    }

    async fn on_answer(&mut self, answer: Result<Slices, FailedRead>) -> bool {
        if !self
            .watch
            .answered(&mut self.sent, answer, &mut self.faults, &self.stop)
            .await
        {
            return false;
        }
        if let Some(next) = self.slice_dirty.take() {
            self.slice_job = Some(self.watch.spawn_read(next, &mut self.faults));
        }
        true
    }

    async fn on_poll(&mut self) -> bool {
        let now = self.data.now();
        if now != self.seen {
            self.seen = now;
            if !self.watch.run_asks(&self.stop).await {
                return false;
            }
            self.changed("change");
        }
        true
    }

    async fn on_nudge(&mut self) -> bool {
        self.seen = self.data.now();
        if !self.watch.run_asks(&self.stop).await {
            return false;
        }
        self.request_full("nudge");
        true
    }

    fn on_looked(&mut self) {
        if self.watch.eyes.as_ref().is_some_and(Eyes::is_seen) && self.watch.owed.waits_for_a_read()
        {
            self.request_full("looked");
        }
    }

    fn on_net(&mut self) {
        if self.watch.looks_away() && self.watch.read_icon.is_some() {
            self.icon_at = None;
            self.ask_read(ReadKind::Icon.by("net"));
        } else {
            self.request_full("net");
        }
    }

    fn on_retry(&mut self) {
        if let Some(kind) = self.faults.fire() {
            self.ask_read(kind.by("retry"));
        }
    }

    fn on_quiet(&mut self) {
        if self.watch.looks_away() {
            self.quiet.covered();
            self.owe();
        } else {
            self.icon_at = None;
            let why = self.quiet.read(Instant::now());
            self.ask_read(ReadKind::Full.by(why));
        }
    }

    fn request_full(&mut self, why: &'static str) {
        self.icon_at = None;
        self.quiet.covered();
        self.ask_read(ReadKind::Full.by(why));
    }

    fn ask_read(&mut self, read: PageRead) {
        if self.slice_job.is_none() {
            self.slice_job = Some(self.watch.spawn_read(read, &mut self.faults));
        } else {
            self.slice_dirty = Some(match self.slice_dirty {
                Some(existing) => existing.merge(read),
                None => read,
            });
        }
    }

    fn changed(&mut self, why: &'static str) {
        if self.watch.looks_away() {
            self.owe();
        } else {
            self.quiet.changed(Instant::now(), why);
        }
    }

    fn owe(&mut self) {
        self.watch.owed.owe();
        self.icon_at.get_or_insert_with(Instant::now);
        (self.watch.repaint)();
    }
}

#[cfg(test)]
#[path = "tests/dbwatch.rs"]
mod tests;
