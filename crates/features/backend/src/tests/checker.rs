#[cfg(feature = "plus")]
use std::path::PathBuf;
use std::sync::Arc;
#[cfg(feature = "plus")]
use std::sync::Mutex;

use prw_core::cli::provider::MockProvider;
#[cfg(feature = "plus")]
use prw_pr::picture::{Picture, Thread};
#[cfg(feature = "plus")]
use prw_sessions::learned::{LearnedRules, RUN_NOTE};
#[cfg(feature = "plus")]
use prw_store::keep::Keep;
#[cfg(feature = "plus")]
use prw_store::store;
#[cfg(feature = "plus")]
use prw_types::statedir::StateDir;
#[cfg(feature = "plus")]
use prw_types::CommitSha;

use super::Checker;

#[cfg(feature = "plus")]
struct CheckerSandbox {
    path: PathBuf,
    state_dir: StateDir,
    conn: store::Db,
}

#[cfg(feature = "plus")]
impl CheckerSandbox {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("prw-checker-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        let state_dir = StateDir::new(&path);
        let conn = store::open(&state_dir.db()).unwrap();
        Self {
            path,
            state_dir,
            conn,
        }
    }
}

#[cfg(feature = "plus")]
impl Drop for CheckerSandbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

#[cfg(feature = "plus")]
fn picture(key: &str, thread_id: &str, body: &str) -> Picture {
    let head: CommitSha = "0123456789abcdef0123456789abcdef01234567".parse().unwrap();
    Picture {
        key: key.into(),
        mine: true,
        merged: true,
        head: Some(head),
        resolved_threads: vec![Thread {
            id: thread_id.into(),
            by: "alice".into(),
            path: "src/lib.rs".into(),
            body: body.into(),
            author_association: "MEMBER".into(),
            bot: false,
            ..Thread::default()
        }],
        ..Picture::default()
    }
}

#[cfg(feature = "plus")]
#[test]
fn leases_per_repo_and_runs_same_repo_prs_sequentially() {
    let sb = CheckerSandbox::new("seq");
    let pics = vec![
        picture("api#2", "t2", "Always close DB rows"),
        picture("api#1", "t1", "Always validate inputs"),
        picture("web#1", "t3", "Escape user strings"),
    ];

    assert!(Keep::on(&sb.conn)
        .note_lease(RUN_NOTE, "web", 1_700_000_000, 300)
        .unwrap());
    let leased = Checker::lease_learned_batches(&sb.conn, &pics, 1_700_000_010);
    let leased_prs: Vec<String> = leased.iter().map(|b| b.pr.to_string()).collect();
    assert_eq!(leased_prs, ["api#1", "api#2"]);

    let prompts: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let captured = Arc::clone(&prompts);
    let mut provider = MockProvider::new();
    provider.expect_turn().times(2).returning(move |turn| {
        captured.lock().unwrap().push(turn.prompt.to_string());
        if turn.prompt.contains("Always validate inputs") {
            Ok(r#"{"ops":[{"op":"add","text":"Validate inputs early"}]}"#.into())
        } else {
            Ok(r#"{"ops":[{"op":"add","text":"Close DB rows on exit"}]}"#.into())
        }
    });

    Checker::run_learned_batches_on(&sb.state_dir, &sb.conn, &provider, &leased, 1_700_000_020);

    let seen = prompts.lock().unwrap();
    assert_eq!(seen.len(), 2);
    assert!(!seen[0].contains("Validate inputs early"));
    assert!(seen[1].contains("[r1] Validate inputs early"));

    assert!(Keep::on(&sb.conn)
        .note_get(RUN_NOTE, "api")
        .unwrap()
        .is_none());
    assert!(Keep::on(&sb.conn)
        .note_get(RUN_NOTE, "web")
        .unwrap()
        .is_some());
    assert_eq!(LearnedRules::read(&sb.conn, "api").unwrap().len(), 2);
}

#[test]
fn base_skips_plus_loops() {
    use prw_core::cli::provider::Provider;
    use prw_core::git::Git;
    use prw_core::githost::GitHost;
    use prw_core::notifier::{MockNotifier, Notifier};
    use prw_core::programs::{MockPrograms, Programs};
    use prw_core::releasefeed::ReleaseFeed;
    use prw_core::sessions::{MockSessions, Sessions};
    use prw_core::ticketboard::{MockTicketBoard, TicketBoard};
    use prw_store::check::Place;
    use prw_types::clocks::{Clock, Sleeping};

    use crate::parts::BackendParts;

    struct DummyClock;

    impl Clock for DummyClock {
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

    struct DummyParts {
        sessions: MockSessions,
        programs: MockPrograms,
        claude: MockProvider,
        notifier: MockNotifier,
        board: MockTicketBoard,
    }

    impl BackendParts for DummyParts {
        fn git(&self) -> Option<&dyn Git> {
            None
        }
        fn git_or(&self) -> Result<&dyn Git, &str> {
            Err("none")
        }
        fn host(&self) -> Option<&dyn GitHost> {
            None
        }
        fn host_or(&self) -> Result<&dyn GitHost, &str> {
            Err("none")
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
            Arc::new(DummyClock)
        }
        fn watcher_notifier(&self) -> Arc<dyn Notifier> {
            Arc::new(MockNotifier::new())
        }
        fn watcher_host(&self) -> Option<Arc<dyn GitHost>> {
            None
        }
    }

    let parts: Arc<dyn BackendParts> = Arc::new(DummyParts {
        sessions: MockSessions::new(),
        programs: MockPrograms::new(),
        claude: MockProvider::new(),
        notifier: MockNotifier::new(),
        board: MockTicketBoard::new(),
    });
    let registry = Checker::full_registry(&parts);
    if cfg!(feature = "plus") {
        assert_eq!(registry.steps(Place::Push).count(), 1);
        assert_eq!(registry.steps(Place::Rebase).count(), 1);
        assert_eq!(registry.steps(Place::Fix).count(), 1);
        assert_eq!(registry.steps(Place::Merge).count(), 1);
        assert_eq!(registry.steps(Place::Before).count(), 1);
        assert_eq!(registry.steps(Place::Reviews).count(), 1);
        assert_eq!(registry.steps(Place::After).count(), 7);
    } else {
        assert_eq!(registry.steps(Place::Read).count(), 0);
        assert_eq!(registry.steps(Place::Base).count(), 0);
        assert_eq!(registry.steps(Place::Before).count(), 0);
        assert_eq!(registry.steps(Place::Push).count(), 0);
        assert_eq!(registry.steps(Place::Rebase).count(), 0);
        assert_eq!(registry.steps(Place::Fix).count(), 0);
        assert_eq!(registry.steps(Place::Merge).count(), 0);
        assert_eq!(registry.steps(Place::Reviews).count(), 1);
        assert_eq!(registry.steps(Place::After).count(), 4);
    }
}
