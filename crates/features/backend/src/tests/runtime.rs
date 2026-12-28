use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use prw_action::action::Button;
use prw_answers::actions::{Pressed, WaitSet};
use prw_answers::errors::Acknowledge;
use prw_answers::refusal::Refusal;
use prw_core::cli::provider::{MockProvider, Provider};
use prw_core::git::{Git, MockGit};
use prw_core::githost::{GitHost, MockGitHost};
use prw_core::jira::Fail;
use prw_core::log::{self, Logs};
use prw_core::macwait::{Macwait, Wait};
use prw_core::notifier::{MockNotifier, Notifier};
use prw_core::programs::{MockPrograms, Programs};
use prw_core::releasefeed::ReleaseFeed;
use prw_core::session::{ClientError, Kind};
use prw_core::sessions::{MockSessions, Sessions};
use prw_core::spans::Spans;
use prw_core::ticketboard::{MockTicketBoard, TicketBoard};
use prw_core::tokens::Tokens;
use prw_fix::Fixes;
use prw_rebase::Rebases;
use prw_sessions::record::Record;
use prw_sessions::Session;
use prw_store::applock::AppLock;
use prw_store::asks::{Ask, AskRow, Asks};
use prw_store::chat::Chat;
use prw_store::claimed::Claims;
use prw_store::keep::Keep;
use prw_store::store::{Db, Store};
use prw_store::Role;
use prw_types::clock;
use prw_types::clocks::{Clock, Sleeping};
use prw_types::leave::Leave;
use prw_types::statedir::StateDir;
use serde_json::json;
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;

use super::{slow_job_place, AppRuntime};
use crate::action::Buttons;
use crate::error::Write;
use crate::eyes::SEEN_FOR;
use crate::historyroutes::HistoryRoutes;
use crate::keyspress::KeyRoutes;
use crate::lane::LaneJob;
use crate::mergepress::MergePress;
use crate::parts::BackendParts;
use crate::reports::Reports;
use crate::sessions::SessionRoutes;
use crate::tickets::TicketRoutes;
use prw_types::fresh_dir;

pub(crate) trait Jobs {
    fn job<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Db) -> T + Send + 'static,
    ) -> impl std::future::Future<Output = Result<T, Write>> + Send + '_;

    fn job_blocking<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Db) -> T + Send + 'static,
    ) -> Result<T, Write>;

    fn job_blocking_quiet<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Db) -> T + Send + 'static,
    ) -> Result<T, Write>;
}

impl Jobs for AppRuntime {
    fn job<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Db) -> T + Send + 'static,
    ) -> impl std::future::Future<Output = Result<T, Write>> + Send + '_ {
        self.write(LaneJob(job))
    }

    fn job_blocking<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Db) -> T + Send + 'static,
    ) -> Result<T, Write> {
        self.write_blocking(LaneJob(job))
    }

    fn job_blocking_quiet<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Db) -> T + Send + 'static,
    ) -> Result<T, Write> {
        self.write_blocking_quiet(LaneJob(job))
    }
}

struct TestClock;

impl Clock for TestClock {
    fn now(&self) -> i64 {
        0
    }

    fn begin(&self) -> std::time::Instant {
        panic!("not used")
    }

    fn elapsed(&self, _since: std::time::Instant) -> f64 {
        0.0
    }

    fn sleep(&self, _secs: f64) -> Sleeping {
        Box::pin(std::future::ready(()))
    }
}

pub(crate) struct TestParts {
    git: MockGit,
    pub(crate) hosted: Option<MockGitHost>,
    pub(crate) sessions: MockSessions,
    pub(crate) programs: MockPrograms,
    pub(crate) claude: MockProvider,
    pub(crate) sorting: crate::Sorting,
    notifier: MockNotifier,
    pub(crate) board: MockTicketBoard,
    reads: Arc<AtomicUsize>,
    clock: Arc<dyn Clock>,
    in_check: Hook,
    in_job: Hook,
    in_press: Hook,
}

type Hook = Box<dyn Fn() + Send + Sync>;

impl TestParts {
    pub(crate) fn new() -> Self {
        Self::with_signed_in(false)
    }

    pub(crate) fn signed_in() -> Self {
        Self::with_signed_in(true)
    }

    fn checking(in_check: Hook) -> Self {
        let mut parts = Self::new();
        parts.in_check = in_check;
        parts
    }

    fn with_signed_in(signed_in: bool) -> Self {
        let mut sessions = MockSessions::new();
        sessions.expect_list().returning(Vec::new);
        let mut board = MockTicketBoard::new();
        board.expect_site().returning(String::new);
        board.expect_sign_in().returning(move || {
            if signed_in {
                Ok(())
            } else {
                Err(prw_core::ticketboard::signedout::SignedOut::NothingSaved)
            }
        });
        Self {
            git: MockGit::new(),
            hosted: None,
            sessions,
            programs: MockPrograms::new(),
            claude: MockProvider::new(),
            sorting: crate::Sorting::new(std::sync::Arc::new(MockProvider::new())),
            notifier: MockNotifier::new(),
            board,
            reads: Arc::new(AtomicUsize::new(0)),
            clock: Arc::new(TestClock),
            in_check: Box::new(|| {}),
            in_job: Box::new(|| {}),
            in_press: Box::new(|| {}),
        }
    }
}

impl BackendParts for TestParts {
    fn git(&self) -> Option<&dyn Git> {
        None
    }

    fn git_or(&self) -> Result<&dyn Git, &str> {
        Ok(&self.git)
    }

    fn host(&self) -> Option<&dyn GitHost> {
        None
    }

    fn host_or(&self) -> Result<&dyn GitHost, &str> {
        self.hosted
            .as_ref()
            .map(|host| host as &dyn GitHost)
            .ok_or("no host")
    }

    fn feed(&self) -> Option<&dyn ReleaseFeed> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        None
    }

    fn sessions(&self) -> &dyn Sessions {
        &self.sessions
    }

    fn programs(&self) -> &dyn Programs {
        &self.programs
    }

    fn claude(&self) -> &dyn Provider {
        &self.claude
    }
    fn sorting(&self) -> &crate::Sorting {
        &self.sorting
    }

    fn notifier(&self) -> &dyn Notifier {
        &self.notifier
    }

    fn board(&self) -> &dyn TicketBoard {
        &self.board
    }

    fn tokens(&self) -> &dyn Tokens {
        &crate::parts::NoTokens
    }

    fn watcher_clock(&self) -> Arc<dyn Clock> {
        Arc::clone(&self.clock)
    }

    fn watcher_notifier(&self) -> Arc<dyn Notifier> {
        Arc::new(MockNotifier::new())
    }

    fn watcher_host(&self) -> Option<Arc<dyn GitHost>> {
        (self.in_check)();
        None
    }

    fn fixes<'a>(
        &'a self,
        _state_dir: &'a StateDir,
        _jira: Option<&'a dyn TicketBoard>,
    ) -> Result<Fixes<'a>, &'a str> {
        (self.in_job)();
        Err("no fixes here")
    }

    fn rebases<'a>(&'a self, _state_dir: &'a StateDir) -> Result<Rebases<'a>, &'a str> {
        (self.in_press)();
        Err("no rebases here")
    }
}

pub(crate) struct StillClock;

impl Clock for StillClock {
    fn now(&self) -> i64 {
        0
    }

    fn begin(&self) -> std::time::Instant {
        prw_types::clock::begin()
    }

    fn elapsed(&self, _since: std::time::Instant) -> f64 {
        0.0
    }

    fn sleep(&self, _secs: f64) -> Sleeping {
        Box::pin(std::future::pending())
    }
}

struct Checking {
    runtime: Arc<AppRuntime>,
    state_dir: StateDir,
    leave: mpsc::Receiver<Leave>,
}

impl Checking {
    async fn start(name: &str, parts: TestParts) -> Checking {
        let dir = fresh_dir(&format!("prw-runtime-{name}"));
        let state_dir = StateDir::new(&dir);
        fs::write(state_dir.config(), "{}").unwrap();
        Logs::new(&state_dir).init();
        let lock = AppLock::acquire(&state_dir, false).unwrap().unwrap();
        let mut parts = parts;
        parts.clock = Arc::new(StillClock);
        parts
            .board
            .expect_check_login()
            .returning(|| Err(Fail::NoLogin("no login".into())));
        parts
            .board
            .expect_all_statuses()
            .returning(|| Ok(Vec::new()));
        let (asked, leave) = mpsc::sync_channel(1);
        let runtime =
            AppRuntime::start(state_dir.clone(), Arc::new(parts), lock, None, Some(asked))
                .await
                .unwrap();
        Checking {
            runtime,
            state_dir,
            leave,
        }
    }
}

struct DeafCheck {
    entered: mpsc::Receiver<()>,
    let_go: mpsc::SyncSender<()>,
    hook: Hook,
}

impl DeafCheck {
    fn new() -> DeafCheck {
        let (entering, entered) = mpsc::sync_channel(1);
        let (let_go, held) = mpsc::sync_channel(1);
        let held = Mutex::new(held);
        DeafCheck {
            entered,
            let_go,
            hook: Box::new(move || {
                let _ = entering.try_send(());
                let _ = held.lock().unwrap().recv();
            }),
        }
    }
}

async fn heard<T: Send + 'static>(from: mpsc::Receiver<T>) -> T {
    tokio::task::spawn_blocking(move || from.recv_timeout(Duration::from_secs(30)))
        .await
        .unwrap()
        .expect("it never came")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_check_that_does_not_come_back_from_the_stop_keeps_the_lock_and_counts_as_stuck() {
    std::env::set_var("PRW_STOP_TASKS_SECS", "0");
    std::env::set_var("PRW_CHECK_UNWIND_SECS", "0");
    let DeafCheck {
        entered,
        let_go,
        hook,
    } = DeafCheck::new();
    let checking = Checking::start("deaf-check", TestParts::checking(hook)).await;
    heard(entered).await;

    checking.runtime.shutdown("test").await;

    assert!(checking.runtime.watcher.stuck());
    assert!(
        AppLock::is_running(&checking.state_dir).unwrap(),
        "the lock went while the check still runs"
    );
    drop(let_go);
    let _ = fs::remove_dir_all(checking.state_dir.join(""));
}

#[cfg(unix)]
#[allow(clippy::disallowed_methods)]
mod check_in_a_program {
    use prw_core::process;
    use prw_store::prjob::{JobSpawning, PrWork};
    use prw_types::prkey::{PrKey, PrNumber};

    use super::*;

    const CHECK_ENDED: &str = "app: the running check was ended";

    impl Checking {
        fn log(&self) -> String {
            fs::read_to_string(self.state_dir.log(log::ACTIONS)).unwrap()
        }

        fn errors(&self) -> Vec<String> {
            prw_errors::Record::list(&self.runtime.reader().unwrap(), false)
                .unwrap()
                .into_iter()
                .map(|record| record.message)
                .collect()
        }
    }

    fn a_program(secs: &str) -> Result<(), process::Failed> {
        let mut sleep = std::process::Command::new("sleep");
        sleep.arg(secs);
        process::run(sleep, "sleep", Duration::from_secs(60)).map(drop)
    }

    struct CheckInAProgram {
        entered: mpsc::Receiver<()>,
        ended: mpsc::Receiver<Result<(), process::Failed>>,
        hook: Hook,
    }

    impl CheckInAProgram {
        fn new() -> CheckInAProgram {
            let (entering, entered) = mpsc::sync_channel(1);
            let (ending, ended) = mpsc::sync_channel(1);
            CheckInAProgram {
                entered,
                ended,
                hook: Box::new(move || {
                    let _ = entering.try_send(());
                    let _ = ending.try_send(a_program("40"));
                }),
            }
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_stop_ends_the_program_of_the_running_check_and_keeps_no_error() {
        std::env::set_var("PRW_STOP_TASKS_SECS", "0");
        std::env::set_var("PRW_UPDATE_TICK", "off");
        let CheckInAProgram {
            entered,
            ended,
            hook,
        } = CheckInAProgram::new();
        let checking = Checking::start("ends-check", TestParts::checking(hook)).await;
        heard(entered).await;

        let began = clock::begin();
        checking.runtime.shutdown("test").await;
        let took = clock::elapsed(began);

        let check = ended.try_recv();
        assert!(
            matches!(check, Ok(Err(process::Failed::Halted(_)))),
            "the check did not come back before the stop ended: {check:?}"
        );
        assert!(took < 9.0, "the stop took {took} s");
        assert!(!AppLock::is_running(&checking.state_dir).unwrap());
        assert!(!checking.runtime.watcher.stuck());
        assert_eq!(checking.errors(), Vec::<String>::new());
        let log = checking.log();
        assert_eq!(log.matches(CHECK_ENDED).count(), 1, "{log}");
        let _ = fs::remove_dir_all(checking.state_dir.join(""));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_pr_job_goes_on_to_its_end_while_the_stop_ends_the_check() {
        std::env::set_var("PRW_STOP_TASKS_SECS", "0");
        let CheckInAProgram {
            entered,
            ended,
            hook,
        } = CheckInAProgram::new();
        let (starting, started) = mpsc::sync_channel(1);
        let (ending, job_ended) = mpsc::sync_channel(1);
        let mut parts = TestParts::checking(hook);
        parts.in_job = Box::new(move || {
            let _ = starting.send(());
            let _ = ending.send(a_program("1"));
        });
        let checking = Checking::start("job-goes-on", parts).await;
        heard(entered).await;
        checking.runtime.jobs.spawn("acme/orders#1", PrWork::Fix);
        heard(started).await;

        checking.runtime.shutdown("test").await;

        let job = job_ended.try_recv();
        assert!(matches!(job, Ok(Ok(()))), "the job was ended: {job:?}");
        let check = ended.try_recv();
        assert!(matches!(check, Ok(Err(_))), "the check went on: {check:?}");
        let _ = fs::remove_dir_all(checking.state_dir.join(""));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn the_program_of_a_press_goes_on_to_its_end_after_the_stop_ended_the_check() {
        std::env::set_var("PRW_STOP_TASKS_SECS", "0");
        let CheckInAProgram {
            entered,
            ended,
            hook,
        } = CheckInAProgram::new();
        let (starting, started) = mpsc::sync_channel(1);
        let (ending, press_ended) = mpsc::sync_channel(1);
        let mut parts = TestParts::checking(hook);
        parts.in_press = Box::new(move || {
            let _ = starting.send(());
            let _ = ending.send(a_program("1"));
        });
        let checking = Checking::start("press-goes-on", parts).await;
        heard(entered).await;
        let pressing = Arc::clone(&checking.runtime);
        let press = tokio::spawn(async move {
            let button =
                Button::ConflictSolve(PrKey::new("orders".parse().unwrap(), PrNumber::new(1)));
            Buttons::press_button_async(&pressing, button, false).await
        });
        heard(started).await;

        checking.runtime.shutdown("test").await;

        let pressed = heard(press_ended).await;
        assert!(pressed.is_ok(), "the press was ended: {pressed:?}");
        let check = ended.try_recv();
        assert!(matches!(check, Ok(Err(_))), "the check went on: {check:?}");
        let _ = press.await;
        let _ = fs::remove_dir_all(checking.state_dir.join(""));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stopped_check_that_still_runs_asks_the_window_for_a_restart_and_the_stop_keeps_the_lock()
{
    std::env::set_var("PRW_CHECK_LIMIT_SECS", "0");
    std::env::set_var("PRW_CHECK_UNWIND_SECS", "0");
    let DeafCheck { let_go, hook, .. } = DeafCheck::new();
    let Checking {
        runtime,
        state_dir,
        leave,
    } = Checking::start("stuck", TestParts::checking(hook)).await;

    let asked = tokio::task::spawn_blocking(move || leave.recv_timeout(Duration::from_secs(30)))
        .await
        .unwrap();
    runtime.shutdown("test").await;

    assert_eq!(asked, Ok(Leave::Restart));
    assert!(
        AppLock::is_running(&state_dir).unwrap(),
        "the lock went while a part still runs"
    );
    drop(let_go);
    let _ = fs::remove_dir_all(state_dir.join(""));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stop_with_no_stopped_check_frees_the_lock() {
    let dir = fresh_dir("prw-runtime-frees");
    let state_dir = StateDir::new(&dir);
    fs::write(state_dir.config(), "{}").unwrap();
    let lock = AppLock::acquire(&state_dir, false).unwrap().unwrap();
    let parts: Arc<dyn BackendParts> = Arc::new(TestParts::new());
    let runtime = AppRuntime::start(state_dir.clone(), parts, lock, None, None)
        .await
        .unwrap();

    runtime.shutdown("test").await;

    assert!(!AppLock::is_running(&state_dir).unwrap());
    let _ = fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_write_after_the_stop_answers_closed_at_once() {
    let dir = fresh_dir("prw-runtime-closed");
    let state_dir = StateDir::new(&dir);
    fs::write(state_dir.config(), "{}").unwrap();
    let lock = AppLock::acquire(&state_dir, false).unwrap().unwrap();
    let parts: Arc<dyn BackendParts> = Arc::new(TestParts::new());
    let runtime = AppRuntime::start(state_dir, parts, lock, None, None)
        .await
        .unwrap();
    runtime.shutdown("test").await;

    let stopped = Arc::clone(&runtime);
    let answer = tokio::time::timeout(
        Duration::from_secs(5),
        tokio::task::spawn_blocking(move || stopped.job_blocking(|_| 7)),
    )
    .await;

    assert!(
        matches!(answer, Ok(Ok(Err(Write::Closed)))),
        "the write after the stop answered {answer:?}"
    );
    let _ = fs::remove_dir_all(&dir);
}

async fn a_press(runtime: &Arc<AppRuntime>, button: Button<'static>) -> Result<Pressed, Refusal> {
    let pressing = Arc::clone(runtime);
    tokio::time::timeout(
        Duration::from_secs(5),
        tokio::task::spawn_blocking(move || Buttons::press_button(&pressing, button, true)),
    )
    .await
    .unwrap()
    .unwrap()
}

pub(crate) async fn a_started_runtime(name: &str) -> (std::path::PathBuf, Arc<AppRuntime>) {
    let dir = fresh_dir(name);
    let state_dir = StateDir::new(&dir);
    fs::write(state_dir.config(), "{}").unwrap();
    let lock = AppLock::acquire(&state_dir, false).unwrap().unwrap();
    let parts: Arc<dyn BackendParts> = Arc::new(TestParts::new());
    let runtime = AppRuntime::start(state_dir, parts, lock, None, None)
        .await
        .unwrap();
    (dir, runtime)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn got_it_on_the_provider_note_after_the_stop_answers_that_it_failed() {
    let (dir, runtime) = a_started_runtime("prw-runtime-note-closed").await;
    runtime.shutdown("test").await;

    let answer = a_press(&runtime, Button::ProviderNoteSeen).await;

    let refusal = answer.expect_err("a press whose write failed answered OK");
    assert_eq!(refusal.kind.code(), 500, "{refusal:?}");
    assert!(!refusal.words.trim().is_empty(), "{refusal:?}");
    let _ = fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn dismiss_on_the_plus_note_after_the_stop_answers_that_it_failed() {
    let (dir, runtime) = a_started_runtime("prw-runtime-plus-closed").await;
    runtime.shutdown("test").await;

    let answer = a_press(&runtime, Button::MigrationPlusDismiss).await;

    let refusal = answer.expect_err("a press whose write failed answered OK");
    assert_eq!(refusal.kind.code(), 500, "{refusal:?}");
    assert!(!refusal.words.trim().is_empty(), "{refusal:?}");
    let _ = fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn got_it_on_the_provider_note_keeps_the_note_dismissed() {
    let (dir, runtime) = a_started_runtime("prw-runtime-note-kept").await;

    let answer = a_press(&runtime, Button::ProviderNoteSeen).await;

    assert!(answer.is_ok(), "{answer:?}");
    let kept = runtime
        .job(|db| Keep::on(db).serve_get("providers_seen").unwrap())
        .await
        .unwrap()
        .expect("nothing kept under providers_seen");
    let seen: serde_json::Value = serde_json::from_str(&kept).unwrap();
    assert_eq!(seen["dismissed"], json!(true), "{kept}");
    runtime.shutdown("test").await;
    let _ = fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn dismiss_on_the_plus_note_keeps_it_dismissed() {
    let (dir, runtime) = a_started_runtime("prw-runtime-plus-kept").await;

    let answer = a_press(&runtime, Button::MigrationPlusDismiss).await;

    assert!(answer.is_ok(), "{answer:?}");
    let dismissed = runtime
        .job(|db| prw_updates::Migration::is_dismissed(db))
        .await
        .unwrap();
    assert!(dismissed);
    runtime.shutdown("test").await;
    let _ = fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn finish_ask_failure_logs_and_quits() {
    let dir = fresh_dir("prw-runtime-ask");
    let state_dir = StateDir::new(&dir);
    fs::write(state_dir.config(), "{}").unwrap();
    Logs::new(&state_dir).init();

    let lock = AppLock::acquire(&state_dir, false).unwrap().unwrap();
    let (quit_tx, quit_rx) = mpsc::sync_channel(1);
    let parts: Arc<dyn BackendParts> = Arc::new(TestParts::new());
    let runtime = AppRuntime::start(state_dir.clone(), parts, lock, None, Some(quit_tx))
        .await
        .unwrap();
    runtime.shutdown("test").await;

    let rt = Arc::clone(&runtime);
    tokio::task::spawn_blocking(move || {
        let row = AskRow {
            id: 1,
            kind: Ask::Quit,
            body: json!({}),
            at: "2026-12-17T00:00:00Z".into(),
        };
        rt.run_ask(&row);
    })
    .await
    .unwrap();

    assert!(quit_rx.try_recv().is_ok(), "quit must go on");
    let actions = fs::read_to_string(state_dir.log(log::ACTIONS)).unwrap_or_default();
    let _ = fs::remove_dir_all(&dir);
    assert!(actions.contains("save failed (finish ask)"), "{actions}");
    assert!(!actions.contains("app: not started"), "{actions}");
}

struct Opening {
    note_kept: bool,
    away: bool,
}

impl Opening {
    fn kept() -> Opening {
        Opening {
            note_kept: true,
            away: false,
        }
    }

    #[cfg(unix)]
    fn away_without_the_note() -> Opening {
        Opening {
            note_kept: false,
            away: true,
        }
    }
}

async fn a_run_typed_in_a_terminal(state_dir: &StateDir) {
    let state_dir = state_dir.clone();
    tokio::task::spawn_blocking(move || {
        let db = Store::open_cli(&state_dir, Role::TicketWorkflow).unwrap();
        Asks::on(&db)
            .enqueue(Ask::Run, &json!({}), &clock::stamp(clock::now()))
            .unwrap();
    })
    .await
    .unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn listing_an_ask_that_still_waits_leaves_the_page_reader_asleep() {
    let dir = fresh_dir("prw-runtime-ask-asleep");
    let state_dir = StateDir::new(&dir);
    fs::write(state_dir.config(), "{}").unwrap();
    let lock = AppLock::acquire(&state_dir, false).unwrap().unwrap();
    let parts: Arc<dyn BackendParts> = Arc::new(TestParts::new());
    let runtime = AppRuntime::start_idle(state_dir.clone(), parts, lock)
        .await
        .unwrap();
    a_run_typed_in_a_terminal(&state_dir).await;
    let _ = runtime.woken();

    for turn in ["first", "second"] {
        let rt = Arc::clone(&runtime);
        let waiting = tokio::task::spawn_blocking(move || {
            rt.process_asks();
            Asks::on(&rt.reader().unwrap()).list().unwrap().len()
        })
        .await
        .unwrap();
        assert_eq!(waiting, 1, "the ask was answered on the {turn} turn");
        assert!(!runtime.woken(), "the {turn} listing woke the page reader");
    }

    runtime.shutdown("test").await;
    let _ = fs::remove_dir_all(&dir);
}

struct Idle {
    pub(crate) runtime: Arc<AppRuntime>,
    reads: Arc<AtomicUsize>,
    stop: CancellationToken,
    watching: tokio::task::JoinHandle<()>,
    dir: std::path::PathBuf,
}

impl Idle {
    async fn start(name: &str) -> Idle {
        Self::start_with(name, TestParts::new()).await
    }

    async fn start_with(name: &str, parts: TestParts) -> Idle {
        Self::open(name, parts, Opening::kept()).await
    }

    async fn open(name: &str, parts: TestParts, opening: Opening) -> Idle {
        let dir = fresh_dir(&format!("prw-runtime-{name}"));
        let state_dir = StateDir::new(&dir);
        fs::write(state_dir.config(), "{}").unwrap();
        Logs::new(&state_dir).init();
        let lock = AppLock::acquire(&state_dir, false).unwrap().unwrap();
        let parts = Arc::new(parts);
        let reads = Arc::clone(&parts.reads);
        let runtime = AppRuntime::start_idle(state_dir, parts, lock)
            .await
            .unwrap();
        if opening.note_kept {
            Self::with_the_provider_note_kept(&runtime).await;
        }
        if opening.away {
            tokio::time::sleep(SEEN_FOR + Duration::from_secs(1)).await;
        }
        let first = Arc::new(Notify::new());
        let applied = Arc::clone(&first);
        runtime.set_change_hook(Arc::new(move || applied.notify_one()));
        let stop = CancellationToken::new();
        let watch = AppRuntime::dbwatch(
            &runtime,
            Arc::clone(&runtime.on_change),
            Arc::clone(&runtime.watch_wake),
            Arc::new(Notify::new()),
            runtime.eyes.clone(),
        )
        .with_wal_watch(false);
        let watching = tokio::spawn(watch.run(stop.clone()));
        first.notified().await;
        Idle {
            runtime,
            reads,
            stop,
            watching,
            dir,
        }
    }

    async fn with_the_provider_note_kept(runtime: &Arc<AppRuntime>) {
        let rt = Arc::clone(runtime);
        tokio::task::spawn_blocking(move || {
            rt.job_blocking_quiet(|db| {
                Keep::on(db).serve_put("providers_seen", r#"{"seen":[],"dismissed":true}"#)
            })
        })
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    }

    async fn pass(&self, span: Duration) {
        tokio::time::sleep(span).await;
    }

    async fn tick(&self) {
        let rt = Arc::clone(&self.runtime);
        tokio::task::spawn_blocking(move || SessionRoutes::tick_once(&rt))
            .await
            .unwrap();
    }

    async fn write_quiet(&self) {
        let rt = Arc::clone(&self.runtime);
        tokio::task::spawn_blocking(move || {
            rt.job_blocking_quiet(|db| {
                db.write(|tx| {
                    tx.exec(
                        "INSERT OR REPLACE INTO memory (key, value, at) VALUES ('other', 'x', 1)",
                        [],
                    )
                })
            })
        })
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    }

    async fn blocking<T: Send + 'static>(
        &self,
        job: impl FnOnce(&Arc<AppRuntime>) -> T + Send + 'static,
    ) -> T {
        let rt = Arc::clone(&self.runtime);
        tokio::task::spawn_blocking(move || job(&rt)).await.unwrap()
    }

    async fn history(&self) {
        self.blocking(|rt| {
            HistoryRoutes::history_typed(&rt.state_dir, &rt.registry, &*rt.parts, Some(rt), true)
                .unwrap();
        })
        .await;
    }

    fn reads(&self) -> usize {
        self.reads.load(Ordering::SeqCst)
    }

    async fn press(
        &self,
        press: impl FnOnce(&AppRuntime) -> Result<String, Refusal> + Send + 'static,
    ) {
        let rt = Arc::clone(&self.runtime);
        let said = tokio::task::spawn_blocking(move || press(&rt))
            .await
            .unwrap();
        assert!(said.is_ok(), "{:?}", said.err().map(|why| why.words));
    }

    async fn reads_of_one_press(
        name: &str,
        press: impl FnOnce(&AppRuntime) -> Result<String, Refusal> + Send + 'static,
    ) -> usize {
        let idle = Idle::start(name).await;
        idle.runtime.drawn();
        idle.pass(Duration::from_secs(3)).await;
        let before = idle.reads();
        idle.press(press).await;
        idle.pass(Duration::from_secs(3)).await;
        let read = idle.reads() - before;
        idle.end().await;
        read
    }

    pub(crate) async fn end(self) {
        self.stop.cancel();
        self.watching.await.unwrap();
        let rt = Arc::clone(&self.runtime);
        tokio::task::spawn_blocking(move || rt.block_on(rt.shutdown("test")))
            .await
            .unwrap();
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[tokio::test(start_paused = true)]
async fn session_ticks_that_change_nothing_read_no_slices() {
    let idle = Idle::start("tick-idle").await;
    let before = idle.reads();
    assert_eq!(before, 1, "the first read comes at the start");

    idle.runtime.drawn();
    for _ in 0..10 {
        idle.tick().await;
    }
    idle.pass(Duration::from_secs(3)).await;
    assert_eq!(idle.reads(), before, "ticks read while looked at");

    idle.pass(SEEN_FOR).await;
    for _ in 0..10 {
        idle.tick().await;
    }
    idle.pass(Duration::from_secs(31)).await;
    assert_eq!(idle.reads(), before, "ticks read while away");
    idle.end().await;
}

#[tokio::test(start_paused = true)]
async fn a_quiet_write_that_changes_a_row_is_read_once() {
    let idle = Idle::start("quiet-write").await;
    let before = idle.reads();

    idle.runtime.drawn();
    idle.write_quiet().await;
    idle.pass(Duration::from_millis(500)).await;
    assert_eq!(idle.reads(), before + 1);

    idle.pass(Duration::from_secs(31)).await;
    assert_eq!(idle.reads(), before + 1);
    idle.end().await;
}

#[tokio::test(start_paused = true)]
async fn an_ask_that_waits_for_its_answer_is_read_once() {
    let idle = Idle::start("ask-waits").await;
    let before = idle.reads();

    idle.runtime.drawn();
    a_run_typed_in_a_terminal(&StateDir::new(&idle.dir)).await;
    idle.pass(Duration::from_secs(3)).await;

    assert_eq!(idle.reads(), before + 1);
    idle.end().await;
}

#[tokio::test(start_paused = true)]
async fn a_quiet_write_while_the_window_is_away_is_read_after_30_s_once() {
    let idle = Idle::start("quiet-away").await;
    idle.pass(Duration::from_secs(3)).await;
    idle.write_quiet().await;
    idle.pass(Duration::from_secs(29)).await;
    assert_eq!(idle.reads(), 1);
    idle.pass(Duration::from_secs(2)).await;
    assert_eq!(idle.reads(), 2);
    idle.pass(Duration::from_secs(60)).await;
    assert_eq!(idle.reads(), 2);
    idle.end().await;
}

#[tokio::test(start_paused = true)]
async fn acknowledging_every_error_reads_the_page_once() {
    let read = Idle::reads_of_one_press("press-acknowledge", |rt| {
        Reports::acknowledge_typed(rt, &Acknowledge::All).map(|panel| format!("{panel:?}"))
    })
    .await;
    assert_eq!(read, 1);
}

#[tokio::test(start_paused = true)]
async fn keeping_the_keys_reads_the_page_once() {
    let read = Idle::reads_of_one_press("press-keys", |rt| {
        KeyRoutes::keep_typed(rt, &std::collections::BTreeMap::new())
    })
    .await;
    assert_eq!(read, 1);
}

#[tokio::test(start_paused = true)]
async fn a_key_on_two_actions_is_a_bad_input_and_the_keys_kept_before_stay() {
    let idle = Idle::start("press-keys-twice").await;
    let state_dir = StateDir::new(&idle.dir);
    let kept = std::collections::BTreeMap::from([("tab-1".to_string(), "Alt+1".to_string())]);
    let before = kept.clone();
    idle.blocking(move |rt| KeyRoutes::keep_typed(rt, &before).unwrap())
        .await;

    let refused = idle
        .blocking(|rt| {
            let twice = ["check-now", "next-tab"].map(|act| (act.to_string(), "Cmd+K".to_string()));
            KeyRoutes::keep_typed(rt, &std::collections::BTreeMap::from(twice)).unwrap_err()
        })
        .await;

    let rule = "`Cmd+K` is on check-now and next-tab.";
    assert_eq!(refused, Refusal::bad_input(rule.to_string()));
    assert_eq!(KeyRoutes::read_typed(&state_dir).unwrap().keys, kept);
    idle.end().await;
}

#[tokio::test(start_paused = true)]
async fn a_wait_set_through_the_press_lane_reads_the_page_once() {
    let read = Idle::reads_of_one_press("press-wait-set", |rt| {
        let wait = WaitSet {
            pr: "app#7".parse().unwrap(),
            who: "design".into(),
            what: "the new icons".into(),
            link: String::new(),
            story: false,
        };
        MergePress::wait_set_typed(rt, &wait)
    })
    .await;
    assert_eq!(read, 1);
}

#[tokio::test(start_paused = true)]
async fn an_open_history_fold_that_saves_a_link_is_read_once() {
    let idle = Idle::start("history-link").await;
    idle.blocking(|rt| {
        rt.job_blocking_quiet(|db| {
            Keep::on(db).serve_put(
                prw_cards::historyfind::FOUND_KEY,
                &json!({"at": {}, "prs": [{"key": "orders#7", "ticket": ""}]}).to_string(),
            )
        })
        .unwrap()
        .unwrap();
    })
    .await;
    idle.pass(Duration::from_secs(3)).await;
    let before = idle.reads();

    idle.runtime.drawn();
    idle.history().await;
    idle.pass(Duration::from_millis(500)).await;
    assert_eq!(idle.reads(), before + 1);

    idle.pass(Duration::from_secs(31)).await;
    assert_eq!(idle.reads(), before + 1);
    idle.end().await;
}

fn a_board_signed_out() -> TestParts {
    let mut parts = TestParts::new();
    parts
        .board
        .expect_check_login()
        .returning(|| Err(Fail::NoLogin("no login".into())));
    parts
}

#[tokio::test(start_paused = true)]
async fn the_tickets_timer_with_a_young_read_reads_no_page() {
    let idle = Idle::start_with("tickets-timer", a_board_signed_out()).await;
    idle.blocking(|rt| {
        let read = Arc::new(json!({"at": prw_types::clock::stamp(prw_types::clock::now())}));
        rt.job_blocking_quiet(move |db| Claims(db).keep_read(read))
            .unwrap()
            .unwrap();
    })
    .await;
    idle.pass(Duration::from_secs(31)).await;
    let before = idle.reads();

    idle.runtime.drawn();
    idle.blocking(|rt| TicketRoutes::tab_read_typed(rt, false).unwrap())
        .await;
    idle.pass(Duration::from_secs(3)).await;

    assert_eq!(idle.reads(), before);
    idle.end().await;
}

#[tokio::test(start_paused = true)]
async fn the_tickets_refresh_press_reads_the_page_at_once_while_away() {
    let idle = Idle::start_with("tickets-press", a_board_signed_out()).await;
    idle.pass(Duration::from_secs(3)).await;
    let before = idle.reads();

    idle.blocking(|rt| TicketRoutes::tab_read_typed(rt, true).unwrap())
        .await;
    idle.pass(Duration::from_millis(100)).await;

    assert_eq!(idle.reads(), before + 1);
    idle.end().await;
}

#[tokio::test(start_paused = true)]
async fn a_terminal_commands_answer_while_away_is_read_after_30_s_once() {
    let idle = Idle::start("ask-away").await;
    idle.pass(Duration::from_secs(3)).await;

    idle.blocking(|rt| {
        let at = "2026-12-17T00:00:00Z".to_string();
        let asked = at.clone();
        let id = rt
            .job_blocking_quiet(move |db| Asks::on(db).enqueue(Ask::ShowWindow, &json!({}), &asked))
            .unwrap()
            .unwrap();
        rt.run_ask(&AskRow {
            id,
            kind: Ask::ShowWindow,
            body: json!({}),
            at,
        });
    })
    .await;
    idle.pass(Duration::from_secs(29)).await;
    assert_eq!(idle.reads(), 1);
    idle.pass(Duration::from_secs(2)).await;
    assert_eq!(idle.reads(), 2);
    idle.pass(Duration::from_secs(60)).await;
    assert_eq!(idle.reads(), 2);
    idle.end().await;
}

#[tokio::test(start_paused = true)]
async fn a_press_while_away_reads_the_page_at_once() {
    let idle = Idle::start("press-away").await;
    idle.pass(Duration::from_secs(3)).await;
    let before = idle.reads();

    idle.blocking(|rt| {
        rt.job_blocking(|db| {
            db.write(|tx| {
                tx.exec(
                    "INSERT OR REPLACE INTO memory (key, value, at) VALUES ('other', 'x', 1)",
                    [],
                )
            })
        })
        .unwrap()
        .unwrap();
    })
    .await;
    idle.pass(Duration::from_millis(100)).await;

    assert_eq!(idle.reads(), before + 1);
    idle.end().await;
}

#[cfg(unix)]
#[tokio::test(start_paused = true)]
async fn the_page_reads_own_provider_note_wakes_no_second_read() {
    use std::os::unix::fs::PermissionsExt;
    let bin = fresh_dir("prw-runtime-note-bin");
    for (program, body) in [
        ("claude", r#"echo '{"loggedIn": false}'"#),
        ("agy", "echo 'model-a  Model A'"),
    ] {
        let path = bin.join(program);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    std::env::set_var("PATH", &bin);
    std::env::set_var("PRW_PLACES", &bin);
    prw_core::cli::providers::Providers::clear_cache();

    let idle = Idle::open(
        "note-unkept",
        TestParts::new(),
        Opening::away_without_the_note(),
    )
    .await;
    idle.pass(Duration::from_secs(5)).await;
    let reads = idle.reads();
    let kept = idle
        .blocking(|rt| rt.job_blocking_quiet(|db| Keep::on(db).serve_get("providers_seen")))
        .await
        .unwrap()
        .unwrap();
    idle.end().await;
    prw_core::cli::providers::Providers::clear_cache();
    let _ = fs::remove_dir_all(&bin);

    assert!(kept.is_some(), "the page read kept no provider note");
    assert_eq!(reads, 1);
}

#[tokio::test(start_paused = true)]
async fn a_statuses_read_that_writes_nothing_reads_no_page() {
    let idle = Idle::start("moves-read").await;
    idle.pass(Duration::from_secs(3)).await;
    let before = idle.reads();

    idle.runtime.drawn();
    idle.blocking(|rt| TicketRoutes::moves_typed(rt, false).unwrap())
        .await;
    idle.pass(Duration::from_secs(3)).await;

    assert_eq!(idle.reads(), before);
    idle.end().await;
}

#[tokio::test(start_paused = true)]
async fn the_statuses_again_press_reads_the_page_at_once() {
    let idle = Idle::start("moves-press").await;
    idle.pass(Duration::from_secs(3)).await;
    let before = idle.reads();

    idle.blocking(|rt| TicketRoutes::moves_typed(rt, true).unwrap())
        .await;
    idle.pass(Duration::from_millis(100)).await;

    assert_eq!(idle.reads(), before + 1);
    idle.end().await;
}

pub(crate) struct Lean {
    pub(crate) runtime: Arc<AppRuntime>,
    pub(crate) state_dir: StateDir,
    dir: std::path::PathBuf,
}

impl Lean {
    pub(crate) async fn start(name: &str, parts: TestParts) -> Lean {
        let dir = fresh_dir(&format!("prw-runtime-{name}"));
        std::env::set_var("HOME", &dir);
        std::env::set_var("PR_WATCH_DEV_HOME", &dir);
        let state_dir = StateDir::new(&dir);
        fs::write(state_dir.config(), "{}").unwrap();
        Logs::new(&state_dir).init();
        let lock = AppLock::acquire(&state_dir, false).unwrap().unwrap();
        let runtime = AppRuntime::start(state_dir.clone(), Arc::new(parts), lock, None, None)
            .await
            .unwrap();
        Lean {
            runtime,
            state_dir,
            dir,
        }
    }

    async fn keep(&self, state: &str) {
        let record = Record {
            kind: Kind::Review,
            pr: "orders#167".into(),
            host: Some(SESSION.parse().unwrap()),
            state: state.into(),
            began: prw_types::clock::now(),
            since: prw_types::clock::now(),
            ..Record::new(SESSION.parse().unwrap())
        };
        let state = if state == "idle" {
            Session::Idle
        } else {
            Session::Working
        };
        self.runtime
            .job(move |db| {
                Record::claim(db, &record, false)?;
                Record::set_state(db, &record.id, state)
            })
            .await
            .unwrap()
            .unwrap();
    }

    async fn record(&self) -> Record {
        self.runtime
            .job(|db| Record::get(db, &SESSION.parse().unwrap()))
            .await
            .unwrap()
            .unwrap()
            .unwrap()
    }

    pub(crate) async fn end(self) {
        self.runtime.shutdown("test").await;
        let _ = fs::remove_dir_all(&self.dir);
    }
}

const SESSION: &str = "orders-167-review";

pub(crate) struct Gate {
    entered: mpsc::Receiver<()>,
    go: mpsc::SyncSender<()>,
}

impl Gate {
    pub(crate) fn pair() -> (Gate, mpsc::SyncSender<()>, Mutex<mpsc::Receiver<()>>) {
        let (entered_tx, entered) = mpsc::sync_channel(8);
        let (go, go_rx) = mpsc::sync_channel(8);
        (Gate { entered, go }, entered_tx, Mutex::new(go_rx))
    }

    pub(crate) fn wait_inside(&self) {
        self.entered
            .recv_timeout(Duration::from_secs(10))
            .expect("the host was never asked");
    }

    pub(crate) fn let_go(&self) {
        let _ = self.go.send(());
    }
}

fn quiet_docker() -> MockPrograms {
    let mut programs = MockPrograms::new();
    programs
        .expect_docker_prune()
        .returning(|_| Err(prw_core::process::Failed::Said("no docker".into())));
    programs
}

fn asking_host(gone_after: bool) -> (TestParts, Gate) {
    let (gate, entered, go) = Gate::pair();
    let mut parts = TestParts::new();
    parts.sessions = MockSessions::new();
    parts.sessions.expect_list().returning(Vec::new);
    let mut first = true;
    parts.sessions.expect_info().returning(move |_| {
        if std::mem::take(&mut first) {
            let _ = entered.send(());
            let _ = go.lock().unwrap().recv();
        }
        if gone_after {
            Err(ClientError::NotRunning(SESSION.into()))
        } else {
            Ok(json!({"attached": false}))
        }
    });
    parts.sessions.expect_screen().returning(|_| Ok(json!({})));
    parts.programs = quiet_docker();
    (parts, gate)
}

pub(crate) async fn a_second_write_comes_back_at_once(runtime: &Arc<AppRuntime>) -> bool {
    let seven = LaneJob(|_: &mut Db| 7);
    let second = tokio::time::timeout(Duration::from_millis(100), runtime.write(seven)).await;
    matches!(second, Ok(Ok(7)))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_slow_job_names_the_line_that_wrote_it() {
    let lean = Lean::start("slow-name", TestParts::new()).await;
    let job = || LaneJob(|_: &mut Db| std::thread::sleep(Duration::from_millis(1100)));
    lean.runtime.write(job()).await.unwrap();
    lean.runtime.write_quiet(job()).await.unwrap();
    let rt = Arc::clone(&lean.runtime);
    tokio::task::spawn_blocking(move || rt.write_blocking(job()))
        .await
        .unwrap()
        .unwrap();

    let actions = fs::read_to_string(lean.state_dir.log(log::ACTIONS)).unwrap_or_default();
    lean.end().await;
    let named = |place: &str| {
        actions
            .lines()
            .filter(|line| line.contains("slow DB job") && line.contains(place))
            .count()
    };
    assert_eq!(named("src/tests/runtime.rs:"), 3, "{actions}");
    assert_eq!(named("backend/src/runtime.rs:"), 0, "{actions}");
}

#[test]
fn slow_job_place_normalizes_windows_backslashes() {
    assert_eq!(
        slow_job_place(r"crates\features\backend\src\tests\runtime.rs", 399),
        "DB job at crates/features/backend/src/tests/runtime.rs:399"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_session_tick_does_not_hold_the_writer_while_a_host_answers() {
    let (parts, gate) = asking_host(false);
    let lean = Lean::start("tick-barrier", parts).await;
    lean.keep("working").await;

    let rt = Arc::clone(&lean.runtime);
    let tick = tokio::task::spawn_blocking(move || SessionRoutes::tick_once(&rt));
    gate.wait_inside();
    let free = a_second_write_comes_back_at_once(&lean.runtime).await;
    gate.let_go();
    tick.await.unwrap();
    lean.end().await;
    assert!(free, "a write waited behind the tick");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_tick_whose_session_changed_while_it_looked_writes_nothing() {
    let (parts, gate) = asking_host(true);
    let lean = Lean::start("tick-stale", parts).await;
    lean.keep("working").await;

    let rt = Arc::clone(&lean.runtime);
    let tick = tokio::task::spawn_blocking(move || SessionRoutes::tick_once(&rt));
    gate.wait_inside();
    let moved = tokio::time::timeout(
        Duration::from_secs(2),
        lean.runtime
            .job(|db| Record::set_state(db, &SESSION.parse().unwrap(), Session::Idle)),
    )
    .await;
    gate.let_go();
    tick.await.unwrap();
    assert!(moved.is_ok(), "the write waited behind the tick");

    let after = lean.record().await;
    lean.end().await;
    assert_eq!(after.state, "idle");
    assert_eq!(after.ended_why, "");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_tick_ends_a_session_whose_host_is_gone_once() {
    let (parts, gate) = asking_host(true);
    let lean = Lean::start("tick-gone", parts).await;
    lean.keep("working").await;
    lean.runtime
        .job(|db| Record::set_restarted(db, &SESSION.parse().unwrap(), true))
        .await
        .unwrap()
        .unwrap();

    let rt = Arc::clone(&lean.runtime);
    let tick = tokio::task::spawn_blocking(move || {
        SessionRoutes::tick_once(&rt);
        SessionRoutes::tick_once(&rt);
    });
    gate.wait_inside();
    gate.let_go();
    tick.await.unwrap();

    let after = lean.record().await;
    lean.end().await;
    assert_eq!(after.state, "ended");
    assert_eq!(after.ended_why, "its window closed");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_tick_asks_for_a_quiet_page_read_only_while_a_session_waits_for_a_build() {
    let (parts, gate) = asking_host(false);
    let dir = fresh_dir("prw-runtime-tick-news");
    let state_dir = StateDir::new(&dir);
    fs::write(state_dir.config(), "{}").unwrap();
    let lock = AppLock::acquire(&state_dir, false).unwrap().unwrap();
    let runtime = AppRuntime::start_idle(state_dir.clone(), Arc::new(parts), lock)
        .await
        .unwrap();
    gate.let_go();
    let rt = Arc::clone(&runtime);
    let (without, with, woken) = tokio::task::spawn_blocking(move || {
        SessionRoutes::tick_once(&rt);
        let without = rt.has_news();
        let wait = Wait::Build {
            of: None,
            waiter: None,
        };
        let _held = Macwait::new(&state_dir).begin("/work", wait);
        let _ = rt.woken();
        SessionRoutes::tick_once(&rt);
        (without, rt.has_news(), rt.woken())
    })
    .await
    .unwrap();
    runtime.shutdown("test").await;
    let _ = fs::remove_dir_all(&dir);
    assert!(!without, "nobody waits");
    assert!(with, "the minutes on the card stand still");
    assert!(!woken, "a tick is no press");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_tick_writes_one_span_for_each_of_its_steps() {
    let (parts, gate) = asking_host(false);
    let lean = Lean::start("tick-spans", parts).await;
    lean.keep("working").await;
    gate.let_go();

    let rt = Arc::clone(&lean.runtime);
    let state_dir = lean.state_dir.clone();
    let lines = tokio::task::spawn_blocking(move || {
        Spans::caught(&state_dir, || SessionRoutes::tick_once(&rt)).1
    })
    .await
    .unwrap();
    lean.end().await;
    let names: Vec<&str> = lines
        .iter()
        .filter_map(|line| line["span"].as_str())
        .collect();
    for step in ["tick.reap", "tick.look", "tick.acts", "tick.chats"] {
        assert_eq!(
            names.iter().filter(|name| **name == step).count(),
            1,
            "{names:?}"
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ending_a_session_does_not_hold_the_writer_while_its_host_ends() {
    let (gate, entered, go) = Gate::pair();
    let mut parts = TestParts::new();
    parts.sessions = MockSessions::new();
    parts.sessions.expect_list().returning(Vec::new);
    parts.sessions.expect_end().returning(move |_| {
        let _ = entered.send(());
        let _ = go.lock().unwrap().recv();
        Ok(())
    });
    parts
        .sessions
        .expect_info()
        .returning(|_| Err(ClientError::NotRunning(SESSION.into())));
    parts.programs = quiet_docker();
    let lean = Lean::start("end-barrier", parts).await;
    lean.keep("idle").await;

    let rt = Arc::clone(&lean.runtime);
    let ending = tokio::task::spawn_blocking(move || SessionRoutes::end_session(&rt, SESSION));
    gate.wait_inside();
    let free = a_second_write_comes_back_at_once(&lean.runtime).await;
    gate.let_go();
    let (code, _) = ending.await.unwrap();

    let after = lean.record().await;
    lean.end().await;
    assert!(free, "a write waited behind the end");
    assert_eq!(code, 200);
    assert_eq!(after.state, "ended");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ending_a_session_whose_job_state_cannot_be_read_answers_500_and_ends_nothing() {
    let hosts = chat_hosts(Arc::new(|| {}));
    let ended = hosts.ended;
    let mut parts = TestParts::new();
    parts.sessions = hosts.sessions;
    parts.programs = quiet_docker();
    let lean = Lean::start("end-unread", parts).await;
    lean.keep("idle").await;
    let db = lean.state_dir.db();
    prw_store::testhelp::TestDb::rename_table(&db, "states", "states_gone").unwrap();

    let rt = Arc::clone(&lean.runtime);
    let (code, body) =
        tokio::task::spawn_blocking(move || SessionRoutes::end_session(&rt, SESSION))
            .await
            .unwrap();

    prw_store::testhelp::TestDb::rename_table(&db, "states_gone", "states").unwrap();
    let after = lean.record().await;
    lean.end().await;
    assert_eq!(code, 500, "{body}");
    assert!(
        ended.lock().unwrap().is_empty(),
        "{:?}",
        ended.lock().unwrap()
    );
    assert_ne!(after.state, "ended");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ending_a_session_whose_host_went_before_the_write_ends_it_once() {
    let mut parts = TestParts::new();
    parts
        .sessions
        .expect_end()
        .returning(|_| Err(ClientError::NotRunning(SESSION.into())));
    parts
        .sessions
        .expect_info()
        .returning(|_| Err(ClientError::NotRunning(SESSION.into())));
    parts.programs = quiet_docker();
    let lean = Lean::start("end-rerun", parts).await;
    lean.keep("idle").await;

    let rt = Arc::clone(&lean.runtime);
    let (first, second) = tokio::task::spawn_blocking(move || {
        (
            SessionRoutes::end_session(&rt, SESSION),
            SessionRoutes::end_session(&rt, SESSION),
        )
    })
    .await
    .unwrap();

    lean.end().await;
    assert_eq!(first.0, 200);
    assert_eq!(second.0, 404);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn end_it_ends_only_a_running_session_no_record_owns() {
    let ended = Arc::new(Mutex::new(Vec::new()));
    let told = Arc::clone(&ended);
    let mut parts = TestParts::new();
    parts.sessions = MockSessions::new();
    parts
        .sessions
        .expect_list()
        .returning(|| vec![json!({"id": SESSION}), json!({"id": "stray-1"})]);
    parts.sessions.expect_end().returning(move |id| {
        told.lock().unwrap().push(id.to_string());
        Ok(())
    });
    let lean = Lean::start("end-rogue", parts).await;
    lean.keep("working").await;

    let rt = Arc::clone(&lean.runtime);
    let codes = tokio::task::spawn_blocking(move || {
        ["never-ran", SESSION, "stray-1"].map(|id| SessionRoutes::end_rogue(&rt, id).0)
    })
    .await
    .unwrap();

    lean.end().await;
    assert_eq!(codes, [404, 409, 200]);
    assert_eq!(*ended.lock().unwrap(), ["stray-1"]);
}

struct ChatHosts {
    sessions: MockSessions,
    ended: Arc<Mutex<Vec<String>>>,
}

fn chat_hosts(hold: Arc<dyn Fn() + Send + Sync>) -> ChatHosts {
    let ended = Arc::new(Mutex::new(Vec::new()));
    let gone = Arc::new(Mutex::new(Vec::<String>::new()));
    let mut sessions = MockSessions::new();
    sessions.expect_list().returning(Vec::new);
    let seen = Arc::clone(&gone);
    sessions.expect_info().returning(move |id| {
        if seen.lock().unwrap().contains(&id.to_string()) {
            Err(ClientError::NotRunning(id.to_string()))
        } else {
            Ok(json!({"attached": false}))
        }
    });
    let (kept, left) = (Arc::clone(&ended), Arc::clone(&gone));
    sessions.expect_end().returning(move |id| {
        kept.lock().unwrap().push(id.to_string());
        hold();
        left.lock().unwrap().push(id.to_string());
        Ok(())
    });
    ChatHosts { sessions, ended }
}

fn holding_once() -> (Gate, Arc<dyn Fn() + Send + Sync>) {
    let (gate, entered, go) = Gate::pair();
    let first = std::sync::atomic::AtomicBool::new(true);
    let hold = move || {
        if first.swap(false, Ordering::SeqCst) {
            let _ = entered.send(());
            let _ = go.lock().unwrap().recv();
        }
    };
    (gate, Arc::new(hold))
}

async fn idle_chat(lean: &Lean, session: &'static str) -> String {
    lean.runtime
        .job(move |db| {
            let chat = Chat::open_record(db, &json!({"about": session}), 100).unwrap();
            let now = prw_types::clock::now();
            db.write(|tx| {
                tx.exec(
                    "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, folder, began, now)
                     VALUES (?1, 'chat', '', '', 'chat', ?1, '', ?2, 'idle', '', ?2, '')",
                    prw_store::store::params![session, now],
                )
            })
            .unwrap();
            Chat::set(db, &chat.id, Some(session), "started", "").unwrap();
            chat.id
        })
        .await
        .unwrap()
}

async fn chat_state(lean: &Lean, id: &str) -> String {
    let id = id.to_string();
    lean.runtime
        .job(move |db| Chat::get(db, &id).unwrap().state)
        .await
        .unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chat_sweep_skips_chat_held_by_inflight() {
    let hold: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
    let hosts = chat_hosts(hold);
    let mut parts = TestParts::new();
    parts.sessions = hosts.sessions;
    parts.programs = quiet_docker();
    let lean = Lean::start("chat-sweep-held", parts).await;
    let id = idle_chat(&lean, "chat-a").await;

    let flight = lean
        .runtime
        .inflight
        .try_enter(&format!("chat:{id}"))
        .unwrap();
    let rt = Arc::clone(&lean.runtime);
    tokio::task::spawn_blocking(move || SessionRoutes::tick_once(&rt))
        .await
        .unwrap();
    let held = (
        chat_state(&lean, &id).await,
        hosts.ended.lock().unwrap().len(),
    );
    drop(flight);
    let rt = Arc::clone(&lean.runtime);
    tokio::task::spawn_blocking(move || SessionRoutes::tick_once(&rt))
        .await
        .unwrap();
    let freed = (
        chat_state(&lean, &id).await,
        hosts.ended.lock().unwrap().len(),
    );

    lean.end().await;
    assert_eq!(held, ("started".to_string(), 0), "a held chat was swept");
    assert_eq!(
        freed,
        ("stopped".to_string(), 1),
        "a free chat was not swept"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chat_sweep_idle_end_and_restart_do_not_block_writer() {
    let (gate, hold) = holding_once();
    let hosts = chat_hosts(hold);
    let mut parts = TestParts::new();
    parts.sessions = hosts.sessions;
    parts.programs = quiet_docker();
    let lean = Lean::start("chat-sweep-barrier", parts).await;
    let id = idle_chat(&lean, "chat-a").await;

    let rt = Arc::clone(&lean.runtime);
    let tick = tokio::task::spawn_blocking(move || SessionRoutes::tick_once(&rt));
    gate.wait_inside();
    let free = a_second_write_comes_back_at_once(&lean.runtime).await;
    gate.let_go();
    tick.await.unwrap();

    let after = chat_state(&lean, &id).await;
    lean.end().await;
    assert!(free, "a write waited behind the chat sweep");
    assert_eq!(after, "stopped");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chat_sweep_stale_chat_skipped() {
    let (gate, hold) = holding_once();
    let hosts = chat_hosts(hold);
    let mut parts = TestParts::new();
    parts.sessions = hosts.sessions;
    parts.programs = quiet_docker();
    let lean = Lean::start("chat-sweep-stale", parts).await;
    let first = idle_chat(&lean, "chat-a").await;
    let second = idle_chat(&lean, "chat-b").await;

    let rt = Arc::clone(&lean.runtime);
    let tick = tokio::task::spawn_blocking(move || SessionRoutes::tick_once(&rt));
    gate.wait_inside();
    let swept = hosts.ended.lock().unwrap()[0].clone();
    let other = if swept == "chat-a" { second } else { first };
    let closed = other.clone();
    lean.runtime
        .job(move |db| Chat::set(db, &closed, None, "ended", ""))
        .await
        .unwrap()
        .unwrap();
    gate.let_go();
    tick.await.unwrap();

    let after = chat_state(&lean, &other).await;
    let ended = hosts.ended.lock().unwrap().len();
    lean.end().await;
    assert_eq!(after, "ended");
    assert_eq!(ended, 1, "a chat closed meanwhile was swept");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_database_from_a_newer_build_stops_the_start_and_the_actions_log_says_why() {
    let dir = fresh_dir("prw-runtime-newer-db");
    let state_dir = StateDir::new(&dir);
    fs::write(state_dir.config(), "{}").unwrap();
    Logs::new(&state_dir).init();
    drop(Store::open_app(&state_dir).unwrap());
    rusqlite::Connection::open(state_dir.db())
        .unwrap()
        .pragma_update(None, "user_version", 100_000)
        .unwrap();
    let lock = AppLock::acquire(&state_dir, false).unwrap().unwrap();

    let failed = AppRuntime::start_idle(state_dir.clone(), Arc::new(TestParts::new()), lock)
        .await
        .err();

    let actions = fs::read_to_string(state_dir.log(log::ACTIONS)).unwrap_or_default();
    let running = AppLock::is_running(&state_dir).unwrap();
    let _ = fs::remove_dir_all(&dir);
    let why = failed.map(|failure| failure.line).unwrap_or_default();
    assert!(why.contains("is from a newer PR Watch"), "{why}");
    let said: Vec<&str> = actions
        .lines()
        .filter(|line| line.contains("app: not started: "))
        .collect();
    assert_eq!(said.len(), 1, "{actions}");
    assert!(said[0].contains("is from a newer PR Watch"), "{actions}");
    assert!(!running, "a failed start keeps the app's lock");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn uninstall_quit_ask_sends_leave_uninstall_and_plain_quit_sends_leave_quit() {
    let dir = fresh_dir("prw-runtime-uninstall-quit");
    let state_dir = StateDir::new(&dir);
    fs::write(state_dir.config(), "{}").unwrap();
    Logs::new(&state_dir).init();

    let lock = AppLock::acquire(&state_dir, false).unwrap().unwrap();
    let (quit_tx, quit_rx) = mpsc::sync_channel(4);
    let parts: Arc<dyn BackendParts> = Arc::new(TestParts::new());
    let runtime = AppRuntime::start(state_dir.clone(), parts, lock, None, Some(quit_tx))
        .await
        .unwrap();

    let rt = Arc::clone(&runtime);
    tokio::task::spawn_blocking(move || {
        let plain = AskRow {
            id: 1,
            kind: Ask::Quit,
            body: json!({}),
            at: "2026-12-23T00:00:00Z".into(),
        };
        rt.run_ask(&plain);
        let uninstall = AskRow {
            id: 2,
            kind: Ask::Quit,
            body: json!({"uninstall": true}),
            at: "2026-12-23T00:00:01Z".into(),
        };
        rt.run_ask(&uninstall);
    })
    .await
    .unwrap();

    assert_eq!(quit_rx.try_recv(), Ok(Leave::Quit));
    let second = quit_rx.try_recv();
    assert!(
        matches!(second, Ok(Leave::Uninstall(Some(_)))),
        "expected Leave::Uninstall, got {second:?}"
    );
    if let Ok(Leave::Uninstall(Some(reply))) = second {
        reply.send(Some(Ok(())));
    }
    runtime.shutdown("test").await;
    let _ = fs::remove_dir_all(&dir);
}
