use std::collections::{HashMap, HashSet};
use std::sync::{Condvar, Mutex};

enum State {
    Probing,
    Alive,
    Offline(String),
}

pub(super) struct HostGate {
    state: Mutex<HashMap<String, State>>,
    ready: Condvar,
}

pub(super) enum Turn<'a> {
    Probe(ProbeGuard<'a>),
    Go,
    Offline(String),
}

pub(super) struct ProbeGuard<'a> {
    gate: &'a HostGate,
    host: String,
    settled: bool,
}

impl HostGate {
    pub(super) fn new(alive: HashSet<String>, offline: HashMap<String, String>) -> Self {
        let mut state = HashMap::new();
        for host in alive {
            state.insert(host, State::Alive);
        }
        for (host, why) in offline {
            state.insert(host, State::Offline(why));
        }
        Self {
            state: Mutex::new(state),
            ready: Condvar::new(),
        }
    }

    pub(super) fn enter(&self, host: &str) -> Turn<'_> {
        let mut guard = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        loop {
            match guard.get(host) {
                None => {
                    guard.insert(host.to_string(), State::Probing);
                    return Turn::Probe(ProbeGuard {
                        gate: self,
                        host: host.to_string(),
                        settled: false,
                    });
                }
                Some(State::Probing) => {
                    guard = self
                        .ready
                        .wait(guard)
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                }
                Some(State::Alive) => return Turn::Go,
                Some(State::Offline(why)) => return Turn::Offline(why.clone()),
            }
        }
    }

    pub(super) fn mark_offline(&self, host: &str, why: String) {
        self.finish(host, State::Offline(why));
    }

    fn finish(&self, host: &str, next: State) {
        let mut guard = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.insert(host.to_string(), next);
        self.ready.notify_all();
    }
}

impl ProbeGuard<'_> {
    pub(super) fn mark_alive(mut self) {
        self.settled = true;
        self.gate.finish(&self.host, State::Alive);
    }

    pub(super) fn mark_offline(mut self, why: String) {
        self.settled = true;
        self.gate.finish(&self.host, State::Offline(why));
    }
}

impl Drop for ProbeGuard<'_> {
    fn drop(&mut self) {
        if !self.settled {
            self.gate.finish(&self.host, State::Alive);
        }
    }
}
