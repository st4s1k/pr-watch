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
use prw_store::applock::AppLock;
use prw_store::keep::Keep;
use prw_store::store;
use prw_types::clocks::{Clock, Sleeping};
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use super::CardRoutes;
use crate::parts::BackendParts;
use crate::runtime::AppRuntime;
use crate::slices::Sent;

fn world(name: &str) -> (StateDir, store::Db) {
    let dir = std::env::temp_dir().join(format!("prw-serve-cards-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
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
    assert_eq!(first, Value::Null);
    assert_eq!(
        Cli::default_for(&Settings::of(&state_dir), &|_| true),
        Cli::Agy
    );

    let second = CardRoutes::provider_note_for(&state_dir, &conn, &["claude", "agy"], &|value| {
        Keep::on(&conn).serve_put("providers_seen", value).unwrap();
    });
    assert_eq!(
        second,
        json!({"other": "Claude Code", "default": "Antigravity"})
    );
    assert_eq!(
        Cli::default_for(&Settings::of(&state_dir), &|_| true),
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
    assert_eq!(first, Value::Null);
    assert_eq!(fs::read_to_string(state_dir.config()).unwrap(), "{}");

    let second = CardRoutes::provider_note_for(&state_dir, &conn, &["claude", "agy"], &|value| {
        Keep::on(&conn).serve_put("providers_seen", value).unwrap();
    });
    assert_eq!(
        second,
        json!({"other": "Antigravity", "default": "Claude Code"})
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
    assert_eq!(first, Value::Null);
    assert!(Settings::of(&state_dir)
        .setting("sessions")
        .get("cli")
        .is_none());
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
        let mut sessions = MockSessions::new();
        sessions.expect_list().returning(Vec::new);
        let mut board = MockTicketBoard::new();
        board.expect_site().returning(String::new);
        board.expect_signed_in().returning(|| false);
        Self {
            git,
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

struct EnvGuard {
    key: &'static str,
    prev: Option<std::ffi::OsString>,
}

impl EnvGuard {
    fn set(key: &'static str, value: &std::path::Path) -> Self {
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

    let slices = Sent::read(&runtime);
    let panel = slices
        .iter()
        .find(|(kind, _)| *kind == "panel")
        .map(|(_, value)| value)
        .expect("panel slice");

    let status = slices
        .iter()
        .find(|(kind, _)| *kind == "status")
        .map(|(_, value)| value)
        .expect("status slice");

    assert_eq!(panel["version"].as_str(), Some("v1.261.16"));
    assert_eq!(status["update"]["version"].as_str(), Some("v1.261.16"));

    runtime.shutdown("test").await;
    let _ = fs::remove_dir_all(&dir);
}
