use std::collections::{HashMap, HashSet};
use std::sync::{Condvar, Mutex};

use prw_core::githost::GitHost;
use prw_core::log::{self, OrLog};
use prw_store::keep;
use prw_store::store::Db;
use prw_types::settings;

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    KnownGone,
    Probing,
    Alive,
    Gone,
}

#[derive(Default)]
struct Inner {
    states: HashMap<String, State>,
    worked: HashSet<String>,
}

pub struct Servers {
    was_gone: HashSet<String>,
    inner: Mutex<Inner>,
    ready: Condvar,
}

impl Servers {
    pub fn known_gone(conn: &Db, host: &str) -> Option<i64> {
        keep::Keep::on(conn)
            .note_get(keep::SERVER_GONE, host)
            .ok()
            .flatten()
            .and_then(|text| text.parse().ok())
    }

    pub fn why(host: &str) -> String {
        format!("could not reach {host}")
    }

    pub fn new(conn: &Db, repos: &[settings::Repo]) -> Self {
        let mut was_gone = HashSet::new();
        let mut states = HashMap::new();
        for repo in repos {
            let host = repo.host_or_default();
            if was_gone.contains(host) || states.contains_key(host) {
                continue;
            }
            if Self::known_gone(conn, host).is_some() {
                was_gone.insert(host.to_string());
                states.insert(host.to_string(), State::KnownGone);
            }
        }
        Self {
            was_gone,
            inner: Mutex::new(Inner {
                states,
                worked: HashSet::new(),
            }),
            ready: Condvar::new(),
        }
    }

    pub fn is_known_gone(&self, host: &str) -> bool {
        self.was_gone.contains(host)
    }

    pub fn probe_known(&self, server: &str, host: &dyn GitHost) -> bool {
        let unreachable = host.unreachable(server);
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let next = if unreachable && !guard.worked.contains(server) {
            State::Gone
        } else {
            State::Alive
        };
        guard.states.insert(server.to_string(), next);
        self.ready.notify_all();
        next == State::Gone
    }

    pub fn mark_worked(&self, server: &str) {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.worked.insert(server.to_string());
        guard.states.insert(server.to_string(), State::Alive);
        self.ready.notify_all();
    }

    pub fn check_drop(&self, server: &str, host: &dyn GitHost) -> bool {
        {
            let mut guard = self
                .inner
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            loop {
                if guard.worked.contains(server) {
                    return false;
                }
                match guard.states.get(server).copied() {
                    Some(State::Gone) => return true,
                    Some(State::Alive) => return false,
                    Some(State::Probing) => {
                        guard = self
                            .ready
                            .wait(guard)
                            .unwrap_or_else(std::sync::PoisonError::into_inner);
                    }
                    None | Some(State::KnownGone) => {
                        guard.states.insert(server.to_string(), State::Probing);
                        break;
                    }
                }
            }
        }
        let unreachable = host.unreachable(server);
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let next = if guard.worked.contains(server) || !unreachable {
            State::Alive
        } else {
            State::Gone
        };
        guard.states.insert(server.to_string(), next);
        self.ready.notify_all();
        next == State::Gone
    }

    pub fn should_skip(&self, server: &str) -> bool {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        loop {
            if guard.worked.contains(server) {
                return false;
            }
            match guard.states.get(server).copied() {
                Some(State::Gone) => return true,
                Some(State::Probing) => {
                    guard = self
                        .ready
                        .wait(guard)
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                }
                _ => return false,
            }
        }
    }

    pub fn finish(&self, conn: &Db, now: i64) -> Vec<String> {
        let guard = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut gone: Vec<String> = guard
            .states
            .iter()
            .filter(|(host, state)| **state == State::Gone && !guard.worked.contains(host.as_str()))
            .map(|(host, _)| host.clone())
            .collect();
        gone.sort_unstable();
        let gone_set: HashSet<&str> = gone.iter().map(String::as_str).collect();
        for host in &gone {
            if !self.was_gone.contains(host.as_str()) {
                keep::Keep::on(conn)
                    .note_put(keep::SERVER_GONE, host, &now.to_string())
                    .or_log("server gone note");
                log::action(&format!("can't reach {host}"));
            }
        }
        let mut recovered: Vec<&str> = self
            .was_gone
            .iter()
            .map(String::as_str)
            .filter(|host| !gone_set.contains(host))
            .collect();
        recovered.sort_unstable();
        for host in recovered {
            keep::Keep::on(conn)
                .note_del(keep::SERVER_GONE, host)
                .or_log("server gone note");
            log::action(&format!("{host} answers again"));
        }
        gone
    }
}

#[cfg(test)]
#[path = "tests/servers.rs"]
mod tests;
