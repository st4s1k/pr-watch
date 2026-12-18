use std::collections::BTreeMap;
use std::future::Future;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::Duration;

use arc_swap::ArcSwap;
use prw_action::action::LoopButton;
use prw_core::laststatus::LastStatus;
use prw_core::log::{self, OrLog};
use prw_firstrun::login::CliLogin;
use prw_loop::{Restart, Watcher};
use prw_pr::check::Check;
use prw_store::applock::AppLock;
use prw_store::asks::{Ask, AskRow, Asks};
use prw_store::registry::Registry;
use prw_store::store::{Db, Store};
use prw_types::clock;
use prw_types::failure::Failure;
use prw_types::leave::Leave;
use prw_types::statedir::StateDir;
use serde_json::json;
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;

use crate::cards::CardRoutes;
use crate::checker::Checker;
use crate::dbwatch::DbWatch;
use crate::error::{Read, Write};
use crate::eyes::{Eyes, SEEN_FOR};
use crate::inflight::InFlight;
use crate::livework::LiveWork;
use crate::parts::BackendParts;
use crate::prjobs::{PrJobs, PressJobs};
use crate::sessions::SessionRoutes;
use crate::slices::{Sent, Slices};
use crate::slow::Slow;
use crate::tasks::Tasks;
use crate::typer::Typer;
use crate::updatepress::UpdatePress;
use crate::writer::{DbWriter, WriteHandle};

const STOP: Duration = Duration::from_secs(5);
const TYPED: Duration = Duration::from_secs(20);

type ChangeCallback = Arc<dyn Fn() + Send + Sync>;

pub struct AppRuntime {
    pub state_dir: StateDir,
    pub registry: Arc<Registry>,
    pub parts: Arc<dyn BackendParts>,
    pub watcher: Arc<Watcher>,
    pub last: LastStatus,
    pub slices: Arc<ArcSwap<Slices>>,
    pub inflight: InFlight,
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
    eyes: Eyes,
    on_change: Arc<Mutex<Option<ChangeCallback>>>,
    stopped: AtomicBool,
}

impl AppRuntime {
    pub fn settle() {
        if std::env::current_dir().is_ok() {
            return;
        }
        let own: Option<PathBuf> = std::env::current_exe()
            .ok()
            .and_then(|exe| Some(exe.parent()?.parent()?.to_path_buf()));
        if let Some(own) = own {
            let _ = std::env::set_current_dir(own);
        }
    }

    pub async fn start(
        state_dir: StateDir,
        parts: Arc<dyn BackendParts>,
        lock: AppLock,
        show_window: Option<SyncSender<()>>,
        quit_window: Option<SyncSender<Leave>>,
    ) -> Result<Arc<AppRuntime>, Failure> {
        Self::settle();
        let wanted =
            prw_core::config::Settings::of(&state_dir).setting("session_list") == json!(true);
        if let Some(done) = prw_install::hook::Hook::new(&state_dir).sync(wanted) {
            log::action(done);
        }
        let writer = DbWriter::start(&state_dir)?;
        Self::drop_asks_before(&writer, clock::stamp(lock.since())).await;
        let cancel = CancellationToken::new();
        let watch_wake = Arc::new(Notify::new());
        let news_wake = Arc::new(Notify::new());
        let eyes = Eyes::on_tokio_clock(SEEN_FOR);
        let inflight = InFlight::new();
        let jobs = Self::jobs(&state_dir, &parts, &inflight, &cancel, &news_wake);
        let checker: Arc<dyn Check> = Arc::new(Checker {
            state_dir: state_dir.clone(),
            registry: Checker::registry_with(&parts, Arc::new(jobs.clone())),
            parts: Arc::clone(&parts),
        });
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

        let slices = Slices::new_store();
        let on_change: Arc<Mutex<Option<ChangeCallback>>> = Arc::new(Mutex::new(None));
        let runtime = Arc::new(AppRuntime {
            state_dir: state_dir.clone(),
            registry,
            parts,
            watcher: Arc::clone(&watcher),
            last: LastStatus::default(),
            slices: Arc::clone(&slices),
            inflight,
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
            eyes: eyes.clone(),
            on_change: Arc::clone(&on_change),
            stopped: AtomicBool::new(false),
        });
        let _ = itself.set(Arc::downgrade(&runtime));

        let mut tasks = Tasks::new(cancel.clone()).with_state_dir(state_dir.clone());
        tasks.spawn("watcher", watcher.run(cancel.clone()));

        let repaint = Self::repainting(Arc::clone(&on_change));
        let slice_rt = Arc::clone(&runtime);
        let slice_reader = Arc::new(move || Sent::read(&slice_rt));
        let asks_rt = Arc::clone(&runtime);
        let asks_handler = Arc::new(move || asks_rt.process_asks());
        let dbwatch = DbWatch::new(
            state_dir.db(),
            Arc::clone(&slices),
            repaint,
            slice_reader,
            asks_handler,
        )
        .with_wake(Arc::clone(&watch_wake))
        .with_news(news_wake)
        .with_eyes(eyes);
        tasks.spawn("dbwatch", dbwatch.run(cancel.clone()));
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
        Ok(runtime)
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
        let swept = writer
            .write(move |db| {
                let asks = Asks::on(db);
                asks.drop_asks_before(&since)?;
                asks.sweep_answers(&since)
            })
            .await;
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

    pub fn drawn(&self) {
        self.eyes.mark();
    }

    pub fn nudge(&self) {
        self.watch_wake.notify_one();
    }

    pub fn wake_watcher(&self) {
        let watcher = Arc::clone(&self.watcher);
        self.spawn_task("wait-clear-run", async move {
            let _ = watcher.act(LoopButton::Run).await;
        });
    }

    pub fn reader(&self) -> Result<Db, Read> {
        Ok(Store::open_read(&self.state_dir.db())?)
    }

    pub fn write_handle(&self) -> Result<WriteHandle, Write> {
        let guard = self
            .writer
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.as_ref().ok_or(Write::Closed)?.handle()
    }

    #[track_caller]
    pub fn write<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Db) -> T + Send + 'static,
    ) -> impl Future<Output = Result<T, Write>> + '_ {
        let quiet = self.write_quiet(job);
        async move {
            let result = quiet.await;
            self.nudge();
            result
        }
    }

    #[track_caller]
    pub fn write_quiet<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Db) -> T + Send + 'static,
    ) -> impl Future<Output = Result<T, Write>> + '_ {
        let loc = std::panic::Location::caller();
        async move {
            let handle = self.write_handle()?;
            let began = clock::begin();
            let result = handle.write(job).await;
            Slow::note(
                &format!("DB job at {}:{}", loc.file(), loc.line()),
                Duration::from_secs_f64(clock::elapsed(began)),
            );
            result
        }
    }

    #[track_caller]
    pub fn write_blocking<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Db) -> T + Send + 'static,
    ) -> Result<T, Write> {
        let result = self.write_blocking_quiet(job);
        self.nudge();
        result
    }

    #[track_caller]
    pub fn write_blocking_quiet<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Db) -> T + Send + 'static,
    ) -> Result<T, Write> {
        let loc = std::panic::Location::caller();
        let handle = self.write_handle()?;
        let began = clock::begin();
        let result = handle.write_blocking(job);
        Slow::note(
            &format!("DB job at {}:{}", loc.file(), loc.line()),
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
            let _ = sender.try_send(());
        }
    }

    pub fn request_quit(self: &Arc<Self>) {
        self.leave(Leave::Quit);
    }

    fn leave(self: &Arc<Self>, leave: Leave) {
        let sender = self
            .quit_window
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
            .cloned();
        if let Some(sender) = sender {
            let _ = sender.try_send(leave);
        } else {
            let rt = Arc::clone(self);
            let reason = match leave {
                Leave::Quit => "prw quit / api",
                Leave::Restart => "stuck check",
            };
            self.tokio.spawn(async move {
                rt.shutdown(reason).await;
            });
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
        let Ok(Ok(asks)) = self.write_blocking(|conn| Asks::on(conn).list()) else {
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
                self.write_blocking(move |conn| {
                    Asks::on(conn).finish_no_answer(id).or_log("finish ask");
                })
                .or_log("finish ask");
            }
            Ask::Quit => {
                let at = clock::stamp(clock::now());
                let answer = json!({"ok": true, "draining": self.typer.left() > 0});
                self.write_blocking(move |conn| {
                    Asks::on(conn)
                        .finish_ask(id, true, &answer, &at)
                        .or_log("finish ask");
                })
                .or_log("finish ask");
                self.request_quit();
            }
            Ask::Status => self.answer_button(id, LoopButton::Status),
            Ask::Shutdown => self.answer_button(id, LoopButton::Shutdown),
            Ask::PowerOn => self.answer_button(id, LoopButton::PowerOn),
            Ask::Reopen => self.answer_button(id, LoopButton::Reopen),
            Ask::Run => self.answer_button(id, LoopButton::Run),
        }
    }

    fn answer_button(self: &Arc<Self>, id: i64, button: LoopButton) {
        let Some(flight) = self.inflight.try_enter(&format!("ask {id}")) else {
            return;
        };
        let rt = Arc::clone(self);
        self.spawn_task("ask", async move {
            let mut answer = rt.watcher.act(button).await;
            let read = Arc::clone(&rt);
            if let Ok(Ok(state)) =
                tokio::task::spawn_blocking(move || CardRoutes::state_for(&read)).await
            {
                answer["status"] = state;
            }
            let ok = answer["ok"] == true;
            let at = clock::stamp(clock::now());
            rt.write(move |conn| {
                Asks::on(conn)
                    .finish_ask(id, ok, &answer, &at)
                    .or_log("finish ask");
            })
            .await
            .or_log("finish ask");
            drop(flight);
        });
    }

    fn spawn_task(&self, name: &'static str, task: impl Future<Output = ()> + Send + 'static) {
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
        self.cancel.cancel();
        self.watch_wake.notify_one();
        let tasks = self
            .tasks
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        if let Some(mut tasks) = tasks {
            tasks.stop(STOP).await;
        }
        let running = tokio::task::block_in_place(|| self.jobs.left_after(STOP));
        if running > 0 {
            log::action(&format!(
                "app: {running} PR job(s) still ran at the stop: the next start reads them again"
            ));
        }
        let left = self.typer.left();
        if left > 0 {
            log::action(&format!("app: stops once {left} chat message(s) are typed"));
        }
        if !tokio::task::block_in_place(|| self.typer.finish(TYPED)) {
            let left = self.typer.left();
            log::action(&format!("app: {left} chat message(s) were not typed"));
        }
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

#[cfg(test)]
#[path = "tests/runtime.rs"]
pub(crate) mod tests;
