use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::Duration;

use prw_core::cli::provider::{MockProvider, Provider};
use prw_core::git::{Git, MockGit};
use prw_core::githost::GitHost;
use prw_core::log::{self, Logs};
use prw_core::notifier::{MockNotifier, Notifier};
use prw_core::programs::{MockPrograms, Programs};
use prw_core::releasefeed::ReleaseFeed;
use prw_core::sessions::{MockSessions, Sessions};
use prw_core::ticketboard::{MockTicketBoard, TicketBoard};
use prw_store::applock::AppLock;
use prw_store::asks::{Ask, AskRow};
use prw_types::clocks::{Clock, Sleeping};
use prw_types::statedir::StateDir;
use serde_json::json;
use tokio_util::sync::CancellationToken;

use super::AppRuntime;
use crate::parts::BackendParts;
use crate::sessions::SessionRoutes;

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

struct TestParts {
    git: MockGit,
    sessions: MockSessions,
    programs: MockPrograms,
    claude: MockProvider,
    notifier: MockNotifier,
    board: MockTicketBoard,
    reads: Arc<AtomicUsize>,
}

impl TestParts {
    fn new() -> Self {
        let mut sessions = MockSessions::new();
        sessions.expect_list().returning(Vec::new);
        let mut board = MockTicketBoard::new();
        board.expect_site().returning(String::new);
        board.expect_signed_in().returning(|| false);
        Self {
            git: MockGit::new(),
            sessions,
            programs: MockPrograms::new(),
            claude: MockProvider::new(),
            notifier: MockNotifier::new(),
            board,
            reads: Arc::new(AtomicUsize::new(0)),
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
        Err("no host")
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

    fn notifier(&self) -> &dyn Notifier {
        &self.notifier
    }

    fn board(&self) -> &dyn TicketBoard {
        &self.board
    }

    fn watcher_clock(&self) -> Arc<dyn Clock> {
        Arc::new(TestClock)
    }

    fn watcher_notifier(&self) -> Arc<dyn Notifier> {
        Arc::new(MockNotifier::new())
    }

    fn watcher_host(&self) -> Option<Arc<dyn GitHost>> {
        None
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn finish_ask_failure_logs_and_quits() {
    let dir = std::env::temp_dir().join(format!("prw-runtime-ask-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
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
}

struct Idle {
    runtime: Arc<AppRuntime>,
    reads: Arc<AtomicUsize>,
    stop: CancellationToken,
    dir: std::path::PathBuf,
}

impl Idle {
    async fn start(name: &str) -> Idle {
        let dir = std::env::temp_dir().join(format!("prw-runtime-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let state_dir = StateDir::new(&dir);
        fs::write(state_dir.config(), "{}").unwrap();
        Logs::new(&state_dir).init();
        let lock = AppLock::acquire(&state_dir, false).unwrap().unwrap();
        let parts = Arc::new(TestParts::new());
        let reads = Arc::clone(&parts.reads);
        let runtime = AppRuntime::start(state_dir, parts, lock, None, None)
            .await
            .unwrap();
        let idle = Idle {
            runtime,
            reads,
            stop: CancellationToken::new(),
            dir,
        };
        idle.settle().await;
        idle
    }

    async fn settle(&self) {
        let mut last = usize::MAX;
        let mut still = 0;
        while still < 16 {
            tokio::time::sleep(Duration::from_millis(250)).await;
            still = if last == self.reads() { still + 1 } else { 0 };
            last = self.reads();
        }
    }

    fn reads(&self) -> usize {
        self.reads.load(Ordering::SeqCst)
    }

    async fn end(self) {
        self.stop.cancel();
        self.runtime.shutdown("test").await;
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn session_ticks_that_change_nothing_read_no_slices() {
    let idle = Idle::start("tick-idle").await;
    let before = idle.reads();
    assert!(before >= 1, "the first read comes at the start");

    let ticks = tokio::spawn(SessionRoutes::tick_every(
        Arc::clone(&idle.runtime),
        idle.stop.clone(),
        Duration::from_millis(40),
    ));
    tokio::time::sleep(Duration::from_millis(1500)).await;
    idle.stop.cancel();
    ticks.await.unwrap();
    idle.settle().await;

    assert_eq!(idle.reads(), before);
    idle.end().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_quiet_write_that_changes_a_row_is_read_once() {
    let idle = Idle::start("quiet-write").await;
    idle.runtime.drawn();
    idle.settle().await;
    let before = idle.reads();

    idle.runtime.drawn();
    idle.runtime
        .write_quiet(|db| {
            db.write(|tx| {
                tx.exec(
                    "INSERT OR REPLACE INTO memory (key, value, at) VALUES ('other', 'x', 1)",
                    [],
                )
            })
        })
        .await
        .unwrap()
        .unwrap();
    idle.settle().await;

    assert_eq!(idle.reads(), before + 1);
    idle.end().await;
}
