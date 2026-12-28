use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use crate::cli::login::Login;
use crate::cli::loginentry::LoginEntry;
use crate::cli::providerrule::ProviderRule;
use crate::cli::standing::Standing;
use crate::cli::Cli;
use crate::config::Settings;
use crate::programs::Programs;
use prw_types::clock;
use prw_types::statedir::StateDir;

static BOOK: Mutex<Vec<LoginEntry>> = Mutex::new(Vec::new());
static DONE: Condvar = Condvar::new();
static LOOKS: AtomicU64 = AtomicU64::new(1);
static WAITING: AtomicBool = AtomicBool::new(false);
static SERVER_PROBE: Mutex<Option<Arc<dyn ServerProbe>>> = Mutex::new(None);

pub trait ServerProbe: Send + Sync {
    fn answers(&self, url: &str) -> bool;
}

struct Look {
    cli: Cli,
    id: u64,
}

impl Drop for Look {
    fn drop(&mut self) {
        let cleared = {
            let mut book = Providers::book();
            if let Some(entry) = book
                .iter_mut()
                .find(|entry| entry.cli == self.cli && entry.running == Some(self.id))
            {
                entry.running = None;
                true
            } else {
                false
            }
        };
        if cleared {
            DONE.notify_all();
        }
    }
}

pub struct Providers<'a> {
    state: &'a StateDir,
    programs: Option<&'a dyn Programs>,
}

impl<'a> Providers<'a> {
    pub fn new(state: &'a StateDir) -> Self {
        Self {
            state,
            programs: None,
        }
    }

    pub fn with(state: &'a StateDir, programs: &'a dyn Programs) -> Self {
        Self {
            state,
            programs: Some(programs),
        }
    }

    fn book() -> MutexGuard<'static, Vec<LoginEntry>> {
        BOOK.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn is_logged_out(why: &str) -> bool {
        Cli::ALL
            .into_iter()
            .any(|cli| cli.provider().info().is_logged_out_error(why))
    }

    pub fn active_cli(&self) -> Cli {
        self.active_cli_with(false)
    }

    fn active_cli_with(&self, wait: bool) -> Cli {
        Cli::default_for(&Settings::of(self.state), &|cli| {
            self.read_login(cli, wait).standing()
        })
    }

    pub fn used_clis(&self) -> Vec<Cli> {
        self.used_clis_for(self.active_cli())
    }

    fn used_clis_for(&self, active: Cli) -> Vec<Cli> {
        let settings = Settings::of(self.state);
        let mut used = vec![active];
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
        Settings::of(self.state).reviews_start_by_themselves()
    }

    pub fn background_wanted(&self) -> bool {
        let settings = Settings::of(self.state);
        settings.reviews_start_by_themselves()
            && settings.setting("auto_review")["background"] != false
    }

    pub fn clear_cache() {
        WAITING.store(false, Ordering::SeqCst);
        Self::book().clear();
        DONE.notify_all();
    }

    pub fn look_again() {
        for entry in Self::book().iter_mut() {
            entry.again = true;
        }
    }

    pub fn look_again_at_misses() {
        for entry in Self::book().iter_mut() {
            if entry.login.no_answer.is_some() {
                entry.again = true;
            }
        }
    }

    pub fn login_for(&self, cli: Cli) -> Login {
        self.read_login(cli, false)
    }

    pub fn cached_account(cli: Cli) -> Option<String> {
        Self::book()
            .iter()
            .find(|entry| entry.cli == cli)
            .and_then(|entry| entry.login.account().map(str::to_string))
    }

    fn read_login(&self, cli: Cli, wait: bool) -> Login {
        let (id, now) = {
            let mut book = Self::book();
            loop {
                let now = clock::now();
                let index = book
                    .iter()
                    .position(|entry| entry.cli == cli)
                    .unwrap_or_else(|| {
                        book.push(LoginEntry::new(cli));
                        book.len() - 1
                    });
                if book[index].running.is_some() {
                    if wait {
                        book = DONE.wait(book).unwrap_or_else(PoisonError::into_inner);
                        continue;
                    }
                    return book[index].login.clone();
                }
                if !book[index].due(now) {
                    return book[index].login.clone();
                }
                let id = LOOKS.fetch_add(1, Ordering::SeqCst);
                book[index].running = Some(id);
                break (id, now);
            }
        };
        let look = Look { cli, id };
        let status = match self.programs {
            Some(programs) => programs.sign_in(cli, self.state),
            None => cli.provider().login_status(self.state),
        };
        let login = {
            let mut book = Self::book();
            match book
                .iter_mut()
                .find(|entry| entry.cli == cli && entry.running == Some(id))
            {
                Some(entry) => {
                    entry.finish(status, now);
                    entry.login.clone()
                }
                None => book
                    .iter()
                    .find(|entry| entry.cli == cli)
                    .map(|entry| entry.login.clone())
                    .unwrap_or_default(),
            }
        };
        DONE.notify_all();
        drop(look);
        login
    }

    pub fn standing_for(&self, cli: Cli) -> Standing {
        self.login_for(cli).standing()
    }

    pub fn login_state_for(&self, cli: Cli) -> Option<String> {
        self.login_for(cli).problem()
    }

    pub fn both_signed_in(&self) -> bool {
        Cli::ALL
            .into_iter()
            .all(|cli| self.standing_for(cli).is_in())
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

    pub fn probe_through(probe: Arc<dyn ServerProbe>) {
        *SERVER_PROBE.lock().unwrap_or_else(PoisonError::into_inner) = Some(probe);
    }

    pub fn servers_answer() -> bool {
        let Some(url) = Self::probe_url() else {
            return true;
        };
        let probe = SERVER_PROBE
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        probe.is_none_or(|probe| probe.answers(&url))
    }

    pub fn gone(&self) -> bool {
        let active = self.active_cli_with(true);
        if !self
            .used_clis_for(active)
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
            Self::look_again();
            return false;
        }
        let failing = self.wanted() && self.read_login(active, true).failing();
        let away = failing && !Self::servers_answer();
        WAITING.store(away, Ordering::SeqCst);
        away
    }
}

#[cfg(all(test, unix))]
#[path = "../tests/providers.rs"]
mod tests;
