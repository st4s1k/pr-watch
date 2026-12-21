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

use crate::instructroutes::InstructRoutes;
use crate::parts::BackendParts;
use crate::reports::Reports;
use crate::runtime::AppRuntime;
use prw_types::fresh_dir;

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
    claude: std::sync::Arc<MockProvider>,
    sorting: crate::Sorting,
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
        let claude = std::sync::Arc::new(MockProvider::new());
        Self {
            git: MockGit::new(),
            sessions,
            programs: MockPrograms::new(),
            sorting: crate::Sorting::new(std::sync::Arc::clone(&claude) as _),
            claude,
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
        &*self.claude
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
    let dir = fresh_dir("prw-learned-routes");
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

    let sheet = Reports::activity_typed(&state_dir, &prw_answers::activity::ActivityAsk::default());
    assert_eq!(sheet.kinds.get("learned"), Some(&2));
    assert!(sheet.items[0].repeat);
    assert_eq!(
        sheet.items[0].promote_id.as_deref(),
        Some(rev2.rev_id.as_str())
    );
    assert_eq!(sheet.items[1].rev_id.as_deref(), Some(rev1.rev_id.as_str()));

    let (rt, r1, r2) = (
        Arc::clone(&runtime),
        rev1.rev_id.clone(),
        rev2.rev_id.clone(),
    );
    let (promoted, undone, again) = tokio::task::spawn_blocking(move || {
        let promoted = Reports::learned_promote_typed(&rt, &r2, true);
        let undone = Reports::learned_undo_typed(&rt, &r1);
        let again = Reports::learned_undo_typed(&rt, &r1).unwrap_err();
        (promoted, undone, again)
    })
    .await
    .unwrap();
    assert!(promoted.is_ok(), "{promoted:?}");
    assert!(LearnedRules::all_path(&state_dir).exists());
    assert!(undone.is_ok(), "{undone:?}");
    assert_eq!(again.kind, prw_answers::refusal::RefusalKind::BadInput);

    let (rt2, rt3) = (Arc::clone(&runtime), Arc::clone(&runtime));
    let (edited, removed) = tokio::task::spawn_blocking(move || {
        let edited = InstructRoutes::edit_learned_typed(&rt2, "api", "- Validate all inputs\n")
            .expect("edit learned");
        let removed = InstructRoutes::remove_learned_typed(&rt3, "api").expect("remove learned");
        (edited, removed)
    })
    .await
    .unwrap();
    assert_eq!(edited.instructions.learned[1].scope, "api");
    assert_eq!(edited.instructions.learned[1].count, 1);
    assert!(!removed
        .instructions
        .learned
        .iter()
        .any(|l| l.scope == "api"));
    assert!(!LearnedRules::repo_path(&state_dir, "api").exists());

    runtime.shutdown("test").await;
    let _ = fs::remove_dir_all(&dir);
}
