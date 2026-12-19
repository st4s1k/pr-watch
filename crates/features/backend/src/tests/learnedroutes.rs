use std::collections::HashMap;
use std::fs;
use std::sync::Arc;

use prw_core::cli::provider::{MockProvider, Provider};
use prw_core::git::{Git, MockGit};
use prw_core::githost::GitHost;
use prw_core::notifier::{MockNotifier, Notifier};
use prw_core::programs::{MockPrograms, Programs};
use prw_core::releasefeed::ReleaseFeed;
use prw_core::sessions::{MockSessions, Sessions};
use prw_core::ticketboard::{MockTicketBoard, TicketBoard};
use prw_core::tokens::Tokens;
use prw_sessions::learned::{LearnedOp, LearnedRules};
use prw_store::applock::AppLock;
use prw_store::store;
use prw_types::clocks::{Clock, Sleeping};
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use serde_json::json;

use crate::parts::BackendParts;
use crate::reports::Reports;
use crate::routes::Backend;
use crate::runtime::AppRuntime;

struct FakeClock;

impl Clock for FakeClock {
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
        Box::pin(std::future::ready(()))
    }
}

struct FakeParts {
    git: MockGit,
    sessions: MockSessions,
    programs: MockPrograms,
    claude: MockProvider,
    notifier: MockNotifier,
    board: MockTicketBoard,
}

impl FakeParts {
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

impl BackendParts for FakeParts {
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

    fn tokens(&self) -> &dyn Tokens {
        &crate::parts::NoTokens
    }

    fn watcher_clock(&self) -> Arc<dyn Clock> {
        Arc::new(FakeClock)
    }

    fn watcher_notifier(&self) -> Arc<dyn Notifier> {
        Arc::new(MockNotifier::new())
    }

    fn watcher_host(&self) -> Option<Arc<dyn GitHost>> {
        None
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn learned_undo_promote_and_settings_routes_update_db_and_activity() {
    let dir = std::env::temp_dir().join(format!("prw-learned-routes-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);
    fs::write(
        state_dir.config(),
        json!({"me": "me", "repos": [{"repo": "acme/api", "name": "api"}]}).to_string(),
    )
    .unwrap();
    let conn = store::open(&state_dir.db()).unwrap();
    let rev1 = LearnedRules::apply_ops(
        &conn,
        &state_dir,
        &"api#10".parse::<PrKey>().unwrap(),
        &[LearnedOp::Add {
            text: "Keep SQL queries parameterized".into(),
        }],
        1_700_000_000,
    )
    .unwrap()
    .unwrap();
    let rev2 = LearnedRules::apply_ops(
        &conn,
        &state_dir,
        &"api#11".parse::<PrKey>().unwrap(),
        &[
            LearnedOp::Promote {
                id: "r1".into(),
                text: "Keep SQL queries parameterized".into(),
            },
            LearnedOp::Repeat {
                id: "r1".into(),
                note: "Repeated on api#11".into(),
            },
        ],
        1_700_000_100,
    )
    .unwrap()
    .unwrap();
    drop(conn);

    let lock = AppLock::acquire(&state_dir, false).unwrap().unwrap();
    let parts: Arc<dyn BackendParts> = Arc::new(FakeParts::new());
    let runtime = AppRuntime::start(state_dir.clone(), parts, lock, None, None)
        .await
        .unwrap();

    let (status, sheet) = Reports::activity(&state_dir, &HashMap::new());
    assert_eq!(status, 200);
    let items = sheet["items"].as_array().unwrap();
    assert_eq!(sheet["kinds"]["learned"], 2);
    assert_eq!(items[0]["repeat"], true);
    assert_eq!(items[0]["promote_id"], rev2.rev_id);
    assert_eq!(items[1]["rev_id"], rev1.rev_id);

    let (code, reply) = Backend::post_async(
        &runtime,
        "/api/activity/learned/promote",
        &json!({"rev_id": rev2.rev_id, "accept": true}),
    )
    .await;
    assert_eq!(code, 200, "{reply}");
    assert!(LearnedRules::all_path(&state_dir).exists());

    let (code, _) = Backend::post_async(
        &runtime,
        "/api/activity/learned/undo",
        &json!({"rev_id": rev1.rev_id}),
    )
    .await;
    assert_eq!(code, 200);
    let (code_again, _) = Backend::post_async(
        &runtime,
        "/api/activity/learned/undo",
        &json!({"rev_id": rev1.rev_id}),
    )
    .await;
    assert_eq!(code_again, 400);

    let (code, edited) = Backend::post_async(
        &runtime,
        "/api/tickets/instructions/learned/edit",
        &json!({"scope": "api", "text": "- Validate all inputs\n"}),
    )
    .await;
    assert_eq!(code, 200, "{edited}");
    assert_eq!(edited["learned"][1]["scope"], "api");
    assert_eq!(edited["learned"][1]["count"], 1);

    let (code, removed) = Backend::post_async(
        &runtime,
        "/api/tickets/instructions/learned/remove",
        &json!({"scope": "api"}),
    )
    .await;
    assert_eq!(code, 200, "{removed}");
    assert!(!LearnedRules::repo_path(&state_dir, "api").exists());

    runtime.shutdown("test").await;
    let _ = fs::remove_dir_all(&dir);
}
