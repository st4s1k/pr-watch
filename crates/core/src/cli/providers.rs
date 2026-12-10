use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use crate::cli::loginstatus::LoginStatus;
use crate::cli::providerrule::ProviderRule;
use crate::cli::Cli;
use crate::config::Settings;
use prw_types::clock;
use prw_types::statedir::StateDir;

const PROBE: Duration = Duration::from_secs(10);
const KEPT_SECONDS: i64 = 600;

struct CachedLogin {
    cli: Cli,
    at: i64,
    status: LoginStatus,
}

static LAST: Mutex<Vec<CachedLogin>> = Mutex::new(Vec::new());
static WAITING: AtomicBool = AtomicBool::new(false);

pub struct Providers<'a> {
    state: &'a StateDir,
}

impl<'a> Providers<'a> {
    pub fn new(state: &'a StateDir) -> Self {
        Self { state }
    }

    pub fn is_logged_out(why: &str) -> bool {
        Cli::ALL
            .into_iter()
            .any(|cli| cli.provider().info().is_logged_out_error(why))
    }

    pub fn active_cli(&self) -> Cli {
        Cli::default_for(&Settings::of(self.state), &|cli| {
            self.login_state_for(cli).is_none()
        })
    }

    pub fn used_clis(&self) -> Vec<Cli> {
        let settings = Settings::of(self.state);
        let mut used = vec![self.active_cli()];
        for rule in ProviderRule::list(&settings) {
            if rule.kind().is_none() {
                continue;
            }
            if let Some(cli) = rule.provider() {
                if !used.contains(&cli) {
                    used.push(cli);
                }
            }
        }
        used
    }

    pub fn wanted(&self) -> bool {
        Settings::of(self.state).setting("auto_review")["on"]
            .as_bool()
            .unwrap_or(true)
    }

    pub fn clear_cache() {
        WAITING.store(false, Ordering::SeqCst);
        if let Ok(mut last) = LAST.lock() {
            last.clear();
        }
    }

    pub fn login_status_for(&self, cli: Cli) -> LoginStatus {
        let now = clock::now();
        let Ok(mut last) = LAST.lock() else {
            return cli.provider().login_status(self.state);
        };
        if let Some(entry) = last.iter().find(|entry| entry.cli == cli) {
            if now - entry.at < KEPT_SECONDS {
                return entry.status.clone();
            }
        }
        let status = cli.provider().login_status(self.state);
        last.retain(|entry| entry.cli != cli);
        last.push(CachedLogin {
            cli,
            at: now,
            status: status.clone(),
        });
        status
    }

    pub fn login_state_for(&self, cli: Cli) -> Option<String> {
        self.login_status_for(cli).problem()
    }

    pub fn login_state(&self) -> Option<String> {
        self.login_state_for(self.active_cli())
    }

    pub fn both_signed_in(&self) -> bool {
        Cli::ALL
            .into_iter()
            .all(|cli| self.login_state_for(cli).is_none())
    }

    pub fn login_problem(&self) -> Option<String> {
        self.wanted().then(|| self.login_state()).flatten()
    }

    fn probe_url() -> Option<String> {
        Cli::ALL.into_iter().find_map(|cli| {
            let info = cli.provider().info();
            let default = info.probe_url?;
            Some(
                info.probe_env
                    .iter()
                    .find_map(|name| std::env::var(name).ok().filter(|url| !url.is_empty()))
                    .unwrap_or_else(|| default.to_string()),
            )
        })
    }

    pub fn servers_answer() -> bool {
        let Some(url) = Self::probe_url() else {
            return true;
        };
        let Ok(client) = reqwest::blocking::Client::builder().timeout(PROBE).build() else {
            return true;
        };
        match client.get(url).send() {
            Ok(_) => true,
            Err(failure) => {
                let mut chain = failure.to_string();
                let mut source = std::error::Error::source(&failure);
                while let Some(inner) = source {
                    chain = format!("{chain} {inner}");
                    source = inner.source();
                }
                let chain = chain.to_lowercase();
                !failure.is_timeout()
                    && ["certificate", "tls", "ssl"]
                        .iter()
                        .any(|w| chain.contains(w))
            }
        }
    }

    pub fn gone(&self) -> bool {
        if !self
            .used_clis()
            .into_iter()
            .any(|cli| cli.provider().info().needs_network_probe())
        {
            return false;
        }
        if WAITING.load(Ordering::SeqCst) {
            if !Self::servers_answer() {
                return true;
            }
            WAITING.store(false, Ordering::SeqCst);
            Self::clear_cache();
            return false;
        }
        let failing = self
            .login_problem()
            .is_some_and(|why| !why.ends_with("is not installed"));
        let away = failing && !Self::servers_answer();
        WAITING.store(away, Ordering::SeqCst);
        away
    }
}
