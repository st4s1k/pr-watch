use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holder {
    Press,
    Job,
}

#[derive(Default)]
struct Flights {
    held: Mutex<HashMap<String, Holder>>,
    freed: Condvar,
}

impl Flights {
    fn held(&self) -> MutexGuard<'_, HashMap<String, Holder>> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Clone, Default)]
pub struct InFlight {
    active: Arc<Flights>,
}

pub struct FlightGuard {
    key: String,
    active: Arc<Flights>,
}

impl InFlight {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn try_enter(&self, key: &str) -> Option<FlightGuard> {
        self.enter_as(key, Holder::Press)
    }

    pub fn wait_enter(&self, key: &str, limit: Duration) -> Option<FlightGuard> {
        let (mut held, _) = self
            .active
            .freed
            .wait_timeout_while(self.active.held(), limit, |held| held.contains_key(key))
            .unwrap_or_else(PoisonError::into_inner);
        if held.contains_key(key) {
            return None;
        }
        held.insert(key.to_string(), Holder::Press);
        Some(FlightGuard {
            key: key.to_string(),
            active: Arc::clone(&self.active),
        })
    }

    pub fn enter_as(&self, key: &str, holder: Holder) -> Option<FlightGuard> {
        let mut held = self.active.held();
        if held.contains_key(key) {
            return None;
        }
        held.insert(key.to_string(), holder);
        Some(FlightGuard {
            key: key.to_string(),
            active: Arc::clone(&self.active),
        })
    }

    pub fn is_active(&self, key: &str) -> bool {
        self.holder(key).is_some()
    }

    pub fn holder(&self, key: &str) -> Option<Holder> {
        self.active.held().get(key).copied()
    }

    pub fn keys(&self) -> HashSet<String> {
        self.active.held().keys().cloned().collect()
    }

    pub fn job_keys(&self) -> HashSet<String> {
        self.active
            .held()
            .iter()
            .filter(|(_, holder)| **holder == Holder::Job)
            .map(|(key, _)| key.clone())
            .collect()
    }

    pub fn jobs_left_after(&self, limit: Duration) -> usize {
        let jobs = |held: &HashMap<String, Holder>| {
            held.values()
                .filter(|holder| **holder == Holder::Job)
                .count()
        };
        let (held, _) = self
            .active
            .freed
            .wait_timeout_while(self.active.held(), limit, |held| jobs(held) > 0)
            .unwrap_or_else(PoisonError::into_inner);
        jobs(&held)
    }
}

impl Drop for FlightGuard {
    fn drop(&mut self) {
        self.active.held().remove(&self.key);
        self.active.freed.notify_all();
    }
}

#[cfg(test)]
#[path = "tests/inflight.rs"]
mod tests;
