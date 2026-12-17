use std::fs;
use std::sync::mpsc;
use std::sync::Arc;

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

use super::AppRuntime;
use crate::parts::BackendParts;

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
        }
    }
}

impl BackendParts for TestParts {
    fn git(&self) -> Option<&dyn Git> {
        Some(&self.git)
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
