//! The loop: one check at a time, when the interval, the hours and the power say. Automatic review turned on asks for a
//! check, as Power on does. Check now waits for the check and says what it did; pressed during a check, it waits for
//! the next one. Shut down holds also after a restart.
use prw_core::config::Settings;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use prw_core::action::LoopButton;
use prw_core::daily::Daily;
use prw_core::power::Power;
use prw_core::statedir::StateDir;
use prw_core::table::Registry;
use prw_core::{clock, keep, log, process, store, uncounted};
use prw_pr::check::Check;
use serde_json::{json, Value};
use tokio::sync::{watch, Notify};
use tokio::task::JoinHandle;

use crate::chip::Facts;
use crate::pause::Pause;
use crate::reviewing::Reviewing;
use crate::round::Outcome;
use crate::schedule::{self, Timing};

/// How often, in the clock's seconds, the settings and the power are looked at.
const SLICE: f64 = 5.0;
/// A check that runs past this is stopped and said.
const LIMIT_SECS: u64 = 600;
/// Check now answers after this long, even when its check still runs.
const ANSWER_SECS: u64 = 25;
const DAILY: &str = "daily";
/// How long, in real seconds, the stopped check has to unwind before the commands of others run again.
const UNWIND: Duration = Duration::from_secs(10);

#[derive(Default)]
struct Mark {
    begun: u64,
    running: bool,
    last_end: Option<Instant>,
    /// When the last check ended and what it said.
    last: Option<(i64, String, bool)>,
    paused: Option<Pause>,
    daily: String,
    /// The repos Automatic review took at the last look.
    reviewing: Reviewing,
}

pub struct Watcher {
    state_dir: StateDir,
    registry: Arc<Registry>,
    /// The one that checks, handed in by the app.
    checker: Arc<dyn Check>,
    off: AtomicBool,
    asked: AtomicBool,
    wake: Notify,
    mark: Mutex<Mark>,
    /// How many checks have ended.
    ended: watch::Sender<u64>,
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
    pub fn new(
        state_dir: StateDir,
        registry: Arc<Registry>,
        checker: Arc<dyn Check>,
    ) -> Arc<Watcher> {
        Arc::new(Watcher {
            off: AtomicBool::new(Power::of(&state_dir).is_off()),
            state_dir,
            registry,
            checker,
            asked: AtomicBool::new(false),
            wake: Notify::new(),
            mark: Mutex::new(Mark::default()),
            ended: watch::channel(0).0,
        })
    }

    fn mark(&self) -> MutexGuard<'_, Mark> {
        self.mark
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn timing(&self) -> (Timing, u32) {
        (
            Timing::read(&self.state_dir),
            clock::local_minutes(clock::now()),
        )
    }

    /// The loop, until Quit.
    pub async fn run(self: Arc<Self>, mut stop: watch::Receiver<bool>) {
        loop {
            if *stop.borrow() {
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
                changed = stop.changed() => if changed.is_err() { return },
                _ = self.wake.notified() => {}
                _ = tokio::time::sleep(clock::real(SLICE)) => {}
            }
        }
    }

    /// Automatic review turned on, for all or for one repo, asks for a check at once, as Power on does: the check queues
    /// the open PRs. In Manual, or shut down, it asks for none.
    fn switched_on(&self) {
        let taken = Settings::of(&self.state_dir).auto_reviewed();
        let joined = self.mark().reviewing.look(taken);
        if joined.is_empty() || self.off.load(Ordering::SeqCst) {
            return;
        }
        let (timing, minutes) = self.timing();
        if schedule::starts_on_power_on(timing.mode(minutes)) {
            log::action(&format!(
                "Automatic review on for {}: checking now",
                joined.join(", ")
            ));
            self.asked.store(true, Ordering::SeqCst);
        }
    }

    fn due(&self) -> bool {
        if self.off.load(Ordering::SeqCst) {
            return false;
        }
        let (timing, minutes) = self.timing();
        let mark = self.mark();
        let since = mark.last_end.map(clock::elapsed);
        schedule::due(
            timing.mode(minutes),
            since,
            self.asked.load(Ordering::SeqCst),
            mark.paused.is_some(),
        )
    }

    /// A check that ran past its limit is ended, not only left behind: what it started stops, and what it would start
    /// next fails at once, so no gh or git command of it runs any more. The next check starts clean.
    async fn end(work: JoinHandle<Outcome>) {
        process::halt(true);
        let _ = tokio::time::timeout(UNWIND, work).await;
        process::halt(false);
    }

    #[allow(clippy::disallowed_methods)] // stray until app-root
    async fn check(&self) {
        {
            let mut mark = self.mark();
            mark.begun += 1;
            mark.running = true;
        }
        self.asked.store(false, Ordering::SeqCst);
        let (state_dir, checker) = (self.state_dir.clone(), self.checker.clone());
        let mut work = tokio::task::spawn_blocking(move || Outcome::run(&state_dir, &*checker));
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
        let now = clock::now();
        {
            let mut mark = self.mark();
            match (outcome.paused, mark.paused.take()) {
                (Some(place), None) => {
                    // it begins now; the log says "paused" once it shows (a minute old)
                    log::action(&format!("no network: waiting for {}", place.name()));
                    mark.paused = Some(Pause::begin(now, place));
                    uncounted::paused(true, now);
                }
                (None, Some(pause)) => {
                    log::action(&format!("{} answers again", pause.place.name()));
                    uncounted::paused(false, now);
                }
                (_, kept) => mark.paused = kept,
            }
            if let Some(pause) = mark.paused.as_mut() {
                if pause.tell_now() {
                    log::action(&pause.place.text());
                }
            }
            mark.running = false;
            mark.last_end = Some(Instant::now());
            mark.last = Some((now, outcome.said, outcome.ok));
        }
        self.ended.send_modify(|ended| *ended += 1);
    }

    /// The daily step, once a day: the logs and the rows past their days.
    async fn daily(&self) {
        let today = clock::day(clock::now());
        if std::mem::replace(&mut self.mark().daily, today.clone()) == today {
            return;
        }
        let (state_dir, registry) = (self.state_dir.clone(), self.registry.clone());
        let _ = tokio::task::spawn_blocking(move || {
            let conn = store::open(&state_dir.db()).ok()?;
            if keep::Keep::on(&conn).serve_get(DAILY).ok()?.as_deref() == Some(today.as_str()) {
                return None;
            }
            Daily::new(&state_dir).run(&registry).ok()?;
            prw_errors::Occurrence::forget_old(
                &state_dir,
                Settings::of(&state_dir).keep_logs_days(),
            );
            keep::Keep::on(&conn).serve_put(DAILY, &today).ok()
        })
        .await;
    }

    /// Check now: waits for a check that starts after the press, and says what it did. A check that runs past
    /// `answer_within` is answered "still running": the wait only reads the `ended` channel, so the check goes on.
    pub async fn check_now(&self) -> Value {
        if self.off.load(Ordering::SeqCst) {
            return self.answer(false, "shut down: Power on first");
        }
        let mut ended = self.ended.subscribe();
        let target = self.mark().begun + 1;
        self.asked.store(true, Ordering::SeqCst);
        self.wake.notify_one();
        match tokio::time::timeout(answer_within(), ended.wait_for(|count| *count >= target)).await
        {
            Err(_) => return self.answer(true, "Check still running: its result shows in Recent"),
            Ok(Err(_)) => return self.answer(false, "PR Watch is stopping"),
            Ok(Ok(_)) => {}
        }
        let (said, ok) = self
            .mark()
            .last
            .as_ref()
            .map_or((String::new(), false), |(_, said, ok)| (said.clone(), *ok));
        self.answer(ok, &said)
    }

    /// A button of the header; prw-serve adds the whole state to the answer.
    pub async fn act(&self, button: LoopButton) -> Value {
        match button {
            LoopButton::Run => self.check_now().await,
            LoopButton::Shutdown => {
                self.off.store(true, Ordering::SeqCst);
                self.asked.store(false, Ordering::SeqCst);
                self.kept(Power::of(&self.state_dir).set(false), "shut down")
            }
            LoopButton::PowerOn => self.power_on(),
            LoopButton::Reopen if self.off.load(Ordering::SeqCst) => {
                self.answer(true, "stays shut down: Power on starts it")
            }
            LoopButton::Reopen => self.power_on(),
            LoopButton::Status => self.answer(true, "status"),
        }
    }

    fn power_on(&self) -> Value {
        self.off.store(false, Ordering::SeqCst);
        let (timing, minutes) = self.timing();
        if schedule::starts_on_power_on(timing.mode(minutes)) {
            self.asked.store(true, Ordering::SeqCst);
        }
        self.wake.notify_one();
        self.kept(Power::of(&self.state_dir).set(true), "powered on")
    }

    fn kept(&self, saved: Result<(), prw_core::wire::Failure>, said: &str) -> Value {
        match saved {
            Ok(()) => self.answer(true, said),
            Err(why) => self.answer(false, &why.line),
        }
    }

    fn answer(&self, ok: bool, message: &str) -> Value {
        json!({"ok": ok, "message": message})
    }

    /// The watcher as the page reads it (`Facts::watcher`).
    pub fn status(&self) -> Value {
        let (timing, minutes) = self.timing();
        let mark = self.mark();
        let facts = Facts {
            off: self.off.load(Ordering::SeqCst),
            asked: self.asked.load(Ordering::SeqCst),
            checking: mark.running,
            paused: mark.paused.as_ref().and_then(Pause::seen),
            last: mark.last.clone(),
            checks: *self.ended.borrow(),
        };
        facts.watcher(&self.state_dir, &timing, minutes, clock::now())
    }
}
