use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use prw_action::action::LoopButton;
use prw_core::config::Settings;
use prw_core::githost::GitHost;
use prw_core::log::OrLog;
use prw_core::notifier::Notifier;
use prw_core::{log, process};
use prw_pr::check::Check;
use prw_store::daily::Daily;
use prw_store::power::Power;
use prw_store::registry::Registry;
use prw_store::{keep, store};
use prw_types::clocks::Clock;
use prw_types::failure::{refused, Failure};
use prw_types::statedir::StateDir;
use prw_types::{clock, uncounted};
use serde_json::{json, Value};
use tokio::sync::{watch, Notify};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::chip::Facts;
use crate::gauge::Gauge;
use crate::pause::Pause;
use crate::reviewing::Reviewing;
use crate::round::Outcome;
use crate::schedule::{self, Timing};

const SLICE: f64 = 5.0;
const LIMIT_SECS: u64 = 600;
const ANSWER_SECS: u64 = 25;
const DAILY: &str = "daily";
const UNWIND: Duration = Duration::from_secs(10);

#[derive(Default)]
struct Mark {
    begun: u64,
    asked: bool,
    running: bool,
    last_end: Option<Instant>,
    last: Option<(i64, String, bool)>,
    paused: Option<Pause>,
    daily: String,
    told: String,
    reviewing: Reviewing,
}

pub type HostLookup = Arc<dyn Fn() -> Option<Arc<dyn GitHost>> + Send + Sync>;
type DailyWork = Arc<dyn Fn(&StateDir, &Registry, &str) -> Result<(), Failure> + Send + Sync>;
#[cfg(test)]
type Begun = Box<dyn Fn(&Watcher) + Send + Sync>;

pub struct Watcher {
    state_dir: StateDir,
    registry: Arc<Registry>,
    checker: Arc<dyn Check>,
    clock: Arc<dyn Clock>,
    notifier: Arc<dyn Notifier>,
    account: HostLookup,
    daily_work: DailyWork,
    gauge: Arc<Gauge>,
    off: AtomicBool,
    wake: Notify,
    mark: Mutex<Mark>,
    ended: watch::Sender<u64>,
    #[cfg(test)]
    on_begun: Option<Begun>,
}

fn limit() -> Duration {
    let secs = std::env::var("PRW_CHECK_LIMIT_SECS")
        .ok()
        .and_then(|secs| secs.parse().ok());
    Duration::from_secs(secs.unwrap_or(LIMIT_SECS))
}

fn answer_within() -> Duration {
    let secs = std::env::var("PRW_CHECK_NOW_ANSWER_SECS")
        .ok()
        .and_then(|secs| secs.parse().ok());
    Duration::from_secs(secs.unwrap_or(ANSWER_SECS))
}

impl Watcher {
    pub fn with_parts(
        state_dir: StateDir,
        registry: Arc<Registry>,
        checker: Arc<dyn Check>,
        clock: Arc<dyn Clock>,
        notifier: Arc<dyn Notifier>,
        account: HostLookup,
    ) -> Arc<Watcher> {
        Arc::new(Watcher {
            off: AtomicBool::new(Power::of(&state_dir).is_off()),
            state_dir,
            registry,
            checker,
            clock,
            notifier,
            account,
            daily_work: Arc::new(Self::cleanup),
            gauge: Arc::new(Gauge::own()),
            wake: Notify::new(),
            mark: Mutex::new(Mark::default()),
            ended: watch::channel(0).0,
            #[cfg(test)]
            on_begun: None,
        })
    }

    fn mark(&self) -> MutexGuard<'_, Mark> {
        self.mark
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn timing(&self) -> (Timing, u32) {
        (
            Timing::read(&self.state_dir),
            clock::local_minutes(self.clock.now()),
        )
    }

    pub async fn run(self: Arc<Self>, stop: CancellationToken) {
        loop {
            if stop.is_cancelled() {
                return;
            }
            uncounted::tick();
            self.daily().await;
            self.switched_on();
            if self.due() {
                self.check().await;
                continue;
            }
            tokio::select! {
                () = stop.cancelled() => return,
                () = self.wake.notified() => {}
                () = self.clock.sleep(SLICE) => {}
            }
        }
    }

    fn switched_on(&self) {
        let taken = Settings::of(&self.state_dir).auto_reviewed();
        let joined = self.mark().reviewing.look(taken);
        if joined.is_empty() || self.off.load(Ordering::SeqCst) {
            return;
        }
        let (timing, minutes) = self.timing();
        if schedule::starts_on_power_on(timing.mode(minutes)) {
            let names: Vec<_> = joined
                .iter()
                .map(prw_types::reponame::RepoName::as_str)
                .collect();
            log::action(&format!(
                "Automatic review on for {}: checking now",
                names.join(", ")
            ));
            self.mark().asked = true;
        }
    }

    fn due(&self) -> bool {
        if self.off.load(Ordering::SeqCst) {
            return false;
        }
        let (timing, minutes) = self.timing();
        let mark = self.mark();
        let since = mark.last_end.map(|at| self.clock.elapsed(at));
        schedule::due(
            timing.mode(minutes),
            since,
            mark.asked,
            mark.paused.is_some(),
        )
    }

    async fn end(work: JoinHandle<Outcome>) {
        process::halt(true);
        let _ = tokio::time::timeout(UNWIND, work).await;
        process::halt(false);
    }

    async fn check(&self) {
        let probe_github = {
            let mut mark = self.mark();
            mark.begun += 1;
            mark.asked = false;
            mark.running = true;
            mark.paused
                .as_ref()
                .is_some_and(|pause| pause.place == crate::net::Place::GitHub)
        };
        #[cfg(test)]
        if let Some(hook) = &self.on_begun {
            hook(self);
        }
        let (state_dir, checker) = (self.state_dir.clone(), Arc::clone(&self.checker));
        let (clock, notifier) = (Arc::clone(&self.clock), Arc::clone(&self.notifier));
        let account = Arc::clone(&self.account);
        let gauge = Arc::clone(&self.gauge);
        let mut work = tokio::task::spawn_blocking(move || {
            let account = account();
            Outcome::run(
                &state_dir,
                &*checker,
                &*clock,
                &*notifier,
                account.as_deref(),
                probe_github,
                &gauge,
            )
        });
        let outcome = match tokio::time::timeout(limit(), &mut work).await {
            Ok(Ok(outcome)) => outcome,
            Ok(Err(_)) => Outcome::failed("a check panicked".into()),
            Err(_) => {
                let said = format!("check: stopped after {} s, its limit", limit().as_secs());
                log::action(&said);
                Outcome::reported(&self.state_dir, None, &said);
                Self::end(work).await;
                Outcome::failed(said)
            }
        };
        let now = self.clock.now();
        {
            let mut mark = self.mark();
            mark.asked |= outcome.again;
            match (outcome.paused, mark.paused.take()) {
                (Some(place), None) => {
                    log::action(&format!("no network: waiting for {}", place.name()));
                    mark.paused = Some(Pause::begin(now, place, &*self.clock));
                    uncounted::paused(true, now);
                }
                (None, Some(pause)) => {
                    log::action(&format!("{} answers again", pause.place.name()));
                    uncounted::paused(false, now);
                }
                (_, kept) => mark.paused = kept,
            }
            if let Some(pause) = mark.paused.as_mut() {
                if pause.tell_now(&*self.clock) {
                    log::action(&pause.place.text());
                }
            }
            mark.running = false;
            mark.last_end = Some(self.clock.begin());
            mark.last = Some((now, outcome.said, outcome.ok));
        }
        self.ended.send_modify(|ended| *ended += 1);
    }

    async fn daily(&self) {
        let today = clock::day(self.clock.now());
        if self.mark().daily == today {
            return;
        }
        let (state_dir, registry) = (self.state_dir.clone(), Arc::clone(&self.registry));
        let (work, day) = (Arc::clone(&self.daily_work), today.clone());
        match tokio::task::spawn_blocking(move || work(&state_dir, &registry, &day)).await {
            Ok(Err(why)) => self.told_once(&today, why),
            Ok(Ok(())) | Err(_) => self.mark().daily = today,
        }
    }

    fn told_once(&self, today: &str, why: Failure) {
        if std::mem::replace(&mut self.mark().told, today.to_string()) != today {
            Err::<(), _>(why).or_log("daily run");
        }
    }

    fn cleanup(state_dir: &StateDir, registry: &Registry, today: &str) -> Result<(), Failure> {
        let conn = store::open(&state_dir.db()).map_err(|why| refused(why.to_string()))?;
        if keep::Keep::on(&conn).serve_get(DAILY)?.as_deref() == Some(today) {
            return Ok(());
        }
        Daily::new(state_dir).run(registry)?;
        prw_errors::Occurrence::forget_old(state_dir, Settings::of(state_dir).keep_logs_days());
        keep::Keep::on(&conn).serve_put(DAILY, today)
    }

    fn press(&self) -> u64 {
        let mut mark = self.mark();
        mark.asked = true;
        mark.begun + 1
    }

    pub async fn check_now(&self) -> Value {
        if self.off.load(Ordering::SeqCst) {
            return Self::answer(false, "shut down: Power on first");
        }
        let mut ended = self.ended.subscribe();
        let target = self.press();
        self.wake.notify_one();
        match tokio::time::timeout(answer_within(), ended.wait_for(|count| *count >= target)).await
        {
            Err(_) => return Self::answer(true, "Check still running: its result shows in Recent"),
            Ok(Err(_)) => return Self::answer(false, "PR Watch is stopping"),
            Ok(Ok(_)) => {}
        }
        let (said, ok) = self
            .mark()
            .last
            .as_ref()
            .map_or((String::new(), false), |(_, said, ok)| (said.clone(), *ok));
        Self::answer(ok, &said)
    }

    pub async fn act(&self, button: LoopButton) -> Value {
        match button {
            LoopButton::Run => self.check_now().await,
            LoopButton::Shutdown => {
                self.off.store(true, Ordering::SeqCst);
                self.mark().asked = false;
                Self::kept(Power::of(&self.state_dir).set(false), "shut down")
            }
            LoopButton::Reopen if self.off.load(Ordering::SeqCst) => {
                Self::answer(true, "stays shut down: Power on starts it")
            }
            LoopButton::PowerOn | LoopButton::Reopen => self.power_on(),
            LoopButton::Status => Self::answer(true, "status"),
        }
    }

    fn power_on(&self) -> Value {
        self.off.store(false, Ordering::SeqCst);
        let (timing, minutes) = self.timing();
        if schedule::starts_on_power_on(timing.mode(minutes)) {
            self.mark().asked = true;
        }
        self.wake.notify_one();
        Self::kept(Power::of(&self.state_dir).set(true), "powered on")
    }

    fn kept(saved: Result<(), prw_types::failure::Failure>, said: &str) -> Value {
        match saved {
            Ok(()) => Self::answer(true, said),
            Err(why) => Self::answer(false, &why.line),
        }
    }

    fn answer(ok: bool, message: &str) -> Value {
        json!({"ok": ok, "message": message})
    }

    pub fn status(&self) -> Value {
        let (timing, minutes) = self.timing();
        let mark = self.mark();
        let facts = Facts {
            off: self.off.load(Ordering::SeqCst),
            asked: mark.asked,
            checking: mark.running,
            paused: mark
                .paused
                .as_ref()
                .and_then(|pause| pause.seen(&*self.clock)),
            last: mark.last.clone(),
            checks: *self.ended.borrow(),
        };
        facts.watcher(&self.state_dir, &timing, minutes, self.clock.now())
    }
}

#[cfg(test)]
#[path = "tests/watcher.rs"]
mod tests;
