use std::fs;
use std::sync::Arc;

use prw_core::cli::provider::{MockProvider, Provider};
use prw_core::cli::Cli;
use prw_core::config::Settings;
use prw_core::git::{Git, MockGit};
use prw_core::githost::GitHost;
use prw_core::notifier::{MockNotifier, Notifier};
use prw_core::programs::{MockPrograms, Programs};
use prw_core::releasefeed::ReleaseFeed;
use prw_core::sessions::{MockSessions, Sessions};
use prw_core::ticketboard::{MockTicketBoard, TicketBoard};
use prw_core::tokens::Tokens;
use prw_store::applock::AppLock;
use prw_store::keep::Keep;
use prw_store::store;
use prw_store::testhelp::TestDb;
use prw_types::clocks::{Clock, Sleeping};
use prw_types::loads::{Load, Loads};
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use super::CardRoutes;
use crate::parts::BackendParts;
use crate::runtime::AppRuntime;
use crate::slices::Sent;
use prw_types::fresh_dir;

fn world(name: &str) -> (StateDir, store::Db) {
    let dir = fresh_dir(&format!("prw-serve-cards-{name}"));
    let state_dir = StateDir::new(&dir);
    let conn = store::open(&state_dir.db()).unwrap();
    (state_dir, conn)
}

#[test]
fn first_seen_single_provider_persists_default_cli_so_later_second_sign_in_keeps_it() {
    let (state_dir, conn) = world("persist-first");
    fs::write(state_dir.config(), "{}").unwrap();

    let first = CardRoutes::provider_note_for(&state_dir, &conn, &["agy"], &|value| {
        Keep::on(&conn).serve_put("providers_seen", value).unwrap();
    });
    assert_eq!(first, None);
    assert_eq!(
        Cli::default_for(&Settings::of(&state_dir), &|_| {
            prw_core::cli::standing::Standing::In
        }),
        Cli::Agy
    );

    let second = CardRoutes::provider_note_for(&state_dir, &conn, &["claude", "agy"], &|value| {
        Keep::on(&conn).serve_put("providers_seen", value).unwrap();
    });
    assert_eq!(
        second,
        Some(prw_cards::ProviderNote {
            other: "Claude Code".into(),
            default: "Antigravity".into(),
        })
    );
    assert_eq!(
        Cli::default_for(&Settings::of(&state_dir), &|_| {
            prw_core::cli::standing::Standing::In
        }),
        Cli::Agy
    );
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn first_seen_default_provider_does_not_rewrite_config_until_second_signs_in() {
    let (state_dir, conn) = world("default-first");
    fs::write(state_dir.config(), "{}").unwrap();

    let first = CardRoutes::provider_note_for(&state_dir, &conn, &["claude"], &|value| {
        Keep::on(&conn).serve_put("providers_seen", value).unwrap();
    });
    assert_eq!(first, None);
    assert_eq!(fs::read_to_string(state_dir.config()).unwrap(), "{}");

    let second = CardRoutes::provider_note_for(&state_dir, &conn, &["claude", "agy"], &|value| {
        Keep::on(&conn).serve_put("providers_seen", value).unwrap();
    });
    assert_eq!(
        second,
        Some(prw_cards::ProviderNote {
            other: "Antigravity".into(),
            default: "Claude Code".into(),
        })
    );
    assert_eq!(
        Settings::of(&state_dir)
            .setting("sessions")
            .get("cli")
            .and_then(Value::as_str),
        Some("claude")
    );
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn both_signed_in_on_first_run_does_not_persist_default_cli() {
    let (state_dir, conn) = world("both-first");
    fs::write(state_dir.config(), "{}").unwrap();

    let first = CardRoutes::provider_note_for(&state_dir, &conn, &["claude", "agy"], &|value| {
        Keep::on(&conn).serve_put("providers_seen", value).unwrap();
    });
    assert_eq!(first, None);
    assert!(Settings::of(&state_dir)
        .setting("sessions")
        .get("cli")
        .is_none());
    let _ = fs::remove_dir_all(&state_dir);
}

fn agy_alone_writes_nothing(state_dir: &StateDir, conn: &store::Db) {
    let saved = std::cell::RefCell::new(Vec::new());

    let note = CardRoutes::provider_note_for(state_dir, conn, &["agy"], &|value| {
        saved.borrow_mut().push(value.to_string());
    });

    assert_eq!(note, None);
    assert_eq!(fs::read_to_string(state_dir.config()).unwrap(), "{}");
    assert!(saved.borrow().is_empty(), "{:?}", saved.borrow());
}

#[test]
fn a_provider_note_that_cannot_be_read_writes_no_default_program_and_no_new_note() {
    let (state_dir, conn) = world("note-unread");
    fs::write(state_dir.config(), "{}").unwrap();
    TestDb::rename_table(&state_dir.db(), "serve", "serve_gone").unwrap();

    agy_alone_writes_nothing(&state_dir, &conn);
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn a_provider_note_that_does_not_parse_writes_no_default_program_and_no_new_note() {
    let (state_dir, conn) = world("note-not-json");
    fs::write(state_dir.config(), "{}").unwrap();
    Keep::on(&conn)
        .serve_put("providers_seen", "not json")
        .unwrap();

    agy_alone_writes_nothing(&state_dir, &conn);
    let _ = fs::remove_dir_all(&state_dir);
}

struct FakeClock;

impl Clock for FakeClock {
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

pub(crate) struct FakeParts {
    git: MockGit,
    sessions: MockSessions,
    programs: MockPrograms,
    claude: std::sync::Arc<MockProvider>,
    sorting: crate::Sorting,
    notifier: MockNotifier,
    board: MockTicketBoard,
}

impl FakeParts {
    pub(crate) fn new() -> Self {
        let sha: prw_types::commitsha::CommitSha =
            "1111111111111111111111111111111111111111".parse().unwrap();
        let mut git = MockGit::new();
        let head_sha = sha.clone();
        git.expect_head().returning(move |_| Ok(head_sha.clone()));
        let res_sha = sha.clone();
        git.expect_resolve()
            .returning(move |_, _| Some(res_sha.clone()));
        git.expect_tags_merged()
            .returning(|_, _| Ok(vec!["v1.261.16".into()]));
        git.expect_newest_tag()
            .returning(|_| Some("v1.261.16".into()));
        git.expect_remotes()
            .returning(|_| Ok(vec!["origin".into()]));
        git.expect_upstream_branch()
            .returning(|_| Ok("origin/main".into()));
        git.expect_files().returning(|_, _| Ok(Vec::new()));
        git.expect_expanded_url().returning(|_| None);
        git.expect_remote_url().returning(|_| None);
        git.expect_fetch_from().returning(|_, _, _| Ok(()));
        let mut sessions = MockSessions::new();
        sessions.expect_list().returning(Vec::new);
        let mut board = MockTicketBoard::new();
        board.expect_site().returning(String::new);
        board
            .expect_sign_in()
            .returning(|| Err(prw_core::ticketboard::signedout::SignedOut::NothingSaved));
        let claude = std::sync::Arc::new(MockProvider::new());
        Self {
            git,
            sessions,
            programs: MockPrograms::new(),
            sorting: crate::Sorting::new(std::sync::Arc::clone(&claude) as _),
            claude,
            notifier: MockNotifier::new(),
            board,
        }
    }
}

impl FakeParts {
    pub(crate) fn signed_in_at(site: &str) -> Self {
        let mut parts = Self::new();
        let mut board = MockTicketBoard::new();
        let kept = site.to_string();
        board.expect_site().returning(move || kept.clone());
        board.expect_sign_in().returning(|| Ok(()));
        parts.board = board;
        parts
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

pub(crate) struct EnvGuard {
    key: &'static str,
    prev: Option<std::ffi::OsString>,
}

impl EnvGuard {
    pub(crate) fn set(key: &'static str, value: &std::path::Path) -> Self {
        let prev = std::env::var_os(key);
        std::env::set_var(key, value);
        Self { key, prev }
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        match &self.prev {
            Some(v) => std::env::set_var(self.key, v),
            None => std::env::remove_var(self.key),
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn live_panel_slice_includes_update_version() {
    let dir = std::env::temp_dir().join(format!("prw-live-panel-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join(".git")).unwrap();
    let _release_dir = EnvGuard::set("PRW_RELEASE_DIR", &dir);
    let state_dir = StateDir::new(&dir);
    fs::write(state_dir.config(), "{}").unwrap();
    let lock = AppLock::acquire(&state_dir, false).unwrap().unwrap();
    let parts: Arc<dyn BackendParts> = Arc::new(FakeParts::new());
    let runtime = AppRuntime::start(state_dir.clone(), parts, lock, None, None)
        .await
        .unwrap();

    let reading = Arc::clone(&runtime);
    let slices = tokio::task::spawn_blocking(move || Sent::read(&reading).unwrap())
        .await
        .unwrap();
    let panel = slices.panel.as_ref().expect("panel slice");

    assert_eq!(panel.version, "v1.261.16");

    runtime.shutdown("test").await;
    let _ = fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn recent_reads_cached_timeline_without_reading_state() {
    let dir = fresh_dir("prw-recent-cache");
    let state_dir = StateDir::new(&dir);
    fs::write(state_dir.config(), "{}").unwrap();
    let lock = AppLock::acquire(&state_dir, false).unwrap().unwrap();
    let parts: Arc<dyn BackendParts> = Arc::new(FakeParts::new());
    let runtime = AppRuntime::start(state_dir.clone(), Arc::clone(&parts), lock, None, None)
        .await
        .unwrap();

    let timeline: Vec<prw_answers::slices::TimelineEntry> = (1..=7)
        .map(|i| prw_answers::slices::TimelineEntry {
            at: format!("2026-12-15T10:0{i}:00Z"),
            kind: "new".into(),
            repo: "acme/harbor".into(),
            text: format!("harbor#{i}: new"),
            url: None,
            author: None,
        })
        .collect();
    runtime.slices.store(Arc::new(crate::slices::Slices {
        timeline: Some(timeline),
        ..Default::default()
    }));

    let missing = StateDir::new(dir.join("missing-db"));
    let ask = prw_answers::recent::RecentAsk {
        repo: None,
        page: 2,
    };
    let body = CardRoutes::recent_typed(&missing, &runtime.registry, &*parts, Some(&runtime), &ask)
        .unwrap();

    assert_eq!(body.page, 2);
    assert_eq!(body.pages, 2);
    assert_eq!(body.total, 7);
    assert_eq!(body.items.len(), 2);

    runtime.shutdown("test").await;
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_provider_without_an_answer_writes_no_first_look_and_no_default_program() {
    use std::os::unix::fs::PermissionsExt;
    let (state_dir, conn) = world("provider-no-answer");
    let bin = state_dir.join("bin");
    fs::create_dir_all(&bin).unwrap();
    for (program, body) in [("claude", "exit 1"), ("agy", "echo 'model-a  Model A'")] {
        let path = bin.join(program);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    std::env::set_var("PATH", &bin);
    std::env::set_var("PRW_PLACES", &bin);
    prw_core::cli::providers::Providers::clear_cache();
    fs::write(state_dir.config(), "{}").unwrap();

    let note = CardRoutes::provider_note(&state_dir, &conn, &|value| {
        Keep::on(&conn).serve_put("providers_seen", value).unwrap();
    });

    assert_eq!(note, None);
    assert_eq!(Keep::on(&conn).serve_get("providers_seen").unwrap(), None);
    assert_eq!(fs::read_to_string(state_dir.config()).unwrap(), "{}");
    prw_core::cli::providers::Providers::clear_cache();
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn the_summary_says_manual_from_the_timing_that_decides_the_checks() {
    let (state_dir, _conn) = world("summary-manual");
    let manual = |config: &str| {
        fs::write(state_dir.config(), config).unwrap();
        let answer = CardRoutes::summary_typed(
            &state_dir,
            &crate::checker::Checker::default_registry(),
            &FakeParts::new(),
        )
        .unwrap();
        answer["manual"].clone()
    };

    assert_eq!(manual(r#"{"check_interval": 0}"#), true);
    assert_eq!(manual(r#"{"check_interval": 60}"#), false);
    assert_eq!(manual("{}"), false);
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn reading_state_parts_for_ten_prs_takes_at_most_one_read_lock() {
    let (state_dir, mut conn) = world("state-parts-locks");
    fs::write(
        state_dir.config(),
        json!({"repos": [{"repo": "acme/orders", "name": "orders", "me": "me"}]}).to_string(),
    )
    .unwrap();
    let registry = crate::checker::Checker::default_registry();
    let settings = Settings::of(&state_dir);
    for n in 1..=10 {
        let key = format!("orders#{n}");
        let pic = prw_pr::picture::Picture {
            key: key.clone(),
            mine: true,
            head: format!("aaaa{n:04}").parse().ok(),
            ..prw_pr::picture::Picture::default()
        };
        Keep::on(&conn)
            .put_picture(
                prw_pr::engine::PR,
                &key,
                1_000_000,
                &serde_json::to_string(&pic).unwrap(),
            )
            .unwrap();
        let mut ctx = prw_pr::engine::Ctx::new(&mut conn, &registry, &state_dir, &settings);
        prw_pr::request::PullRequest::first_seen(
            &mut ctx,
            &key,
            prw_pr::event::PrEvent::SeenOpen,
            prw_pr::pr::Pr::InReview,
        )
        .unwrap();
    }

    let before = conn.read_locks();
    let answer =
        CardRoutes::read_state_without_window(&state_dir, &conn, &registry, &FakeParts::new())
            .unwrap()
            .rest;
    let locks = conn.read_locks() - before;

    assert_eq!(
        answer["myPrs"].as_array().map(Vec::len),
        Some(10),
        "{answer}"
    );
    assert!(locks <= 1, "{locks} read locks");
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn two_state_reads_without_a_write_call_card_all_in_once() {
    let (state_dir, mut conn) = world("state-cache-once");
    fs::write(
        state_dir.config(),
        json!({"repos": [{"repo": "acme/orders", "name": "orders", "me": "me"}]}).to_string(),
    )
    .unwrap();
    let registry = crate::checker::Checker::default_registry();
    let settings = Settings::of(&state_dir);
    let pic = prw_pr::picture::Picture {
        key: "orders#1".to_string(),
        mine: true,
        head: "aaaa0001".parse().ok(),
        ..prw_pr::picture::Picture::default()
    };
    Keep::on(&conn)
        .put_picture(
            prw_pr::engine::PR,
            "orders#1",
            1_000_000,
            &serde_json::to_string(&pic).unwrap(),
        )
        .unwrap();
    let mut ctx = prw_pr::engine::Ctx::new(&mut conn, &registry, &state_dir, &settings);
    prw_pr::request::PullRequest::first_seen(
        &mut ctx,
        "orders#1",
        prw_pr::event::PrEvent::SeenOpen,
        prw_pr::pr::Pr::InReview,
    )
    .unwrap();

    let before = prw_cards::Card::all_in_calls();
    let first =
        CardRoutes::read_state_without_window(&state_dir, &conn, &registry, &FakeParts::new())
            .unwrap()
            .rest;
    let second =
        CardRoutes::read_state_without_window(&state_dir, &conn, &registry, &FakeParts::new())
            .unwrap()
            .rest;
    let calls = prw_cards::Card::all_in_calls() - before;

    assert_eq!(calls, 1, "expected 1 Card::all_in call, got {calls}");
    assert_eq!(first["myPrs"], second["myPrs"]);
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn store_write_between_reads_rebuilds_state_for_same_and_other_connection() {
    let (state_dir, mut conn) = world("state-cache-write");
    fs::write(
        state_dir.config(),
        json!({"repos": [{"repo": "acme/orders", "name": "orders", "me": "me"}]}).to_string(),
    )
    .unwrap();
    let registry = crate::checker::Checker::default_registry();
    let settings = Settings::of(&state_dir);
    let seed = |db: &mut prw_store::store::Db, n: u32| {
        let key = format!("orders#{n}");
        let pic = prw_pr::picture::Picture {
            key: key.clone(),
            mine: true,
            head: format!("aaaa{n:04}").parse().ok(),
            ..prw_pr::picture::Picture::default()
        };
        Keep::on(db)
            .put_picture(
                prw_pr::engine::PR,
                &key,
                1_000_000,
                &serde_json::to_string(&pic).unwrap(),
            )
            .unwrap();
        let mut ctx = prw_pr::engine::Ctx::new(db, &registry, &state_dir, &settings);
        prw_pr::request::PullRequest::first_seen(
            &mut ctx,
            &key,
            prw_pr::event::PrEvent::SeenOpen,
            prw_pr::pr::Pr::InReview,
        )
        .unwrap();
    };

    seed(&mut conn, 1);
    let before = prw_cards::Card::all_in_calls();
    let first =
        CardRoutes::read_state_without_window(&state_dir, &conn, &registry, &FakeParts::new())
            .unwrap()
            .rest;
    assert_eq!(first["myPrs"].as_array().map(Vec::len), Some(1));
    assert_eq!(prw_cards::Card::all_in_calls() - before, 1);

    seed(&mut conn, 2);
    let second =
        CardRoutes::read_state_without_window(&state_dir, &conn, &registry, &FakeParts::new())
            .unwrap()
            .rest;
    assert_eq!(second["myPrs"].as_array().map(Vec::len), Some(2));
    assert_eq!(prw_cards::Card::all_in_calls() - before, 2);

    let mut other = prw_store::store::open(&state_dir.db()).unwrap();
    seed(&mut other, 3);
    let third =
        CardRoutes::read_state_without_window(&state_dir, &conn, &registry, &FakeParts::new())
            .unwrap()
            .rest;
    assert_eq!(third["myPrs"].as_array().map(Vec::len), Some(3));
    assert_eq!(prw_cards::Card::all_in_calls() - before, 3);

    let _ = fs::remove_dir_all(&state_dir);
}

const STATUS_ONLY: [&str; 4] = ["sessions", "notices", "ui", "whatsNewSeen"];

#[test]
fn only_the_status_answer_adds_the_sessions_badge_the_notices_and_the_look() {
    let (state_dir, conn) = world("status-extras");
    fs::write(state_dir.config(), "{}").unwrap();
    Keep::on(&conn)
        .serve_put("ui", r#"{"darkTheme":"cosmic","whatsNewSeen":"1.2.3"}"#)
        .unwrap();
    prw_errors::Report::new("test", "error", "something broke")
        .send(&state_dir)
        .unwrap();
    let mut registry = prw_store::registry::Registry::default();
    prw_pr::register(&mut registry);
    let parts = FakeParts::new();

    let (_, page) = CardRoutes::read_state(&state_dir, &registry, &parts, None).unwrap();
    let page = page.json();
    Loads::reset();
    let status = CardRoutes::status_typed(&state_dir, &registry, &parts, None).unwrap();
    let errors_read = Loads::count(Load::Errors);
    let _ = fs::remove_dir_all(&state_dir);

    for part in STATUS_ONLY {
        assert!(page.get(part).is_none(), "the page state holds {part}");
    }
    assert_eq!(page["errors"], json!({"open": 1, "worst": "error"}));
    assert_eq!(status["errors"], page["errors"]);
    assert_eq!(status["sessions"], json!({"live": 0, "rogue": 0}));
    assert_eq!(status["notices"][0]["text"], "something broke");
    assert_eq!(status["ui"]["darkTheme"], "cosmic");
    assert_eq!(status["whatsNewSeen"], "1.2.3");
    assert_eq!(errors_read, 1);
}
