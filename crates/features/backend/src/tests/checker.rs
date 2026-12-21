#[cfg(feature = "plus")]
use std::path::PathBuf;
use std::sync::Arc;
#[cfg(feature = "plus")]
use std::sync::Mutex;

use prw_core::cli::provider::MockProvider;
use prw_core::notifier::SilentNotifier;
#[cfg(feature = "plus")]
use prw_core::TurnError;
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
use prw_types::fresh_dir;

#[cfg(feature = "plus")]
struct CheckerSandbox {
    path: PathBuf,
    state_dir: StateDir,
    conn: store::Db,
}

#[cfg(feature = "plus")]
impl CheckerSandbox {
    fn new(name: &str) -> Self {
        let path = fresh_dir(&format!("prw-checker-{name}"));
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
    let mut sb = CheckerSandbox::new("seq");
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

    let (provider, prompts) = scripted_provider(|prompt| {
        if prompt.contains("Always validate inputs") {
            Ok(r#"{"ops":[{"op":"add","text":"Validate inputs early"}]}"#.into())
        } else {
            Ok(r#"{"ops":[{"op":"add","text":"Close DB rows on exit"}]}"#.into())
        }
    });

    Checker::run_learned_batches_on(
        &sb.state_dir,
        &mut sb.conn,
        &provider,
        &SilentNotifier,
        &leased,
        1_700_000_020,
    );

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

struct StubClock(i64);

impl prw_types::clocks::Clock for StubClock {
    fn now(&self) -> i64 {
        self.0
    }
    fn begin(&self) -> std::time::Instant {
        prw_types::clock::begin()
    }
    fn elapsed(&self, _since: std::time::Instant) -> f64 {
        0.0
    }
    fn sleep(&self, _secs: f64) -> prw_types::clocks::Sleeping {
        Box::pin(std::future::ready(()))
    }
}

struct StubParts {
    now: i64,
    sessions: prw_core::sessions::MockSessions,
    programs: prw_core::programs::MockPrograms,
    claude: std::sync::Arc<MockProvider>,
    sorting: crate::Sorting,
    board: prw_core::ticketboard::MockTicketBoard,
    host: Option<prw_core::githost::MockGitHost>,
}

impl StubParts {
    fn empty(now: i64) -> Self {
        let claude = std::sync::Arc::new(MockProvider::new());
        Self {
            now,
            sessions: prw_core::sessions::MockSessions::new(),
            programs: prw_core::programs::MockPrograms::new(),
            sorting: crate::Sorting::new(std::sync::Arc::clone(&claude) as _),
            claude,
            board: prw_core::ticketboard::MockTicketBoard::new(),
            host: None,
        }
    }
}

impl crate::parts::BackendParts for StubParts {
    fn git(&self) -> Option<&dyn prw_core::git::Git> {
        None
    }
    fn git_or(&self) -> Result<&dyn prw_core::git::Git, &str> {
        Err("no git")
    }
    fn host(&self) -> Option<&dyn prw_core::githost::GitHost> {
        self.host
            .as_ref()
            .map(|host| host as &dyn prw_core::githost::GitHost)
    }
    fn host_or(&self) -> Result<&dyn prw_core::githost::GitHost, &str> {
        self.host().ok_or("no host")
    }
    fn feed(&self) -> Option<&dyn prw_core::releasefeed::ReleaseFeed> {
        None
    }
    fn sessions(&self) -> &dyn prw_core::sessions::Sessions {
        &self.sessions
    }
    fn programs(&self) -> &dyn prw_core::programs::Programs {
        &self.programs
    }
    fn claude(&self) -> &dyn prw_core::cli::provider::Provider {
        &*self.claude
    }
    fn sorting(&self) -> &crate::Sorting {
        &self.sorting
    }
    fn notifier(&self) -> &dyn prw_core::notifier::Notifier {
        &SilentNotifier
    }
    fn board(&self) -> &dyn prw_core::ticketboard::TicketBoard {
        &self.board
    }
    fn tokens(&self) -> &dyn prw_core::tokens::Tokens {
        &crate::parts::NoTokens
    }
    fn watcher_clock(&self) -> Arc<dyn prw_types::clocks::Clock> {
        Arc::new(StubClock(self.now))
    }
    fn watcher_notifier(&self) -> Arc<dyn prw_core::notifier::Notifier> {
        Arc::new(SilentNotifier)
    }
    fn watcher_host(&self) -> Option<Arc<dyn prw_core::githost::GitHost>> {
        None
    }
}

#[test]
fn base_skips_plus_loops() {
    use prw_store::check::Place;

    let parts: Arc<dyn crate::parts::BackendParts> = Arc::new(StubParts::empty(0));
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

#[cfg(feature = "plus")]
#[test]
fn check_overlaps_github_and_jira_applies_after_act_and_keeps_cards_identical() {
    use std::sync::{Condvar, Mutex};
    use std::time::Duration;

    use prw_core::cli::provider::Provider;
    use prw_core::git::Git;
    use prw_core::githost::remotepr::RemotePr;
    use prw_core::githost::{GitHost, Keyed, MockGitHost, PrBatch, RepoDocument};
    use prw_core::jira::ticket::{Person, Ticket, TicketList};
    use prw_core::jira::Fail;
    use prw_core::notifier::{MockNotifier, Notifier};
    use prw_core::programs::{MockPrograms, Programs};
    use prw_core::releasefeed::ReleaseFeed;
    use prw_core::sessions::{MockSessions, Sessions};
    use prw_core::ticketboard::{MockTicketBoard, TicketBoard};
    use prw_core::tokens::Tokens;
    use prw_core::HostError;
    use prw_pr::check::{Check, Progress};
    use prw_types::clocks::{Clock, Sleeping};
    use prw_types::PrNumber;
    use serde_json::json;

    use crate::parts::BackendParts;

    struct DummyClock;
    impl Clock for DummyClock {
        fn now(&self) -> i64 {
            1_800_000_000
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

    struct TestParts {
        host: MockGitHost,
        sessions: MockSessions,
        programs: MockPrograms,
        claude: std::sync::Arc<MockProvider>,
        sorting: crate::Sorting,
        notifier: MockNotifier,
        board: MockTicketBoard,
    }

    impl BackendParts for TestParts {
        fn git(&self) -> Option<&dyn Git> {
            None
        }
        fn git_or(&self) -> Result<&dyn Git, &str> {
            Err("none")
        }
        fn host(&self) -> Option<&dyn GitHost> {
            Some(&self.host)
        }
        fn host_or(&self) -> Result<&dyn GitHost, &str> {
            Ok(&self.host)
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
            Arc::new(DummyClock)
        }
        fn watcher_notifier(&self) -> Arc<dyn Notifier> {
            Arc::new(MockNotifier::new())
        }
        fn watcher_host(&self) -> Option<Arc<dyn GitHost>> {
            None
        }
    }

    impl TestParts {
        fn of(host: MockGitHost, board: MockTicketBoard) -> Arc<dyn BackendParts> {
            let claude = Arc::new(MockProvider::new());
            Arc::new(TestParts {
                host,
                sessions: base_sessions(),
                programs: base_programs(),
                sorting: crate::Sorting::new(Arc::clone(&claude) as _),
                claude,
                notifier: MockNotifier::new(),
                board,
            })
        }
    }

    fn base_sessions() -> MockSessions {
        let mut sessions = MockSessions::new();
        sessions.expect_list().returning(Vec::new);
        sessions
    }

    fn base_programs() -> MockPrograms {
        MockPrograms::new()
    }

    fn batch_pr7() -> PrBatch {
        let mut node = testkit::Whole::pr();
        node["number"] = json!(7);
        PrBatch {
            main: "main".into(),
            main_sha: Some("aaaa111122223333444455556666777788889999".parse().unwrap()),
            prs: vec![Keyed {
                key: PrNumber::new(7),
                result: Ok(Some(RemotePr::read(&node).unwrap())),
            }],
        }
    }

    fn doc_with_pr7() -> RepoDocument {
        RepoDocument {
            open: vec![PrNumber::new(7)],
            batch: PrBatch {
                main: "main".into(),
                main_sha: Some("aaaa111122223333444455556666777788889999".parse().unwrap()),
                prs: Vec::new(),
            },
            branches: vec!["feat/PRJ-1".into()],
            ..Default::default()
        }
    }

    fn host_pr7() -> MockGitHost {
        let mut host = MockGitHost::new();
        host.expect_my_teams().returning(|_| Ok(Vec::new()));
        host.expect_repo_document()
            .returning(|_, _, _, _| Ok(doc_with_pr7()));
        host.expect_prs().returning(|_, _, _| Ok(batch_pr7()));
        host.expect_check_runs().returning(|_, _| Ok(Vec::new()));
        host.expect_branches().returning(|_, _| Ok(Vec::new()));
        host
    }

    let sb = CheckerSandbox::new("overlap");
    std::fs::write(
        sb.state_dir.config(),
        json!({"repos": [{"repo": "acme/orders", "name": "orders", "me": "me"}]}).to_string(),
    )
    .unwrap();
    let sync = Arc::new((Mutex::new((false, false)), Condvar::new()));
    let sync_gh = Arc::clone(&sync);
    let sync_jira = Arc::clone(&sync);

    let mut host = MockGitHost::new();
    host.expect_my_teams().returning(|_| Ok(Vec::new()));
    host.expect_repo_document().returning(move |_, _, _, _| {
        let (lock, cv) = &*sync_gh;
        let mut state = lock.lock().unwrap();
        state.0 = true;
        cv.notify_all();
        let res = cv.wait_timeout_while(state, Duration::from_secs(5), |s| !s.1);
        assert!(
            !res.unwrap().1.timed_out(),
            "Jira fetch did not start beside GitHub"
        );
        Ok(doc_with_pr7())
    });
    host.expect_prs().returning(|_, _, _| Ok(batch_pr7()));
    host.expect_check_runs().returning(|_, _| Ok(Vec::new()));
    host.expect_branches().returning(|_, _| Ok(Vec::new()));

    let mut board = MockTicketBoard::new();
    board.expect_signed_in().returning(|| false);
    board.expect_check_login().returning(|| Ok(()));
    board
        .expect_site()
        .return_const("https://j.test".to_string());
    board.expect_all_statuses().returning(|| Ok(Vec::new()));
    board.expect_subtasks_of().returning(|_| Ok(Vec::new()));
    board
        .expect_descriptions()
        .returning(|_| Ok(std::collections::HashMap::new()));
    board.expect_me().times(1).returning(|| {
        Ok(Person {
            account_id: "me".parse().ok(),
            display_name: "Me".into(),
            ..Person::default()
        })
    });
    board.expect_my_tickets().returning(move |_| {
        let (lock, cv) = &*sync_jira;
        let mut state = lock.lock().unwrap();
        state.1 = true;
        cv.notify_all();
        let _ = cv.wait_timeout_while(state, Duration::from_secs(5), |s| !s.0);
        Ok(TicketList {
            tickets: vec![Ticket::stub("PRJ-1".parse().unwrap())],
            has_sprints: false,
        })
    });

    let parts = TestParts::of(host, board);
    let checker = Checker::new(sb.state_dir.clone(), Checker::full_registry(&parts), parts);
    let mut events = Vec::new();
    let mut jira_before_act = false;
    let report = checker
        .check(&mut |p| match p {
            Progress::JiraStarted => events.push("jira_started"),
            Progress::Read { .. } => events.push("read"),
            Progress::Cards { .. } => {
                events.push("cards");
                let conn = store::Store::open_read(&sb.state_dir.db()).unwrap();
                if prw_tickets::Check::read_kept(&conn)
                    .tickets
                    .get("at")
                    .is_some()
                {
                    jira_before_act = true;
                }
            }
            Progress::Act { .. } => {
                events.push("act");
                let conn = store::Store::open_read(&sb.state_dir.db()).unwrap();
                if prw_tickets::Check::read_kept(&conn)
                    .tickets
                    .get("at")
                    .is_some()
                {
                    jira_before_act = true;
                }
            }
        })
        .expect("check");
    assert!(!jira_before_act, "Jira data was applied before Act");
    assert_eq!(events, ["jira_started", "read", "cards", "act"]);
    assert!(report.failed.is_empty(), "{:?}", report.failed);
    assert_eq!(report.jira.state, "done");
    assert_eq!(report.found.len(), 1);
    assert_eq!(report.found[0].key, "orders#7");
    assert!(prw_tickets::Check::read_kept(&sb.conn)
        .tickets
        .get("at")
        .is_some());

    let sb_nologin = CheckerSandbox::new("nologin");
    std::fs::write(
        sb_nologin.state_dir.config(),
        json!({"repos": [{"repo": "acme/orders", "name": "orders", "me": "me"}]}).to_string(),
    )
    .unwrap();
    let h_nologin = host_pr7();
    let mut b_nologin = MockTicketBoard::new();
    b_nologin.expect_signed_in().returning(|| false);
    b_nologin
        .expect_site()
        .return_const("https://j.test".to_string());
    b_nologin
        .expect_check_login()
        .returning(|| Err(Fail::NoLogin("missing".into())));
    b_nologin.expect_my_tickets().times(0);
    let parts_nl = TestParts::of(h_nologin, b_nologin);
    let checker_nl = Checker::new(
        sb_nologin.state_dir.clone(),
        Checker::full_registry(&parts_nl),
        parts_nl,
    );
    let mut saw_jira_started = false;
    let r_nl = checker_nl
        .check(&mut |p| {
            if matches!(p, Progress::JiraStarted) {
                saw_jira_started = true;
            }
        })
        .unwrap();
    assert!(!saw_jira_started);
    assert_eq!(
        r_nl.jira.summary,
        "no Jira login: paste a token in Settings › Jira"
    );

    let sb_jfail = CheckerSandbox::new("jfail");
    std::fs::write(
        sb_jfail.state_dir.config(),
        json!({"repos": [{"repo": "acme/orders", "name": "orders", "me": "me"}]}).to_string(),
    )
    .unwrap();
    let h_jfail = host_pr7();
    let mut b_jfail = MockTicketBoard::new();
    b_jfail.expect_signed_in().returning(|| false);
    b_jfail
        .expect_site()
        .return_const("https://j.test".to_string());
    b_jfail.expect_check_login().returning(|| Ok(()));
    b_jfail.expect_all_statuses().returning(|| Ok(Vec::new()));
    b_jfail.expect_me().returning(|| {
        Err(Fail::Failed {
            status: None,
            line: "HTTP 500".into(),
        })
    });
    let parts_jf = TestParts::of(h_jfail, b_jfail);
    let checker_jf = Checker::new(
        sb_jfail.state_dir.clone(),
        Checker::full_registry(&parts_jf),
        parts_jf,
    );
    let r_jf = checker_jf.check(&mut |_| {}).unwrap();
    assert_eq!(r_jf.jira.state, "failed");
    assert_eq!(r_jf.found.len(), 1);
    assert_eq!(r_jf.found[0].key, "orders#7");

    let sb_gfail = CheckerSandbox::new("gfail");
    std::fs::write(
        sb_gfail.state_dir.config(),
        json!({"repos": [{"repo": "acme/orders", "name": "orders", "me": "me"}]}).to_string(),
    )
    .unwrap();
    let jira_joined = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let jira_joined_set = Arc::clone(&jira_joined);
    let mut h_gfail = MockGitHost::new();
    h_gfail.expect_my_teams().returning(|_| Ok(Vec::new()));
    h_gfail
        .expect_repo_document()
        .returning(|_, _, _, _| Err(HostError::Said("boom".into())));
    h_gfail.expect_check_runs().returning(|_, _| Ok(Vec::new()));
    h_gfail.expect_branches().returning(|_, _| Ok(Vec::new()));
    let mut b_gfail = MockTicketBoard::new();
    b_gfail.expect_signed_in().returning(|| false);
    b_gfail.expect_check_login().returning(|| Ok(()));
    b_gfail
        .expect_site()
        .return_const("https://j.test".to_string());
    b_gfail.expect_all_statuses().returning(|| Ok(Vec::new()));
    b_gfail.expect_me().returning(|| {
        Ok(Person {
            account_id: "me".parse().ok(),
            display_name: "Me".into(),
            ..Person::default()
        })
    });
    b_gfail.expect_my_tickets().returning(move |_| {
        std::thread::sleep(Duration::from_millis(30));
        jira_joined_set.store(true, std::sync::atomic::Ordering::SeqCst);
        Ok(TicketList {
            tickets: Vec::new(),
            has_sprints: false,
        })
    });
    let parts_gf = TestParts::of(h_gfail, b_gfail);
    let checker_gf = Checker::new(
        sb_gfail.state_dir.clone(),
        Checker::full_registry(&parts_gf),
        parts_gf,
    );
    let r_gf = checker_gf.check(&mut |_| {}).unwrap();
    assert!(jira_joined.load(std::sync::atomic::Ordering::SeqCst));
    assert_eq!(r_gf.failed.len(), 1);
    assert_eq!(r_gf.jira.state, "done");
}

#[cfg(feature = "plus")]
#[test]
fn slow_jira_does_not_block_read_cards_or_act() {
    use std::sync::{Condvar, Mutex};
    use std::time::Duration;

    use prw_core::cli::provider::Provider;
    use prw_core::git::Git;
    use prw_core::githost::remotepr::RemotePr;
    use prw_core::githost::{GitHost, Keyed, MockGitHost, PrBatch, RepoDocument};
    use prw_core::jira::ticket::{Person, Ticket, TicketList};
    use prw_core::notifier::{MockNotifier, Notifier};
    use prw_core::programs::{MockPrograms, Programs};
    use prw_core::releasefeed::ReleaseFeed;
    use prw_core::sessions::{MockSessions, Sessions};
    use prw_core::ticketboard::{MockTicketBoard, TicketBoard};
    use prw_core::tokens::Tokens;
    use prw_pr::check::{Check, Progress};
    use prw_types::clocks::{Clock, Sleeping};
    use prw_types::PrNumber;
    use serde_json::json;

    use crate::parts::BackendParts;

    struct DummyClock;
    impl Clock for DummyClock {
        fn now(&self) -> i64 {
            1_800_000_000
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

    struct TestParts {
        host: MockGitHost,
        sessions: MockSessions,
        programs: MockPrograms,
        claude: std::sync::Arc<MockProvider>,
        sorting: crate::Sorting,
        notifier: MockNotifier,
        board: MockTicketBoard,
    }

    impl BackendParts for TestParts {
        fn git(&self) -> Option<&dyn Git> {
            None
        }
        fn git_or(&self) -> Result<&dyn Git, &str> {
            Err("none")
        }
        fn host(&self) -> Option<&dyn GitHost> {
            Some(&self.host)
        }
        fn host_or(&self) -> Result<&dyn GitHost, &str> {
            Ok(&self.host)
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
            Arc::new(DummyClock)
        }
        fn watcher_notifier(&self) -> Arc<dyn Notifier> {
            Arc::new(MockNotifier::new())
        }
        fn watcher_host(&self) -> Option<Arc<dyn GitHost>> {
            None
        }
    }

    let sb = CheckerSandbox::new("slow-jira");
    std::fs::write(
        sb.state_dir.config(),
        json!({"repos": [{"repo": "acme/orders", "name": "orders", "me": "me"}]}).to_string(),
    )
    .unwrap();

    let mut host = MockGitHost::new();
    host.expect_my_teams().returning(|_| Ok(Vec::new()));
    host.expect_repo_document().returning(|_, _, _, _| {
        Ok(RepoDocument {
            open: vec![PrNumber::new(7)],
            batch: PrBatch {
                main: "main".into(),
                main_sha: Some("aaaa111122223333444455556666777788889999".parse().unwrap()),
                prs: Vec::new(),
            },
            branches: Vec::new(),
            ..Default::default()
        })
    });
    host.expect_prs().returning(|_, _, _| {
        let mut node = testkit::Whole::pr();
        node["number"] = json!(7);
        Ok(PrBatch {
            main: "main".into(),
            main_sha: Some("aaaa111122223333444455556666777788889999".parse().unwrap()),
            prs: vec![Keyed {
                key: PrNumber::new(7),
                result: Ok(Some(RemotePr::read(&node).unwrap())),
            }],
        })
    });
    host.expect_check_runs().returning(|_, _| Ok(Vec::new()));
    host.expect_branches().returning(|_, _| Ok(Vec::new()));

    let act_done = Arc::new((Mutex::new(false), Condvar::new()));
    let act_wait = Arc::clone(&act_done);
    let act_release = Arc::clone(&act_done);

    let mut board = MockTicketBoard::new();
    board.expect_signed_in().returning(|| false);
    board.expect_check_login().returning(|| Ok(()));
    board
        .expect_site()
        .return_const("https://j.test".to_string());
    board.expect_all_statuses().returning(|| Ok(Vec::new()));
    board.expect_subtasks_of().returning(|_| Ok(Vec::new()));
    board
        .expect_descriptions()
        .returning(|_| Ok(std::collections::HashMap::new()));
    board.expect_me().returning(|| {
        Ok(Person {
            account_id: "me".parse().ok(),
            display_name: "Me".into(),
            ..Person::default()
        })
    });
    board.expect_my_tickets().returning(move |_| {
        let (lock, cv) = &*act_wait;
        let state = lock.lock().unwrap();
        let res = cv.wait_timeout_while(state, Duration::from_secs(5), |done| !*done);
        assert!(
            !res.unwrap().1.timed_out(),
            "slow Jira blocked Progress::Act"
        );
        Ok(TicketList {
            tickets: vec![Ticket::stub("PRJ-1".parse().unwrap())],
            has_sprints: false,
        })
    });

    let mut sessions = MockSessions::new();
    sessions.expect_list().returning(Vec::new);
    let claude = std::sync::Arc::new(MockProvider::new());
    let parts: Arc<dyn BackendParts> = Arc::new(TestParts {
        host,
        sessions,
        programs: MockPrograms::new(),
        sorting: crate::Sorting::new(std::sync::Arc::clone(&claude) as _),
        claude,
        notifier: MockNotifier::new(),
        board,
    });
    let checker = Checker::new(sb.state_dir.clone(), Checker::full_registry(&parts), parts);
    let mut events = Vec::new();
    let report = checker
        .check(&mut |p| match p {
            Progress::JiraStarted => events.push("jira_started"),
            Progress::Read { .. } => events.push("read"),
            Progress::Cards { .. } => events.push("cards"),
            Progress::Act { .. } => {
                events.push("act");
                let (lock, cv) = &*act_release;
                *lock.lock().unwrap() = true;
                cv.notify_all();
            }
        })
        .expect("check");
    assert_eq!(events, ["jira_started", "read", "cards", "act"]);
    assert!(report.failed.is_empty(), "{:?}", report.failed);
    assert_eq!(report.found.len(), 1);
    assert_eq!(report.found[0].key, "orders#7");
    assert_eq!(report.jira.state, "done");
}

#[cfg(feature = "plus")]
#[test]
fn slow_repo_is_excluded_from_first_look_mark() {
    use prw_pr::read::Repos;
    use prw_types::settings;

    let mut sb = CheckerSandbox::new("firstlook-slow");
    let mut stub = StubParts::empty(1_800_000_000);
    stub.sessions.expect_list().returning(Vec::new);
    let parts: Arc<dyn crate::parts::BackendParts> = Arc::new(stub);
    let checker = Checker::new(sb.state_dir.clone(), Checker::full_registry(&parts), parts);
    let repos = [
        settings::Repo {
            repo: "acme/orders".parse().unwrap(),
            name: "orders".parse().unwrap(),
            host: String::new(),
            me: Some("me".parse().unwrap()),
            folder: String::new(),
        },
        settings::Repo {
            repo: "acme/web".parse().unwrap(),
            name: "web".parse().unwrap(),
            host: String::new(),
            me: Some("me".parse().unwrap()),
            folder: String::new(),
        },
    ];
    let mut read = Repos::default();
    read.slow
        .push(("orders".into(), "reading orders took over 8 s".into()));
    let settings = prw_core::config::Settings::of(&sb.state_dir);
    let mut ctx =
        prw_pr::engine::Ctx::new(&mut sb.conn, &checker.registry, &sb.state_dir, &settings);
    checker
        .cards(
            &mut ctx,
            &repos,
            &mut read,
            &std::collections::HashSet::new(),
        )
        .unwrap();
    let looked = std::fs::read_to_string(sb.state_dir.config().with_file_name("looked-repos.json"))
        .unwrap_or_default();
    assert!(
        !looked.contains("orders"),
        "slow repo marked looked: {looked}"
    );
    assert!(
        looked.contains("web"),
        "fast repo not marked looked: {looked}"
    );
}

#[cfg(feature = "plus")]
fn scripted_provider(
    answer: impl Fn(&str) -> Result<String, TurnError> + Send + Sync + 'static,
) -> (MockProvider, Arc<Mutex<Vec<String>>>) {
    let asked = Arc::new(Mutex::new(Vec::new()));
    let recorded = Arc::clone(&asked);
    let mut provider = MockProvider::new();
    provider.expect_turn().returning(move |turn| {
        recorded.lock().unwrap().push(turn.prompt.to_string());
        answer(turn.prompt)
    });
    (provider, asked)
}

#[cfg(feature = "plus")]
#[test]
fn a_learned_pass_with_a_bad_reply_is_not_asked_again_every_round() {
    let mut sb = CheckerSandbox::new("bad-reply");
    let pics = vec![picture("made-up-repo#1", "t1", "Always validate inputs")];
    let (provider, asked) = scripted_provider(|_| Ok("Sorry, I can not help with that.".into()));
    let start = 1_700_000_000;

    for round in 0..3 {
        let now = start + round * 60;
        let leased = Checker::lease_learned_batches(&sb.conn, &pics, now);
        Checker::run_learned_batches_on(
            &sb.state_dir,
            &mut sb.conn,
            &provider,
            &SilentNotifier,
            &leased,
            now,
        );
    }

    assert_eq!(
        asked.lock().unwrap().len(),
        1,
        "the same fixed comments went to the model again in each of 3 check rounds, one minute apart"
    );
}

#[cfg(feature = "plus")]
#[test]
fn a_learned_pass_waits_while_the_model_is_held() {
    let mut sb = CheckerSandbox::new("held");
    std::fs::write(
        sb.state_dir.config(),
        r#"{"sessions":{"cli":"claude","usage_fallback":false}}"#,
    )
    .unwrap();
    let now = 1_700_000_000;
    Keep::on(&sb.conn)
        .note_put("plan-until", "claude", &(now + 600).to_string())
        .unwrap();
    let pics = vec![picture("made-up-repo#1", "t1", "Always validate inputs")];
    let (provider, asked) =
        scripted_provider(
            |_| Ok(r#"{"ops":[{"op":"add","text":"Validate inputs early"}]}"#.into()),
        );

    let leased = Checker::lease_learned_batches(&sb.conn, &pics, now);
    Checker::run_learned_batches_on(
        &sb.state_dir,
        &mut sb.conn,
        &provider,
        &SilentNotifier,
        &leased,
        now,
    );

    assert_eq!(
        asked.lock().unwrap().len(),
        0,
        "a learned-rules turn ran while Claude is held for its usage limit until {}",
        now + 600
    );
}

#[cfg(feature = "plus")]
#[test]
fn a_learned_pass_whose_turn_failed_is_tried_again_after_the_back_off() {
    let mut sb = CheckerSandbox::new("failed-turn");
    let pics = vec![picture("made-up-repo#1", "t1", "Always validate inputs")];
    let (provider, asked) = scripted_provider(|_| Err(TurnError::Said("the model is busy".into())));
    let start = 1_700_000_000;

    for now in [start, start + 60, start + 3_601] {
        let leased = Checker::lease_learned_batches(&sb.conn, &pics, now);
        Checker::run_learned_batches_on(
            &sb.state_dir,
            &mut sb.conn,
            &provider,
            &SilentNotifier,
            &leased,
            now,
        );
    }

    assert_eq!(
        asked.lock().unwrap().len(),
        2,
        "a failed turn is tried again one minute later, or not an hour later"
    );
}

#[cfg(feature = "plus")]
fn conn_parts() -> Arc<dyn crate::parts::BackendParts> {
    let mut stub = StubParts::empty(0);
    stub.sessions.expect_list().returning(Vec::new);
    stub.programs.expect_ps().returning(|_| Ok(String::new()));
    stub.board.expect_signed_in().returning(|| false);
    stub.board
        .expect_check_login()
        .returning(|| Err(prw_core::jira::Fail::NoSite("not set up".into())));
    Arc::new(stub)
}

#[cfg(feature = "plus")]
#[test]
fn checks_keep_their_database_connection_across_rounds() {
    use prw_pr::check::Check;

    let sb = CheckerSandbox::new("keep-conn");
    let parts = conn_parts();
    let checker = Checker::new(sb.state_dir.clone(), Checker::full_registry(&parts), parts);

    checker.check(&mut |_| {}).expect("first check");
    checker.check(&mut |_| {}).expect("second check");
    checker.offline();

    assert_eq!(Checker::opens_for(&sb.state_dir), 1);
}

#[cfg(feature = "plus")]
#[test]
fn a_store_error_drops_the_kept_connection() {
    use prw_pr::check::Check;

    let sb = CheckerSandbox::new("store-err-reopen");
    let parts = conn_parts();
    let checker = Checker::new(sb.state_dir.clone(), Checker::full_registry(&parts), parts);

    checker.check(&mut |_| {}).expect("first check");
    assert_eq!(Checker::opens_for(&sb.state_dir), 1);

    prw_store::testhelp::TestDb::rename_table(&sb.state_dir.db(), "states", "states_hidden")
        .unwrap();
    let failed = checker
        .check(&mut |_| {})
        .err()
        .expect("corrupt db fails check");
    assert!(failed.store, "expected store failure, got: {failed}");

    prw_store::testhelp::TestDb::rename_table(&sb.state_dir.db(), "states_hidden", "states")
        .unwrap();
    checker.check(&mut |_| {}).expect("third check reopens");
    assert_eq!(Checker::opens_for(&sb.state_dir), 2);
}

#[cfg(feature = "plus")]
#[test]
fn a_non_store_error_keeps_the_database_connection() {
    use prw_pr::check::Check;
    use serde_json::json;

    let sb = CheckerSandbox::new("non-store-err-keep");
    std::fs::write(
        sb.state_dir.config(),
        json!({"repos": [{"repo": "acme/orders", "name": "orders", "me": "me"}]}).to_string(),
    )
    .unwrap();
    let parts = conn_parts();
    let checker = Checker::new(sb.state_dir.clone(), Checker::full_registry(&parts), parts);

    let first = checker
        .check(&mut |_| {})
        .err()
        .expect("missing host fails");
    assert!(!first.store, "expected non-store failure, got: {first}");
    let second = checker
        .check(&mut |_| {})
        .err()
        .expect("missing host fails");
    assert!(!second.store, "expected non-store failure, got: {second}");
    assert_eq!(Checker::opens_for(&sb.state_dir), 1);
}

#[cfg(feature = "plus")]
struct SlowReadRound {
    began: i64,
    rows: Vec<prw_store::door::StateRow>,
}

#[cfg(feature = "plus")]
impl SlowReadRound {
    fn run(name: &str) -> SlowReadRound {
        use std::time::Duration;

        use prw_core::githost::remotepr::RemotePr;
        use prw_core::githost::{Keyed, MockGitHost, PrBatch, RepoDocument};
        use prw_pr::check::Check;
        use prw_store::door::StateRow;
        use prw_types::PrNumber;
        use serde_json::json;

        let sb = CheckerSandbox::new(name);
        std::fs::write(
            sb.state_dir.config(),
            json!({
                "repos": [{"repo": "acme/orders", "name": "orders", "me": "cy"}],
                "auto_review": {"background": false}
            })
            .to_string(),
        )
        .unwrap();
        let mut host = MockGitHost::new();
        host.expect_my_teams().returning(|_| Ok(Vec::new()));
        host.expect_repo_document().returning(|_, _, _, _| {
            std::thread::sleep(Duration::from_millis(1_600));
            Ok(RepoDocument {
                open: vec![PrNumber::new(7)],
                batch: PrBatch {
                    main: "main".into(),
                    main_sha: Some("aaaa111122223333444455556666777788889999".parse().unwrap()),
                    prs: Vec::new(),
                },
                ..Default::default()
            })
        });
        host.expect_prs().returning(|_, _, _| {
            let mut node = testkit::Whole::pr();
            node["number"] = json!(7);
            Ok(PrBatch {
                main: "main".into(),
                main_sha: Some("aaaa111122223333444455556666777788889999".parse().unwrap()),
                prs: vec![Keyed {
                    key: PrNumber::new(7),
                    result: Ok(Some(RemotePr::read(&node).unwrap())),
                }],
            })
        });
        host.expect_check_runs().returning(|_, _| Ok(Vec::new()));
        host.expect_branches().returning(|_, _| Ok(Vec::new()));
        let mut stub = StubParts::empty(0);
        stub.sessions.expect_list().returning(Vec::new);
        stub.programs.expect_ps().returning(|_| Ok(String::new()));
        stub.board.expect_signed_in().returning(|| false);
        stub.board
            .expect_check_login()
            .returning(|| Err(prw_core::jira::Fail::NoSite("not set up".into())));
        stub.host = Some(host);
        let parts: Arc<dyn crate::parts::BackendParts> = Arc::new(stub);
        let checker = Checker::new(sb.state_dir.clone(), Checker::full_registry(&parts), parts);

        let began = prw_types::clock::now();
        checker.check(&mut |_| {}).expect("check");
        SlowReadRound {
            began,
            rows: StateRow::list(&sb.conn).unwrap(),
        }
    }

    fn since(&self, tbl: &str, state: &str) -> i64 {
        self.rows
            .iter()
            .find(|row| row.tbl == tbl && row.key == "orders#7" && row.state == state)
            .unwrap_or_else(|| panic!("the round wrote no {tbl} state {state} for orders#7"))
            .since
            - self.began
    }
}

#[cfg(feature = "plus")]
#[test]
fn a_pass_queued_after_a_slow_github_read_is_stamped_when_it_began_to_wait() {
    let round = SlowReadRound::run("slow-read-queued");

    let since = round.since("pass", "queued");
    assert!(
        since >= 2,
        "the pass queued after a 1.6 s GitHub read is stamped {since} s after the round began, not 2 or more"
    );
}

#[cfg(feature = "plus")]
#[test]
fn the_cards_step_keeps_the_rounds_start_time_after_a_slow_github_read() {
    let round = SlowReadRound::run("slow-read-cards");

    let since = round.since("pr", "waits_for_approval");
    assert!(
        since <= 1,
        "the card the cards step moved is stamped {since} s after the round began, not at its start"
    );
}
