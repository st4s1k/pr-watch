use std::collections::BTreeSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use prw_backend::{AppRuntime, Backend, BackendParts, Checker};
use prw_cli::adapters::Adapters;
use prw_core::cli::provider::Provider;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::log::Logs;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::releasefeed::ReleaseFeed;
use prw_core::sessions::Sessions;
use prw_core::spans::Spans;
use prw_core::ticketboard::TicketBoard;
use prw_core::tokens::Tokens;
use prw_store::applock::AppLock;
use prw_store::store::Store;
use prw_store::Role;
use prw_switch::{OldFiles, Switch};
use prw_types::clocks::Clock;
use prw_types::statedir::StateDir;
use serde_json::Value;
use testkit::Sandbox;

struct TestParts(Arc<Adapters>);

impl BackendParts for TestParts {
    fn git(&self) -> Option<&dyn Git> {
        self.0.git()
    }

    fn git_or(&self) -> Result<&dyn Git, &str> {
        self.0.git_or()
    }

    fn host(&self) -> Option<&dyn GitHost> {
        self.0.host()
    }

    fn host_or(&self) -> Result<&dyn GitHost, &str> {
        self.0.host_or()
    }

    fn feed(&self) -> Option<&dyn ReleaseFeed> {
        self.0.feed()
    }

    fn sessions(&self) -> &dyn Sessions {
        self.0.sessions()
    }

    fn programs(&self) -> &dyn Programs {
        self.0.programs()
    }

    fn claude(&self) -> &dyn Provider {
        self.0.claude()
    }

    fn notifier(&self) -> &dyn Notifier {
        self.0.notifier()
    }

    fn board(&self) -> &dyn TicketBoard {
        self.0.board()
    }

    fn tokens(&self) -> &dyn Tokens {
        self.0.tokens()
    }

    fn watcher_clock(&self) -> Arc<dyn Clock> {
        self.0.watcher_clock()
    }

    fn watcher_notifier(&self) -> Arc<dyn Notifier> {
        self.0.watcher_notifier()
    }

    fn watcher_host(&self) -> Option<Arc<dyn GitHost>> {
        self.0.watcher_host()
    }
}

static SERVER_GUARD: Mutex<()> = Mutex::new(());

pub struct Server {
    pub runtime: Arc<AppRuntime>,
    tokio: tokio::runtime::Runtime,
    prev_cwd: Option<PathBuf>,
    prev_env: Vec<(OsString, Option<OsString>)>,
    _guard: MutexGuard<'static, ()>,
}

impl Server {
    pub fn start(s: &Sandbox, env: &[(&str, &str)]) -> Server {
        let guard = SERVER_GUARD
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let command = s.command(Path::new(crate::common::PRW));
        let mut keys = BTreeSet::new();
        for (key, _) in command.get_envs() {
            keys.insert(key.to_os_string());
        }
        keys.insert(OsString::from("PRW_RELEASE_DIR"));
        for (key, _) in env {
            keys.insert(OsString::from(key));
        }
        let prev_env: Vec<(OsString, Option<OsString>)> = keys
            .into_iter()
            .map(|key| {
                let was = std::env::var_os(&key);
                (key, was)
            })
            .collect();
        let prev_cwd = std::env::current_dir().ok();
        let _ = std::env::set_current_dir(s.root());
        for (key, value) in command.get_envs() {
            match value {
                Some(value) => std::env::set_var(key, value),
                None => std::env::remove_var(key),
            }
        }
        std::env::set_var("PRW_RELEASE_DIR", s.root().join("no-release"));
        for (key, value) in env {
            std::env::set_var(key, value);
        }
        prw_types::uncounted::reset();
        prw_core::cli::providers::Providers::clear_cache();
        prw_health::Health::clear_cache();

        let state_dir = env
            .iter()
            .rev()
            .find(|(key, _)| *key == "PRW_STATE_DIR")
            .map_or_else(
                || StateDir::new(s.state()),
                |(_, path)| StateDir::new(PathBuf::from(path)),
            );

        Store::set_process_role(Role::App);
        Adapters::init_notices();
        Spans::over_budget_to(prw_errors::Report::over_budget);
        prw_core::log::save_failed_to(prw_errors::Report::save_failed);
        Logs::new(&state_dir).init();
        prw_errors::Report::release_from(Adapters::running_version);

        let parts: Arc<dyn BackendParts> = Arc::new(TestParts(Arc::new(Adapters::new(&state_dir))));
        let registry = Checker::full_registry(&parts);
        Switch::new(&state_dir, &registry, parts.programs(), parts.git()).on_start();
        let lock = AppLock::acquire(&state_dir, false)
            .expect("app lock")
            .expect("app lock held by another test server");

        let tokio = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("tokio runtime");
        let runtime = tokio
            .block_on(AppRuntime::start(
                state_dir.clone(),
                Arc::clone(&parts),
                lock,
                None,
                None,
            ))
            .expect("app runtime");

        let old_dir = state_dir;
        let old_parts = parts;
        tokio.spawn(async move {
            let _ = tokio::task::spawn_blocking(move || {
                OldFiles::new(&old_dir, old_parts.programs(), old_parts.git()).on_listen();
            })
            .await;
        });

        Server {
            runtime,
            tokio,
            prev_cwd,
            prev_env,
            _guard: guard,
        }
    }

    pub fn stop(self) {
        drop(self);
    }

    pub fn is_running(&self) -> bool {
        self.runtime.lock_held()
    }

    pub fn get(&self, path: &str) -> Reply {
        let (code, value) = prw_backend::readpath::ReadPath::get_live(&self.runtime, path);
        Reply {
            code,
            head: String::new(),
            body: value.to_string(),
        }
    }

    pub fn page(&self, path: &str) -> Reply {
        self.get(path)
    }

    pub fn api(&self, method: &str, path: &str, body: &Value) -> Reply {
        if method == "GET" {
            return self.get(path);
        }
        let (code, value) = Backend::post(&self.runtime, path, body);
        Reply {
            code,
            head: String::new(),
            body: value.to_string(),
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.tokio.block_on(self.runtime.shutdown("test"));
        if let Some(cwd) = self.prev_cwd.take() {
            let _ = std::env::set_current_dir(cwd);
        }
        for (key, value) in self.prev_env.drain(..) {
            match value {
                Some(value) => std::env::set_var(key, value),
                None => std::env::remove_var(key),
            }
        }
    }
}

pub struct Reply {
    pub code: u16,
    pub head: String,
    pub body: String,
}

impl Reply {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.body)
            .unwrap_or_else(|why| panic!("not JSON ({why}): {}", self.body))
    }
}
