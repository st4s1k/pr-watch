use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use prw_types::awakeclock::AwakeClock;
use prw_types::clock;
use reqwest::blocking::Client;

pub const CONNECT_LIMIT: Duration = Duration::from_secs(4);
pub const IDLE_LIMIT: Duration = Duration::from_secs(60);
const SLEEP_GAP: i64 = 15;

#[derive(Clone, Copy, Debug)]
pub struct Stamp {
    pub wall: i64,
    pub awake: Duration,
}

type BuildClient = Arc<dyn Fn() -> Result<Client, reqwest::Error> + Send + Sync>;
type Clock = Arc<dyn Fn() -> Stamp + Send + Sync>;

struct State {
    client: Option<Client>,
    last: Option<Stamp>,
}

pub struct HttpPool {
    build: BuildClient,
    clock: Clock,
    state: Mutex<State>,
}

impl HttpPool {
    pub fn new(build: impl Fn() -> Result<Client, reqwest::Error> + Send + Sync + 'static) -> Self {
        Self {
            build: Arc::new(build),
            clock: Arc::new(|| Stamp {
                wall: clock::now(),
                awake: AwakeClock::now(),
            }),
            state: Mutex::new(State {
                client: None,
                last: None,
            }),
        }
    }

    #[cfg(test)]
    pub fn with_clock(mut self, clock: impl Fn() -> Stamp + Send + Sync + 'static) -> Self {
        self.clock = Arc::new(clock);
        self
    }

    fn stale(last: Stamp, now: Stamp) -> bool {
        let wall_idle = now.wall - last.wall;
        let awake_idle =
            i64::try_from(now.awake.saturating_sub(last.awake).as_secs()).unwrap_or(i64::MAX);
        let idle_secs = i64::try_from(IDLE_LIMIT.as_secs()).unwrap_or(60);
        wall_idle < 0 || wall_idle >= idle_secs || wall_idle - awake_idle > SLEEP_GAP
    }

    pub fn client(&self) -> Result<Client, reqwest::Error> {
        let now = (self.clock)();
        {
            let mut guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            if let (Some(client), Some(last)) = (&guard.client, guard.last) {
                if !Self::stale(last, now) {
                    let reused = client.clone();
                    guard.last = Some(now);
                    return Ok(reused);
                }
            }
        }
        let fresh = (self.build)()?;
        let old = {
            let mut guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            guard.last = Some(now);
            guard.client.replace(fresh.clone())
        };
        drop(old);
        Ok(fresh)
    }

    pub fn reset(&self) {
        let old = {
            let mut guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            guard.last = None;
            guard.client.take()
        };
        drop(old);
    }

    #[cfg(test)]
    pub fn is_started(&self) -> bool {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .client
            .is_some()
    }
}

#[cfg(test)]
#[path = "tests/httppool.rs"]
mod tests;
