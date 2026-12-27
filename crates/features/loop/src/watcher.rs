use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use prw_action::action::LoopButton;
use prw_core::config::Settings;
use prw_core::githost::GitHost;
use prw_core::log::OrLog;
use prw_core::notifier::Notifier;
use prw_core::standin::StandIn;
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
use tokio_util::task::TaskTracker;

use crate::chip::Facts;
use crate::configwatch::ConfigWatch;
use crate::gauge::Gauge;
use crate::logins::{LiveLogins, Logins};
use crate::net::Place;
use crate::nextcheck::NextCheck;
use crate::pause::Pause;
use crate::probes::Probes;
use crate::reviewing::LastSwitches;
use crate::round::{Checked, Outcome};
use crate::schedule::{self, Round, Timing};
use crate::steps::Steps;

const SLICE: f64 = 5.0;
const DAILY_AGAIN_SECS: i64 = 600;
const LIMIT_SECS: u64 = 600;
pub const UNWIND_SECS: u64 = 10;
const ANSWER_SECS: u64 = 25;
const DAILY: &str = "daily";

struct Bounds {
    limit: Duration,
    unwind: Duration,
    answer: Duration,
}

impl Bounds {
    fn read() -> Bounds {
        Bounds {
            limit: StandIn("PRW_CHECK_LIMIT_SECS").secs_or(LIMIT_SECS),
            unwind: StandIn("PRW_CHECK_UNWIND_SECS").secs_or(UNWIND_SECS),
            answer: StandIn("PRW_CHECK_NOW_ANSWER_SECS").secs_or(ANSWER_SECS),
        }
    }
}

#[derive(Default)]
struct Mark {
    begun: u64,
    asked: bool,
    running: Option<Round>,
    dropped: bool,
    last_end: Option<Instant>,
    tried: Option<i64>,
    last: Option<(i64, String, bool)>,
    paused: Option<Pause>,
    daily: String,
    daily_failed: Option<i64>,
    told: String,
    stuck: bool,
    switches: LastSwitches,
}

enum Ran<T> {
    Done(T),
    Panicked,
    Stopped(String),
}

pub type HostLookup = Arc<dyn Fn() -> Option<Arc<dyn GitHost>> + Send + Sync>;
pub type Restart = Arc<dyn Fn() + Send + Sync>;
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
    restart: Restart,
    daily_work: DailyWork,
    bounds: Bounds,
    gauge: Arc<Gauge>,
    logins: Arc<dyn Logins>,
    off: AtomicBool,
    unread: AtomicBool,
    wake: Notify,
    mark: Mutex<Mark>,
    ended: watch::Sender<u64>,
    work: TaskTracker,
    #[cfg(test)]
    on_begun: Option<Begun>,
}

impl Watcher {
    pub fn with_parts(
        state_dir: StateDir,
        registry: Arc<Registry>,
        checker: Arc<dyn Check>,
        clock: Arc<dyn Clock>,
        notifier: Arc<dyn Notifier>,
        account: HostLookup,
        restart: Restart,
    ) -> Arc<Watcher> {
        let read = Power::of(&state_dir).read();
        if let Err(why) = &read {
            log::action(&format!(
                "power state not read ({}): PR Watch stays shut down until it can read it",
                why.line
            ));
        }
        Arc::new(Watcher {
            off: AtomicBool::new(read.as_ref().map_or(true, |off| *off)),
            unread: AtomicBool::new(read.is_err()),
            state_dir,
            registry,
            checker,
            clock,
            notifier,
            account,
            restart,
            daily_work: Arc::new(Self::cleanup),
            bounds: Bounds::read(),
            gauge: Arc::new(Gauge::own()),
            logins: Arc::new(LiveLogins),
            wake: Notify::new(),
            mark: Mutex::new(Mark::default()),
            ended: watch::channel(0).0,
            work: TaskTracker::new(),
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
        let mut config = ConfigWatch::default();
        loop {
            if stop.is_cancelled() {
                return;
            }
            if self.stuck() {
                (self.restart)();
                return stop.cancelled().await;
            }
            uncounted::tick();
            self.daily().await;
            if self.stuck() {
                continue;
            }
            self.power_again();
            config.look(&self.state_dir);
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

    fn power_again(&self) {
        if !self.unread.load(Ordering::SeqCst) {
            return;
        }
        let Ok(off) = Power::of(&self.state_dir).read() else {
            return;
        };
        let _mark = self.mark();
        if self.unread.swap(false, Ordering::SeqCst) {
            self.off.store(off, Ordering::SeqCst);
            log::action(if off {
                "power state read: PR Watch stays shut down"
            } else {
                "power state read: PR Watch is on and checks again"
            });
        }
    }

    fn switched_on(&self) {
        let settings = Settings::of(&self.state_dir);
        let turned_on = self.mark().switches.look(&settings);
        if turned_on.is_empty() || self.off.load(Ordering::SeqCst) {
            return;
        }
        let (timing, minutes) = self.timing();
        if schedule::starts_on_power_on(timing.mode(minutes)) {
            for switch in turned_on {
                log::action(&format!("{switch}: checking now"));
            }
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

    async fn bounded<T>(&self, mut work: JoinHandle<T>, what: &str) -> Ran<T> {
        match tokio::time::timeout(self.bounds.limit, &mut work).await {
            Ok(Ok(done)) => Ran::Done(done),
            Ok(Err(_)) => Ran::Panicked,
            Err(_) => Ran::Stopped(self.stopped(work, what).await),
        }
    }

    async fn stopped<T>(&self, work: JoinHandle<T>, what: &str) -> String {
        let limit = self.bounds.limit.as_secs();
        if self.end(work).await {
            let said = format!("{what}: stopped after {limit} s, its limit");
            log::action(&said);
            Outcome::reported(&self.state_dir, None, &said);
            return said;
        }
        self.mark().stuck = true;
        let said = format!(
            "{what}: stopped after {limit} s, its limit; a part of it still runs, so PR Watch starts again"
        );
        log::action(&said);
        Outcome::stuck(
            &self.state_dir,
            Steps::new(&self.state_dir).running(),
            &said,
        );
        said
    }

    async fn end<T>(&self, work: JoinHandle<T>) -> bool {
        process::halt(true);
        let ended = tokio::time::timeout(self.bounds.unwind, work).await.is_ok();
        let _mark = self.mark();
        if !self.work.is_closed() {
            process::halt(false);
        }
        ended
    }

    pub fn end_running(&self) -> tokio::time::Instant {
        let mark = self.mark();
        self.work.close();
        if !mark.stuck && !self.work.is_empty() {
            process::halt(true);
            log::action("app: the running check was ended");
        }
        tokio::time::Instant::now() + self.bounds.unwind
    }

    pub async fn wait_ended(&self, by: tokio::time::Instant) {
        if self.stuck() {
            return;
        }
        if tokio::time::timeout_at(by, self.work.wait()).await.is_err() {
            self.mark().stuck = true;
            log::action("app: a part of the check still runs: it ends with the process");
        }
    }

    pub fn stuck(&self) -> bool {
        self.mark().stuck
    }

    async fn check(&self) {
        let (timing, minutes) = self.timing();
        let (round, probe_github) = {
            let mut mark = self.mark();
            if self.off.load(Ordering::SeqCst) {
                return;
            }
            let round = Round::next(timing.mode(minutes), mark.asked, mark.paused.is_some());
            mark.begun += 1;
            mark.asked = false;
            mark.running = Some(round);
            let waits_for_github = mark
                .paused
                .as_ref()
                .is_some_and(|pause| pause.place == Place::GitHub);
            (round, waits_for_github || round == Round::Look)
        };
        #[cfg(test)]
        if let Some(hook) = &self.on_begun {
            hook(self);
        }
        let (state_dir, checker) = (self.state_dir.clone(), Arc::clone(&self.checker));
        let (clock, notifier) = (Arc::clone(&self.clock), Arc::clone(&self.notifier));
        let account = Arc::clone(&self.account);
        let (gauge, logins) = (Arc::clone(&self.gauge), Arc::clone(&self.logins));
        let work = self.work.spawn_blocking(move || {
            let account = account();
            let probes = Probes {
                account: account.as_deref(),
                probe_github,
                logins: &*logins,
            };
            match round {
                Round::Look => Outcome::look(&state_dir, &*checker, &probes),
                Round::Check => {
                    Outcome::run(&state_dir, &*checker, &*clock, &*notifier, &probes, &gauge)
                }
            }
        });
        let ran = self.bounded(work, "check").await;
        let now = self.clock.now();
        if matches!(ran, Ran::Panicked) {
            Steps::new(&self.state_dir).failed("a check panicked", now);
        }
        {
            let mut mark = self.mark();
            match ran {
                Ran::Done(Outcome::Paused(place)) => {
                    mark.dropped = true;
                    self.wait_for(place, &mut mark, now);
                }
                Ran::Done(Outcome::Answers) => Self::go_on(&mut mark, now),
                Ran::Done(Outcome::Checked(Checked { said, ok, again })) => {
                    mark.dropped = false;
                    mark.asked |= again;
                    mark.last = Some((now, said, ok));
                    Self::go_on(&mut mark, now);
                }
                Ran::Panicked => {
                    mark.last = Some((now, "a check panicked".into(), false));
                }
                Ran::Stopped(said) => {
                    mark.last = Some((now, said, false));
                }
            }
            if let Some(pause) = mark.paused.as_mut() {
                if pause.tell_now(&*self.clock) {
                    log::action(&pause.place.text());
                }
            }
            mark.running = None;
            mark.last_end = Some(self.clock.begin());
            mark.tried = Some(now);
        }
        self.ended.send_modify(|ended| *ended += 1);
    }

    fn wait_for(&self, place: Place, mark: &mut Mark, now: i64) {
        if mark.paused.as_ref().is_some_and(|kept| kept.place == place) {
            return;
        }
        log::action(&format!("no network: waiting for {}", place.name()));
        mark.paused = Some(Pause::begin(now, place, &*self.clock));
        uncounted::paused(true, now);
    }

    fn go_on(mark: &mut Mark, now: i64) {
        if let Some(pause) = mark.paused.take() {
            log::action(&format!("{} answers again", pause.place.name()));
            uncounted::paused(false, now);
        }
    }

    async fn daily(&self) {
        let now = self.clock.now();
        let today = clock::day(now);
        if self.mark().daily == today || self.waits_after_failed(now) {
            return;
        }
        let (state_dir, registry) = (self.state_dir.clone(), Arc::clone(&self.registry));
        let (work, day) = (Arc::clone(&self.daily_work), today.clone());
        let work = self
            .work
            .spawn_blocking(move || work(&state_dir, &registry, &day));
        match self.bounded(work, "daily cleanup").await {
            Ran::Done(Err(why)) => {
                self.mark().daily_failed = Some(self.clock.now());
                self.told_once(&today, why);
            }
            Ran::Done(Ok(())) | Ran::Panicked | Ran::Stopped(_) => {
                let mut mark = self.mark();
                mark.daily = today;
                mark.daily_failed = None;
            }
        }
    }

    fn waits_after_failed(&self, now: i64) -> bool {
        self.mark()
            .daily_failed
            .is_some_and(|at| (0..DAILY_AGAIN_SECS).contains(&(now - at)))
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
        let ran = Daily::new(state_dir).run(registry);
        prw_errors::Occurrence::forget_old(state_dir, Settings::of(state_dir).keep_logs_days());
        ran?;
        keep::Keep::on(&conn).serve_put(DAILY, today)
    }

    pub fn ask_check(&self) -> NextCheck {
        let (timing, minutes) = self.timing();
        let mode = timing.mode(minutes);
        let mut mark = self.mark();
        if self.off.load(Ordering::SeqCst) {
            return NextCheck::AfterPowerOn(mode);
        }
        if mark.stuck {
            return NextCheck::AfterRestart(mode);
        }
        mark.asked = true;
        self.wake.notify_one();
        NextCheck::Now {
            number: mark.begun + 1,
        }
    }

    pub async fn check_now(&self) -> Value {
        let mut ended = self.ended.subscribe();
        let number = match self.ask_check() {
            NextCheck::Now { number } => number,
            NextCheck::AfterPowerOn(_) => return Self::answer(false, "shut down: Power on first"),
            NextCheck::AfterRestart(_) => return Self::answer(false, "PR Watch starts again now"),
        };
        match tokio::time::timeout(self.bounds.answer, ended.wait_for(|count| *count >= number))
            .await
        {
            Err(_) => return Self::answer(true, "Check still running: its result shows in Recent"),
            Ok(Err(_)) => return Self::answer(false, "PR Watch is stopping"),
            Ok(Ok(_)) => {}
        }
        let mark = self.mark();
        if let Some(pause) = &mark.paused {
            return Self::answer(false, &pause.place.cant_reach());
        }
        let (said, ok) = mark
            .last
            .as_ref()
            .map_or((String::new(), false), |(_, said, ok)| (said.clone(), *ok));
        Self::answer(ok, &said)
    }

    pub async fn act(&self, button: LoopButton) -> Value {
        match button {
            LoopButton::Run => self.check_now().await,
            LoopButton::Shutdown => {
                {
                    let mut mark = self.mark();
                    self.unread.store(false, Ordering::SeqCst);
                    self.off.store(true, Ordering::SeqCst);
                    mark.asked = false;
                }
                self.kept(
                    false,
                    "shut down",
                    "PR Watch checks again after its next start",
                )
            }
            LoopButton::Reopen if self.off.load(Ordering::SeqCst) => {
                Self::answer(true, "stays shut down: Power on starts it")
            }
            LoopButton::PowerOn | LoopButton::Reopen => self.power_on(),
            LoopButton::Status => Self::answer(true, "status"),
        }
    }

    fn power_on(&self) -> Value {
        {
            let _mark = self.mark();
            self.unread.store(false, Ordering::SeqCst);
            self.off.store(false, Ordering::SeqCst);
        }
        let (timing, minutes) = self.timing();
        if schedule::starts_on_power_on(timing.mode(minutes)) {
            self.mark().asked = true;
        }
        self.wake.notify_one();
        self.kept(
            true,
            "powered on",
            "PR Watch is shut down again after its next start",
        )
    }

    fn kept(&self, on: bool, said: &str, next: &str) -> Value {
        let power = Power::of(&self.state_dir);
        match power.set(on) {
            Err(why) if power.read().map_or(true, |off| off == on) => Self::answer(
                false,
                &format!("{said}, but not saved ({}): {next}", why.line),
            ),
            _ => Self::answer(true, said),
        }
    }

    fn answer(ok: bool, message: &str) -> Value {
        json!({"ok": ok, "message": message})
    }

    pub fn status(&self) -> prw_answers::watcher::WatcherState {
        let (timing, minutes) = self.timing();
        let mark = self.mark();
        let facts = Facts {
            off: self.off.load(Ordering::SeqCst),
            checking: mark.running == Some(Round::Check),
            paused: mark
                .paused
                .as_ref()
                .and_then(|pause| pause.seen(&*self.clock)),
            tried: mark.tried,
            last: mark.last.clone(),
            checks: *self.ended.borrow(),
        };
        let mut status = facts.watcher(&self.state_dir, &timing, minutes, self.clock.now());
        if mark.dropped {
            status.last_finished = mark
                .last
                .as_ref()
                .filter(|(_, _, ok)| *ok)
                .map(|(at, _, _)| *at);
        }
        status
    }
}

#[cfg(test)]
#[path = "tests/watcher.rs"]
mod tests;
