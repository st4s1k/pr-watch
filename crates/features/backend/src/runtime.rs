use std::collections::BTreeMap;
use std::future::Future;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::Duration;

use arc_swap::ArcSwap;
use prw_action::action::LoopButton;
use prw_core::log::{self, OrLog};
use prw_core::process;
use prw_firstrun::login::CliLogin;
use prw_loop::{Restart, Watcher};
use prw_pr::check::Check;
use prw_store::applock::AppLock;
use prw_store::asks::{Ask, AskRow};
use prw_store::registry::Registry;
use prw_store::store::{Db, Store};
use prw_store::DbChange;
use prw_types::clock;
use prw_types::failure::Failure;
use prw_types::hostpath::HostPath;
use prw_types::leave::Leave;
use prw_types::statedir::StateDir;
use serde_json::json;
use tokio::sync::Notify;
use tokio::task::JoinHandle;
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

use crate::askwrites::{AskAnswered, AskDone, AsksBefore, AsksListed};
use crate::cards::CardRoutes;
use crate::checker::Checker;
use crate::dbwatch::DbWatch;
use crate::error::{Read, Write};
use crate::eyes::{Eyes, SEEN_FOR};
use crate::historytries::HistoryTries;
use crate::inflight::InFlight;
use crate::livework::LiveWork;
use crate::owedread::OwedRead;
use crate::parts::BackendParts;
use crate::prjobs::{PrJobs, PressJobs};
use crate::sessions::SessionRoutes;
use crate::slices::{Sent, Slices};
use crate::slow::Slow;
use crate::stopwaits::StopWaits;
use crate::tasks::Tasks;
use crate::typer::Typer;
use crate::updatepress::UpdatePress;
use crate::writer::{DbWriter, WriteHandle};

type ChangeCallback = Arc<dyn Fn() + Send + Sync>;

pub struct AppRuntime {
    pub state_dir: StateDir,
    pub registry: Arc<Registry>,
    pub parts: Arc<dyn BackendParts>,
    pub watcher: Arc<Watcher>,
    pub slices: Arc<ArcSwap<Slices>>,
    pub(crate) owed: Arc<OwedRead>,
    pub inflight: InFlight,
    pub(crate) history_tries: HistoryTries,
    jobs: PrJobs,
    pub cancel: CancellationToken,
    pub sign_in: Mutex<BTreeMap<String, CliLogin>>,
    pub typer: Typer,
    pub(crate) tokio: tokio::runtime::Handle,
    tasks: Mutex<Option<Tasks>>,
    writer: Mutex<Option<DbWriter>>,
    app_lock: Mutex<Option<AppLock>>,
    show_window: Mutex<Option<SyncSender<()>>>,
    quit_window: Mutex<Option<SyncSender<Leave>>>,
    watch_wake: Arc<Notify>,
    news_wake: Arc<Notify>,
    eyes: Eyes,
    on_change: Arc<Mutex<Option<ChangeCallback>>>,
    stopped: AtomicBool,
}

impl AppRuntime {
    pub fn sweep_old_update(app: &std::path::Path) {
        prw_updates::Updates::sweep_old(app);
    }

    pub fn settle() {
        if std::env::current_dir().is_ok() {
            return;
        }
        let own: Option<PathBuf> = std::env::current_exe()
            .ok()
            .and_then(|exe| Some(exe.parent()?.parent()?.to_path_buf()));
        if let Some(own) = own {
            if let Err(why) = std::env::set_current_dir(&own) {
                tracing::debug!(
                    path = %own.display(),
                    %why,
                    "could not set fallback working directory"
                );
            }
        }
    }

    pub async fn start(
        state_dir: StateDir,
        parts: Arc<dyn BackendParts>,
        lock: AppLock,
        show_window: Option<SyncSender<()>>,
        quit_window: Option<SyncSender<Leave>>,
    ) -> Result<Arc<AppRuntime>, Failure> {
        Self::start_with_tasks(state_dir, parts, lock, show_window, quit_window, true).await
    }

    #[cfg(test)]
    pub(crate) async fn start_idle(
        state_dir: StateDir,
        parts: Arc<dyn BackendParts>,
        lock: AppLock,
    ) -> Result<Arc<AppRuntime>, Failure> {
        Self::start_with_tasks(state_dir, parts, lock, None, None, false).await
    }

    async fn start_with_tasks(
        state_dir: StateDir,
        parts: Arc<dyn BackendParts>,
        lock: AppLock,
        show_window: Option<SyncSender<()>>,
        quit_window: Option<SyncSender<Leave>>,
        spawn_tasks: bool,
    ) -> Result<Arc<AppRuntime>, Failure> {
        Self::settle();
        let wanted =
            prw_core::config::Settings::of(&state_dir).setting("session_list") == json!(true);
        if let Some(done) = prw_install::hook::Hook::new(&state_dir).sync(wanted) {
            log::action(done);
        }
        prw_core::claude::ClaudeSettings::new(&state_dir).drop_old_backups(clock::now());
        let writer = DbWriter::start(&state_dir)
            .inspect_err(|why| log::action(&format!("app: not started: {}", why.line)))?;
        Self::drop_asks_before(&writer, clock::stamp(lock.since())).await;
        let cancel = CancellationToken::new();
        let watch_wake = Arc::new(Notify::new());
        let news_wake = Arc::new(Notify::new());
        let eyes = Eyes::on_tokio_clock(SEEN_FOR);
        let inflight = InFlight::new();
        let jobs = Self::jobs(&state_dir, &parts, &inflight, &cancel, &news_wake);
        let checker: Arc<dyn Check> = Arc::new(Checker::new(
            state_dir.clone(),
            Checker::registry_with(&parts, Arc::new(jobs.clone())),
            Arc::clone(&parts),
        ));
        let registry = Checker::registry_with(&parts, Arc::new(PressJobs(jobs.clone())));
        let lookup = Arc::clone(&parts);
        let itself: Arc<OnceLock<Weak<AppRuntime>>> = Arc::default();
        let watcher = Watcher::with_parts(
            state_dir.clone(),
            Arc::clone(&registry),
            checker,
            parts.watcher_clock(),
            parts.watcher_notifier(),
            Arc::new(move || lookup.watcher_host()),
            Self::restarting(Arc::clone(&itself)),
        );

        let slices = crate::slices::SliceStore::new_store();
        let on_change: Arc<Mutex<Option<ChangeCallback>>> = Arc::new(Mutex::new(None));
        let runtime = Arc::new(AppRuntime {
            state_dir: state_dir.clone(),
            registry,
            parts,
            watcher: Arc::clone(&watcher),
            slices: Arc::clone(&slices),
            owed: Arc::default(),
            inflight,
            history_tries: HistoryTries::default(),
            jobs,
            cancel: cancel.clone(),
            sign_in: Mutex::new(BTreeMap::new()),
            typer: Typer::start(),
            tokio: tokio::runtime::Handle::current(),
            tasks: Mutex::new(None),
            writer: Mutex::new(Some(writer)),
            app_lock: Mutex::new(Some(lock)),
            show_window: Mutex::new(show_window),
            quit_window: Mutex::new(quit_window),
            watch_wake: Arc::clone(&watch_wake),
            news_wake: Arc::clone(&news_wake),
            eyes: eyes.clone(),
            on_change: Arc::clone(&on_change),
            stopped: AtomicBool::new(false),
        });
        if itself.set(Arc::downgrade(&runtime)).is_err() {
            tracing::debug!("runtime self-reference was already initialized");
        }

        if spawn_tasks {
            let mut tasks = Tasks::new(cancel.clone()).with_state_dir(state_dir.clone());
            tasks.spawn("watcher", watcher.run(cancel.clone()));
            tasks.spawn(
                "dbwatch",
                Self::dbwatch(&runtime, on_change, watch_wake, news_wake, eyes).run(cancel.clone()),
            );
            tasks.spawn(
                "sessions",
                SessionRoutes::tick(Arc::clone(&runtime), cancel.clone()),
            );
            tasks.spawn("updates", UpdatePress::follow(Arc::clone(&runtime), cancel));

            *runtime
                .tasks
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(tasks);
            runtime.nudge();
        }
        Ok(runtime)
    }

    fn dbwatch(
        runtime: &Arc<AppRuntime>,
        on_change: Arc<Mutex<Option<ChangeCallback>>>,
        watch_wake: Arc<Notify>,
        news_wake: Arc<Notify>,
        eyes: Eyes,
    ) -> DbWatch {
        let slice_rt = Arc::clone(runtime);
        let icon_rt = Arc::clone(runtime);
        let asks_rt = Arc::clone(runtime);
        let health_dir = runtime.state_dir.clone();
        DbWatch::new(
            runtime.state_dir.db(),
            Arc::clone(&runtime.slices),
            Self::repainting(on_change),
            Arc::new(move || Sent::read(&slice_rt)),
            Arc::new(move || asks_rt.process_asks()),
        )
        .with_icon_read(Arc::new(move || Sent::read_panel(&icon_rt)))
        .with_wake(watch_wake)
        .with_news(news_wake)
        .with_owed(Arc::clone(&runtime.owed))
        .with_eyes(eyes)
        .with_health(Arc::new(move |health| health.tell(&health_dir)))
    }

    fn restarting(itself: Arc<OnceLock<Weak<AppRuntime>>>) -> Restart {
        Arc::new(move || {
            if let Some(runtime) = itself.get().and_then(Weak::upgrade) {
                runtime.leave(Leave::Restart);
            }
        })
    }

    fn repainting(hook: Arc<Mutex<Option<ChangeCallback>>>) -> Arc<dyn Fn() + Send + Sync> {
        Arc::new(move || {
            let cb = hook
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .as_ref()
                .map(Arc::clone);
            if let Some(cb) = cb {
                cb();
            }
        })
    }

    fn jobs(
        state_dir: &StateDir,
        parts: &Arc<dyn BackendParts>,
        inflight: &InFlight,
        cancel: &CancellationToken,
        wake: &Arc<Notify>,
    ) -> PrJobs {
        let work = LiveWork {
            state_dir: state_dir.clone(),
            parts: Arc::clone(parts),
        };
        let wake = Arc::clone(wake);
        PrJobs::new(
            inflight.clone(),
            Arc::new(work),
            cancel.clone(),
            Arc::new(move || wake.notify_one()),
        )
    }

    async fn drop_asks_before(writer: &DbWriter, since: String) {
        let swept = writer.write(AsksBefore { since }).await;
        match swept {
            Ok(Ok(_)) => {}
            Ok(Err(why)) => log::action(&format!("asks: not swept at the start: {}", why.line)),
            Err(why) => log::action(&format!("asks: not swept at the start: {why}")),
        }
    }

    pub fn set_change_hook(&self, cb: ChangeCallback) {
        *self
            .on_change
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(cb);
    }

    pub fn fresh_slices(&self) -> Option<Arc<Slices>> {
        self.owed.fresh(&self.slices)
    }

    pub fn drawn(&self) {
        self.eyes.mark();
    }

    pub fn nudge(&self) {
        self.watch_wake.notify_one();
    }

    pub(crate) fn tell_news(&self) {
        self.news_wake.notify_one();
    }

    #[cfg(test)]
    pub(crate) fn woken(&self) -> bool {
        Self::is_notified(&self.watch_wake)
    }

    #[cfg(test)]
    pub(crate) fn has_news(&self) -> bool {
        Self::is_notified(&self.news_wake)
    }

    #[cfg(test)]
    fn is_notified(wake: &Notify) -> bool {
        let wait = std::pin::pin!(wake.notified());
        let mut seen = std::task::Context::from_waker(std::task::Waker::noop());
        wait.poll(&mut seen).is_ready()
    }

    pub fn reader(&self) -> Result<Db, Read> {
        Ok(Store::open_read(&self.state_dir.db())?)
    }

    pub fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::Acquire)
    }

    pub fn write_handle(&self) -> Result<WriteHandle, Write> {
        let guard = self
            .writer
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.as_ref().ok_or(Write::Closed)?.handle()
    }

    #[track_caller]
    pub fn write<C: DbChange>(
        &self,
        change: C,
    ) -> impl Future<Output = Result<C::Answer, Write>> + '_ {
        let quiet = self.write_quiet(change);
        async move {
            let result = quiet.await;
            self.nudge();
            result
        }
    }

    #[track_caller]
    pub fn write_quiet<C: DbChange>(
        &self,
        change: C,
    ) -> impl Future<Output = Result<C::Answer, Write>> + '_ {
        let loc = std::panic::Location::caller();
        async move {
            let handle = self.write_handle()?;
            let began = clock::begin();
            let result = handle.write(change).await;
            Slow::note(
                &slow_job_place(loc.file(), loc.line()),
                Duration::from_secs_f64(clock::elapsed(began)),
            );
            result
        }
    }

    #[track_caller]
    pub fn write_blocking<C: DbChange>(&self, change: C) -> Result<C::Answer, Write> {
        let result = self.write_blocking_quiet(change);
        self.nudge();
        result
    }

    #[track_caller]
    pub fn write_blocking_quiet<C: DbChange>(&self, change: C) -> Result<C::Answer, Write> {
        let loc = std::panic::Location::caller();
        let handle = self.write_handle()?;
        let began = clock::begin();
        let result = handle.write_blocking(change);
        Slow::note(
            &slow_job_place(loc.file(), loc.line()),
            Duration::from_secs_f64(clock::elapsed(began)),
        );
        result
    }

    pub fn wake_show(&self) {
        let sender = self
            .show_window
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
            .cloned();
        if let Some(sender) = sender {
            if let Err(why) = sender.try_send(()) {
                tracing::debug!(%why, "could not wake show window channel");
            }
        }
    }

    pub fn request_quit(self: &Arc<Self>) {
        self.leave(Leave::Quit);
    }

    fn leave(self: &Arc<Self>, leave: Leave) -> bool {
        let sender = self
            .quit_window
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
            .cloned();
        if let Some(sender) = sender {
            if let Err(why) = sender.try_send(leave) {
                tracing::debug!(%why, "could not send leave signal to window");
            }
            true
        } else {
            let rt = Arc::clone(self);
            self.tokio.spawn(async move {
                rt.shutdown(leave.reason()).await;
            });
            false
        }
    }

    pub fn lock_held(&self) -> bool {
        self.app_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_some()
    }

    pub fn process_asks(self: &Arc<Self>) {
        let has_any = self
            .reader()
            .ok()
            .and_then(|conn| {
                conn.rx()
                    .query_row("SELECT EXISTS(SELECT 1 FROM asks)", [], |row| {
                        row.get::<_, i64>(0)
                    })
                    .ok()
            })
            .is_some_and(|n| n != 0);
        if !has_any {
            return;
        }
        let Ok(Ok(asks)) = self.write_blocking_quiet(AsksListed) else {
            return;
        };
        if asks.is_empty() {
            return;
        }
        for row in asks {
            self.run_ask(&row);
        }
    }

    fn run_ask(self: &Arc<Self>, row: &AskRow) {
        let id = row.id;
        match row.kind {
            Ask::ShowWindow => {
                self.wake_show();
                self.write_blocking_quiet(AskDone { id })
                    .or_log("finish ask");
            }
            Ask::Quit => {
                let uninstall = row
                    .body
                    .get("uninstall")
                    .and_then(serde_json::Value::as_bool)
                    == Some(true);
                if uninstall {
                    self.answer_uninstall_quit(id);
                } else {
                    let at = clock::stamp(clock::now());
                    let answer = json!({"ok": true});
                    self.write_blocking_quiet(AskAnswered {
                        id,
                        ok: true,
                        answer,
                        at,
                    })
                    .or_log("finish ask");
                    self.request_quit();
                }
            }
            Ask::Status => self.answer_button(id, LoopButton::Status),
            Ask::Shutdown => self.answer_button(id, LoopButton::Shutdown),
            Ask::PowerOn => self.answer_button(id, LoopButton::PowerOn),
            Ask::Reopen => self.answer_button(id, LoopButton::Reopen),
            Ask::Run => self.answer_button(id, LoopButton::Run),
        }
    }

    fn answer_uninstall_quit(self: &Arc<Self>, id: i64) {
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        let has_window = self.leave(Leave::Uninstall(Some(prw_types::leave::LoginReply::new(
            tx,
        ))));
        let rt = Arc::clone(self);
        self.spawn_task("ask", async move {
            let login = if has_window {
                rt.tokio
                    .spawn_blocking(move || rx.recv_timeout(Duration::from_secs(4)).ok().flatten())
                    .await
                    .ok()
                    .flatten()
            } else {
                None
            };
            let mut answer = json!({"ok": true});
            if let Some(outcome) = login {
                answer["login_item"] = match outcome {
                    Ok(()) => json!({"removed": true}),
                    Err(why) => json!({"removed": false, "error": why}),
                };
            }
            let at = clock::stamp(clock::now());
            rt.write_quiet(AskAnswered {
                id,
                ok: true,
                answer,
                at,
            })
            .await
            .or_log("finish ask");
        });
    }

    fn answer_button(self: &Arc<Self>, id: i64, button: LoopButton) {
        let Some(flight) = self.inflight.try_enter(&format!("ask {id}")) else {
            return;
        };
        let rt = Arc::clone(self);
        self.spawn_task("ask", async move {
            let mut answer = rt.watcher.act(button).await;
            let read = Arc::clone(&rt);
            let status = rt.spawn_beside(move || {
                CardRoutes::status_typed(&read.state_dir, &read.registry, &*read.parts, Some(&read))
            });
            if let Ok(Ok(state)) = status.await {
                answer["status"] = state;
            }
            let ok = answer["ok"] == true;
            let at = clock::stamp(clock::now());
            rt.write_quiet(AskAnswered { id, ok, answer, at })
                .await
                .or_log("finish ask");
            drop(flight);
        });
    }

    pub(crate) fn spawn_beside<R: Send + 'static>(
        &self,
        work: impl FnOnce() -> R + Send + 'static,
    ) -> JoinHandle<R> {
        self.tokio
            .spawn_blocking(move || process::beside_the_check(work))
    }

    pub fn block_on<F: Future>(&self, future: F) -> F::Output {
        self.tokio.block_on(future)
    }

    fn spawn_task(&self, name: &'static str, task: impl Future<Output = ()> + Send + 'static) {
        let _guard = self.tokio.enter();
        if let Some(tasks) = self
            .tasks
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_mut()
        {
            tasks.spawn(name, task);
        }
    }

    pub async fn shutdown(&self, reason: &str) {
        if self.stopped.swap(true, Ordering::AcqRel) {
            return;
        }
        let waits = StopWaits::read();
        let typed_by = Instant::now() + waits.tasks + waits.typed;
        self.cancel.cancel();
        self.watch_wake.notify_one();
        let tasks = self
            .tasks
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        if let Some(mut tasks) = tasks {
            tasks.stop(waits.tasks).await;
        }
        let check_by = self.watcher.end_running();
        let running = tokio::task::block_in_place(|| self.jobs.left_after(waits.jobs));
        if running > 0 {
            log::action(&format!(
                "app: {running} PR job(s) still ran at the stop: the next start reads them again"
            ));
        }
        let left = self.typer.left();
        if left > 0 {
            log::action(&format!("app: stops once {left} chat message(s) are typed"));
        }
        if !tokio::task::block_in_place(|| {
            self.typer
                .finish(typed_by.saturating_duration_since(Instant::now()))
        }) {
            let left = self.typer.left();
            log::action(&format!("app: {left} chat message(s) were not typed"));
        }
        self.watcher.wait_ended(check_by).await;
        let writer = self
            .writer
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        drop(writer);
        let lock = self
            .app_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        if self.watcher.stuck() {
            std::mem::forget(lock);
        } else {
            drop(lock);
        }
        log::action(&format!("app: stopped ({reason})"));
    }
}

fn slow_job_place(file: &str, line: u32) -> String {
    format!("DB job at {}:{line}", HostPath::to_slashes(file))
}

#[cfg(test)]
#[path = "tests/runtime.rs"]
pub(crate) mod tests;
