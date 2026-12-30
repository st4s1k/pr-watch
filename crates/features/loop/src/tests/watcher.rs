use num_traits::ToPrimitive;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use prw_core::notifier::MockNotifier;
use prw_pr::check::{JiraStep, Progress, Report};
use prw_pr::engine::{Answer, Waits};
use prw_store::testhelp::TestDb;
use prw_types::clock::{self, FixedClock};
use prw_types::clocks::Sleeping;
use prw_types::failure::{refused, Failure};

use super::*;
use crate::logins::MockLogins;
use prw_types::fresh_dir;

const OUTSIDE: &str = "2026-11-02T22:00:00Z";

struct NoCheck;

impl Check for NoCheck {
    fn check(&self, _progress: &mut dyn FnMut(Progress)) -> Result<Report, Failure> {
        Err(refused("no check in this test"))
    }

    fn offline(&self) {}
}

struct Stepped {
    from: i64,
    origin: Instant,
    slept: Arc<AtomicU64>,
}

impl Stepped {
    fn at(at: &str) -> Stepped {
        Stepped {
            from: clock::parse(at).unwrap(),
            origin: clock::begin(),
            slept: Arc::default(),
        }
    }

    fn slept(&self) -> u64 {
        self.slept.load(Ordering::SeqCst)
    }
}

impl Clock for Stepped {
    fn now(&self) -> i64 {
        self.from + i64::try_from(self.slept()).unwrap()
    }

    fn begin(&self) -> Instant {
        self.origin + Duration::from_secs(self.slept())
    }

    fn elapsed(&self, since: Instant) -> f64 {
        self.begin().duration_since(since).as_secs_f64()
    }

    fn sleep(&self, secs: f64) -> Sleeping {
        let slept = Arc::clone(&self.slept);
        Box::pin(async move {
            tokio::task::yield_now().await;
            slept.fetch_add(secs.to_u64().unwrap_or_default(), Ordering::SeqCst);
        })
    }
}

struct TwoChecks {
    clock: Arc<Stepped>,
    after: Mutex<Vec<u64>>,
    stop: CancellationToken,
}

impl Check for TwoChecks {
    fn check(&self, _progress: &mut dyn FnMut(Progress)) -> Result<Report, Failure> {
        let mut after = self.after.lock().unwrap();
        after.push(self.clock.slept());
        if after.len() == 2 {
            self.stop.cancel();
        }
        Ok(report_of(Vec::new()))
    }

    fn offline(&self) {}
}

fn hourly_after_hours(name: &str) -> PathBuf {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let dir = std::env::temp_dir().join(format!("prw-watcher-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("config.json"),
        r#"{"check_interval": 60, "after_hours_interval": 3600, "auto_review": {"on": false},
            "working_hours": {"on": true, "from": "08:00", "to": "19:00"}}"#,
    )
    .unwrap();
    dir
}

fn watcher(dir: &Path, checker: Arc<dyn Check>, clock: Arc<dyn Clock>) -> Arc<Watcher> {
    restarting(dir, checker, clock, Arc::new(|| {}))
}

fn restarting(
    dir: &Path,
    checker: Arc<dyn Check>,
    clock: Arc<dyn Clock>,
    restart: Restart,
) -> Arc<Watcher> {
    signed_in(Watcher::with_parts(
        StateDir::new(dir),
        Arc::new(Registry::default()),
        checker,
        clock,
        untold(),
        Arc::new(|| None),
        restart,
    ))
}

fn untold() -> Arc<MockNotifier> {
    Arc::new(MockNotifier::new())
}

fn signed_in(watcher: Arc<Watcher>) -> Arc<Watcher> {
    claude_gone_when(watcher, Arc::default())
}

fn claude_gone_when(mut watcher: Arc<Watcher>, gone: Arc<AtomicBool>) -> Arc<Watcher> {
    let mut logins = MockLogins::new();
    logins.expect_look_again_at_misses().return_const(());
    logins
        .expect_claude_gone()
        .returning(move |_| gone.load(Ordering::SeqCst));
    logins.expect_claude_end().return_const(None);
    Arc::get_mut(&mut watcher).unwrap().logins = Arc::new(logins);
    watcher
}

fn status_at(dir: &Path, at: &str) -> Value {
    let clock = FixedClock(clock::parse(at).unwrap());
    watcher(dir, Arc::new(NoCheck), Arc::new(clock))
        .status()
        .json()
}

#[test]
fn the_status_says_after_hours_from_the_clock() {
    let dir = hourly_after_hours("status");

    let night = status_at(&dir, OUTSIDE);
    assert_eq!(night["afterHours"]["every"], 3600);
    assert_eq!(night["afterHours"]["from"], "08:00");
    let day = status_at(&dir, "2026-11-02T10:00:00Z");
    assert_eq!(day["interval"], 60);
    assert!(day["afterHours"].is_null(), "{day}");

    std::fs::remove_dir_all(&dir).unwrap();
}

fn manual_at_night(name: &str, interval: u64, after_hours: u64) -> PathBuf {
    let dir = hourly_after_hours(name);
    std::fs::write(
        dir.join("config.json"),
        format!(
            r#"{{"check_interval": {interval}, "after_hours_interval": {after_hours}, "auto_review": {{"on": false}},
                "working_hours": {{"on": true, "from": "08:00", "to": "19:00"}}}}"#
        ),
    )
    .unwrap();
    dir
}

#[test]
fn manual_after_hours_says_manual_with_no_next_check() {
    let dir = manual_at_night("manual-night", 60, 0);

    let night = status_at(&dir, OUTSIDE);
    assert_eq!(night["manual"], true, "{night}");
    assert!(night["afterHours"]["next"].is_null(), "{night}");
    assert_eq!(night["afterHours"]["every"], 0);
    assert_eq!(night["afterHours"]["from"], "08:00");
    assert_eq!(night["interval"], 60);
    let day = status_at(&dir, "2026-11-02T10:00:00Z");
    assert_eq!(day["manual"], false, "{day}");
    assert!(day["afterHours"].is_null(), "{day}");

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn manual_by_day_is_manual_in_the_hours() {
    let dir = manual_at_night("manual-day", 0, 3600);

    assert_eq!(status_at(&dir, "2026-11-02T10:00:00Z")["manual"], true);

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_hourly_night_after_a_manual_day_says_after_hours() {
    let dir = manual_at_night("manual-day-hourly-night", 0, 3600);

    let night = status_at(&dir, OUTSIDE);
    assert_eq!(night["manual"], false, "{night}");
    assert_eq!(night["afterHours"]["every"], 3600, "{night}");
    assert!(night["afterHours"]["next"].is_string(), "{night}");
    assert_eq!(night["afterHours"]["from"], "08:00");

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_hourly_night_is_not_manual() {
    let dir = hourly_after_hours("not-manual");

    let night = status_at(&dir, OUTSIDE);
    assert_eq!(night["manual"], false, "{night}");
    assert!(night["afterHours"]["next"].is_string(), "{night}");

    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn after_hours_the_next_check_comes_an_hour_later_on_the_clock() {
    let dir = hourly_after_hours("wait");
    let clock = Arc::new(Stepped::at(OUTSIDE));
    let stop = CancellationToken::new();
    let checks = Arc::new(TwoChecks {
        clock: Arc::clone(&clock),
        after: Mutex::default(),
        stop: stop.clone(),
    });
    let watcher = watcher(&dir, Arc::<TwoChecks>::clone(&checks), clock);
    watcher.mark().daily = clock::day(clock::parse(OUTSIDE).unwrap());

    let _ = tokio::time::timeout(Duration::from_secs(30), watcher.run(stop)).await;
    assert_eq!(*checks.after.lock().unwrap(), [0, 3600]);

    std::fs::remove_dir_all(&dir).unwrap();
}

fn report_of(prs: Vec<(Answer, String)>) -> Report {
    Report {
        repos: 0,
        calls: 0,
        names: 0,
        read: Vec::new(),
        unread: Vec::new(),
        seen: HashSet::new(),
        failed: Vec::new(),
        slow: Vec::new(),
        stuck: Vec::new(),
        worked: Vec::new(),
        prs,
        found: Vec::new(),
        before: std::collections::HashMap::new(),
        jira: JiraStep::skipped(""),
        slack: JiraStep::skipped("off"),
        main: Vec::new(),
        gone_servers: Vec::new(),
    }
}

#[tokio::test]
async fn watcher_reads_account_fresh_on_each_check() {
    use prw_core::githost::MockGitHost;

    struct OfflineCheck {
        checks: AtomicU64,
        offlines: AtomicU64,
        offline: AtomicBool,
    }

    impl Check for OfflineCheck {
        fn check(&self, _progress: &mut dyn FnMut(Progress)) -> Result<Report, Failure> {
            self.checks.fetch_add(1, Ordering::SeqCst);
            let mut report = report_of(Vec::new());
            if self.offline.load(Ordering::SeqCst) {
                report.gone_servers = vec!["github.com".into()];
            }
            Ok(report)
        }

        fn offline(&self) {
            self.offlines.fetch_add(1, Ordering::SeqCst);
        }
    }

    let dir = fresh_dir("prw-watcher-account");
    std::fs::write(
        dir.join("config.json"),
        r#"{"github_host": "github.com", "auto_review": {"on": false}, "repos": [{"repo": "acme/orders"}]}"#,
    )
    .unwrap();
    let checker = Arc::new(OfflineCheck {
        checks: AtomicU64::new(0),
        offlines: AtomicU64::new(0),
        offline: AtomicBool::new(false),
    });
    let installed = Arc::new(AtomicBool::new(false));
    let installed_in = Arc::clone(&installed);
    let watcher = signed_in(Watcher::with_parts(
        StateDir::new(&dir),
        Arc::new(Registry::default()),
        Arc::<OfflineCheck>::clone(&checker),
        Arc::new(FixedClock(clock::parse(OUTSIDE).unwrap())),
        untold(),
        Arc::new(move || {
            if !installed_in.load(Ordering::SeqCst) {
                return None;
            }
            let mut account = MockGitHost::new();
            account
                .expect_unreachable()
                .returning(|host| host == "github.com");
            Some(Arc::new(account) as Arc<dyn GitHost>)
        }),
        Arc::new(|| {}),
    ));

    watcher.check().await;
    assert_eq!(checker.checks.load(Ordering::SeqCst), 1);
    assert_eq!(checker.offlines.load(Ordering::SeqCst), 0);
    assert!(watcher.mark().paused.is_none());

    installed.store(true, Ordering::SeqCst);
    checker.offline.store(true, Ordering::SeqCst);
    watcher.check().await;
    assert_eq!(checker.checks.load(Ordering::SeqCst), 2);
    assert_eq!(checker.offlines.load(Ordering::SeqCst), 1);
    assert_eq!(
        watcher.mark().paused.as_ref().map(|pause| pause.place),
        Some(crate::net::Place::GitHub)
    );

    watcher.check().await;
    assert_eq!(checker.checks.load(Ordering::SeqCst), 2);
    assert_eq!(checker.offlines.load(Ordering::SeqCst), 2);

    std::fs::remove_dir_all(&dir).unwrap();
}

struct Sighting(bool);

impl Check for Sighting {
    fn check(&self, _progress: &mut dyn FnMut(Progress)) -> Result<Report, Failure> {
        let mut answer = Answer::new("acme/orders#1", "InReview");
        if self.0 {
            answer.waits = Waits::SecondCheck;
        }
        Ok(report_of(vec![(answer, String::new())]))
    }

    fn offline(&self) {}
}

async fn due_after_a_check(name: &str, first_sighting: bool) -> bool {
    let dir = hourly_after_hours(name);
    let clock = Arc::new(FixedClock(clock::parse(OUTSIDE).unwrap()));
    let watcher = watcher(&dir, Arc::new(Sighting(first_sighting)), clock);
    watcher.check().await;
    let due = watcher.due();
    std::fs::remove_dir_all(&dir).unwrap();
    due
}

#[tokio::test]
async fn a_first_sighting_makes_the_next_check_due_at_once() {
    assert!(due_after_a_check("sighting", true).await);
}

#[tokio::test]
async fn a_check_with_no_first_sighting_waits_the_interval() {
    assert!(!due_after_a_check("no-sighting", false).await);
}

fn manual(name: &str) -> PathBuf {
    let dir = fresh_dir(&format!("prw-watcher-{name}"));
    std::fs::write(
        dir.join("config.json"),
        r#"{"check_interval": 0, "auto_review": {"on": false}}"#,
    )
    .unwrap();
    dir
}

#[tokio::test]
async fn a_press_right_after_a_check_began_gets_a_check_that_began_after_it() {
    let dir = manual("press-after-begun");
    let clock = Arc::new(FixedClock(clock::parse(OUTSIDE).unwrap()));
    let mut watcher = watcher(&dir, Arc::new(Sighting(false)), clock);
    let target = Arc::new(AtomicU64::new(0));
    let pressed = Arc::clone(&target);
    Arc::get_mut(&mut watcher).unwrap().on_begun = Some(Box::new(move |watcher: &Watcher| {
        if pressed.load(Ordering::SeqCst) == 0 {
            let NextCheck::Now { number } = watcher.ask_check() else {
                panic!("the press asked for no check");
            };
            pressed.store(number, Ordering::SeqCst);
        }
    }));

    watcher.check().await;
    assert!(watcher.due(), "the press is lost");
    watcher.check().await;

    assert_eq!(target.load(Ordering::SeqCst), 2);
    assert_eq!(*watcher.ended.borrow(), 2);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_press_before_a_check_began_is_answered_by_that_check() {
    let dir = manual("press-before-begun");
    let clock = Arc::new(FixedClock(clock::parse(OUTSIDE).unwrap()));
    let watcher = watcher(&dir, Arc::new(Sighting(false)), clock);

    let target = watcher.ask_check();
    assert!(watcher.due());
    watcher.check().await;

    assert_eq!(target, NextCheck::Now { number: 1 });
    assert_eq!(*watcher.ended.borrow(), 1);
    assert!(!watcher.due(), "a second check for one press");
    std::fs::remove_dir_all(&dir).unwrap();
}

struct Tries {
    count: Arc<AtomicU64>,
    fails: Arc<AtomicU64>,
}

impl Tries {
    fn on(watcher: &mut Arc<Watcher>, fails: u64, panics: bool) -> Tries {
        let tries = Tries {
            count: Arc::default(),
            fails: Arc::new(AtomicU64::new(fails)),
        };
        let (count, left) = (Arc::clone(&tries.count), Arc::clone(&tries.fails));
        Arc::get_mut(watcher).unwrap().daily_work = Arc::new(move |_, _, _| {
            count.fetch_add(1, Ordering::SeqCst);
            assert!(!panics, "the cleanup broke");
            if left.load(Ordering::SeqCst) == 0 {
                return Ok(());
            }
            left.fetch_sub(1, Ordering::SeqCst);
            Err(refused("the store is locked"))
        });
        tries
    }

    fn count(&self) -> u64 {
        self.count.load(Ordering::SeqCst)
    }
}

fn told(dir: &Path) -> usize {
    std::fs::read_to_string(StateDir::new(dir).log(prw_core::log::ACTIONS))
        .unwrap_or_default()
        .lines()
        .filter(|line| line.contains("daily run"))
        .count()
}

#[tokio::test]
async fn a_failed_daily_cleanup_is_tried_again_after_ten_minutes_and_told_once_a_day() {
    let dir = manual("daily-again");
    prw_core::log::Logs::new(&StateDir::new(&dir)).init();
    let clock = Arc::new(Stepped::at(OUTSIDE));
    let mut watcher = watcher(&dir, Arc::new(NoCheck), Arc::<Stepped>::clone(&clock));
    let tries = Tries::on(&mut watcher, 2, false);
    let today = clock::day(clock.now());

    watcher.daily().await;
    watcher.daily().await;
    assert_eq!(tries.count(), 1, "tried again at the next tick");
    clock.sleep(599.0).await;
    watcher.daily().await;
    assert_eq!(tries.count(), 1, "tried again before ten minutes");
    clock.sleep(1.0).await;
    watcher.daily().await;
    assert_eq!(tries.count(), 2, "not tried again after ten minutes");
    assert_ne!(watcher.mark().daily, today);
    clock.sleep(600.0).await;
    watcher.daily().await;
    assert_eq!(tries.count(), 3);
    assert_eq!(watcher.mark().daily, today);
    watcher.daily().await;
    assert_eq!(tries.count(), 3);
    assert_eq!(told(&dir), 1, "told at each try");

    tries.fails.store(1, Ordering::SeqCst);
    clock.sleep(86_400.0).await;
    watcher.daily().await;
    assert_eq!(tries.count(), 4);
    assert_eq!(told(&dir), 2, "not told again the next day");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_cleanup_that_failed_before_midnight_waits_its_ten_minutes_into_the_new_day() {
    let dir = manual("daily-midnight");
    let clock = Arc::new(Stepped::at("2026-11-02T23:55:00Z"));
    let mut watcher = watcher(&dir, Arc::new(NoCheck), Arc::<Stepped>::clone(&clock));
    let tries = Tries::on(&mut watcher, 1, false);

    watcher.daily().await;
    clock.sleep(300.0).await;
    watcher.daily().await;
    assert_eq!(tries.count(), 1, "tried again at midnight");
    clock.sleep(300.0).await;
    watcher.daily().await;
    assert_eq!(tries.count(), 2, "not tried again ten minutes after");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_daily_cleanup_that_panics_is_tried_once_that_day() {
    let dir = manual("daily-panic");
    let clock = Arc::new(FixedClock(clock::parse(OUTSIDE).unwrap()));
    let mut watcher = watcher(&dir, Arc::new(NoCheck), clock);
    let tries = Tries::on(&mut watcher, 0, true);

    watcher.daily().await;
    watcher.daily().await;

    assert_eq!(tries.count(), 1);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_log_that_fails_does_not_keep_the_old_error_history() {
    let dir = manual("daily-bad-log");
    let state = StateDir::new(&dir);
    std::fs::create_dir_all(state.log("x").join("inside")).unwrap();
    let conn = store::open(&state.db()).unwrap();
    conn.write(|tx| {
        tx.exec(
            "INSERT INTO error_history (at, error_id, source, severity, message) VALUES (0, 'e', 's', 'warning', 'old')",
            [],
        )
    })
    .unwrap();

    let ran = Watcher::cleanup(&state, &Registry::default(), "2026-11-02");

    assert!(ran.is_err());
    let history = prw_errors::Occurrence::history(&conn, 0, 10).unwrap();
    assert!(history.iter().all(|one| one.message != "old"));
    drop(conn);
    std::fs::remove_dir_all(&dir).unwrap();
}

struct Held {
    calls: AtomicU64,
    live: AtomicU64,
    most: AtomicU64,
    entered: tokio::sync::mpsc::Sender<()>,
    release: Mutex<std::sync::mpsc::Receiver<()>>,
}

impl Held {
    fn new() -> (
        Arc<Held>,
        std::sync::mpsc::SyncSender<()>,
        tokio::sync::mpsc::Receiver<()>,
    ) {
        let (release, held) = std::sync::mpsc::sync_channel(1);
        let (entered, entering) = tokio::sync::mpsc::channel(8);
        let checker = Arc::new(Held {
            calls: AtomicU64::new(0),
            live: AtomicU64::new(0),
            most: AtomicU64::new(0),
            entered,
            release: Mutex::new(held),
        });
        (checker, release, entering)
    }
}

impl Check for Held {
    fn check(&self, _progress: &mut dyn FnMut(Progress)) -> Result<Report, Failure> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let live = self.live.fetch_add(1, Ordering::SeqCst) + 1;
        self.most.fetch_max(live, Ordering::SeqCst);
        let _ = self.entered.try_send(());
        let _ = self.release.lock().unwrap().recv();
        self.live.fetch_sub(1, Ordering::SeqCst);
        Ok(report_of(Vec::new()))
    }

    fn offline(&self) {}
}

struct Halting(AtomicU64);

impl Check for Halting {
    fn check(&self, _progress: &mut dyn FnMut(Progress)) -> Result<Report, Failure> {
        self.0.fetch_add(1, Ordering::SeqCst);
        while !process::is_halted() {
            std::thread::yield_now();
        }
        Err(refused("ended on the halt"))
    }

    fn offline(&self) {}
}

fn every_minute(name: &str) -> PathBuf {
    let dir = manual(name);
    std::fs::write(
        dir.join("config.json"),
        r#"{"check_interval": 60, "auto_review": {"on": false}}"#,
    )
    .unwrap();
    dir
}

fn bounded(watcher: &mut Arc<Watcher>, unwind: Duration) {
    let watcher = Arc::get_mut(watcher).unwrap();
    watcher.bounds = Bounds {
        limit: Duration::ZERO,
        unwind,
        answer: Duration::from_secs(30),
    };
    watcher.mark().daily = clock::day(watcher.clock.now());
}

fn counted() -> (Restart, tokio::sync::mpsc::Receiver<()>) {
    let (asked, restarts) = tokio::sync::mpsc::channel(8);
    let restart: Restart = Arc::new(move || {
        let _ = asked.try_send(());
    });
    (restart, restarts)
}

async fn within<T>(work: impl std::future::Future<Output = T>) -> T {
    tokio::time::timeout(Duration::from_secs(30), work)
        .await
        .expect("it never came")
}

fn records(dir: &Path) -> Vec<prw_errors::Record> {
    let conn = store::open(&StateDir::new(dir).db()).unwrap();
    prw_errors::Record::list(&conn, false).unwrap()
}

const STUCK: &str =
    "check: stopped after 0 s, its limit; a part of it still runs, so PR Watch starts again";

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stopped_check_that_still_runs_starts_no_more_rounds_and_asks_for_a_restart() {
    let dir = every_minute("stuck-restart");
    let (held, release, mut entered) = Held::new();
    let (restart, mut restarts) = counted();
    let clock = Arc::new(FixedClock(clock::parse(OUTSIDE).unwrap()));
    let mut watcher = restarting(&dir, Arc::<Held>::clone(&held), clock, restart);
    bounded(&mut watcher, Duration::ZERO);
    let stop = CancellationToken::new();
    let run = tokio::spawn(Arc::clone(&watcher).run(stop.clone()));

    within(entered.recv()).await;
    within(watcher.ended.subscribe().wait_for(|ended| *ended >= 1))
        .await
        .unwrap();
    let pressed = watcher.check_now().await;
    assert_eq!(watcher.mark().begun, 1, "a round beside the stopped one");
    within(restarts.recv()).await;
    stop.cancel();
    within(run).await.unwrap();

    assert_eq!(pressed["ok"], false, "{pressed}");
    assert!(restarts.try_recv().is_err(), "a second restart");
    assert_eq!(held.calls.load(Ordering::SeqCst), 1);
    assert_eq!(held.most.load(Ordering::SeqCst), 1);
    drop(release);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stopped_check_that_ends_on_the_halt_restarts_nothing_and_the_next_check_runs() {
    let dir = every_minute("stuck-ended");
    let checker = Arc::new(Halting(AtomicU64::new(0)));
    let (restart, mut restarts) = counted();
    let clock = Arc::new(FixedClock(clock::parse(OUTSIDE).unwrap()));
    let mut watcher = restarting(&dir, Arc::<Halting>::clone(&checker), clock, restart);
    bounded(&mut watcher, Duration::from_secs(30));
    let stop = CancellationToken::new();
    let run = tokio::spawn(Arc::clone(&watcher).run(stop.clone()));

    within(watcher.ended.subscribe().wait_for(|ended| *ended >= 1))
        .await
        .unwrap();
    let pressed = watcher.check_now().await;
    stop.cancel();
    within(run).await.unwrap();

    assert_eq!(
        pressed["message"], "check: stopped after 0 s, its limit",
        "the press got no check of its own"
    );
    assert!(restarts.try_recv().is_err(), "a restart");
    assert_eq!(watcher.mark().begun, 2);
    assert_eq!(checker.0.load(Ordering::SeqCst), 2);
    let said: Vec<_> = records(&dir)
        .into_iter()
        .map(|record| (record.source, record.message))
        .collect();
    assert_eq!(
        said,
        [(
            "watcher".to_string(),
            "check: stopped after 0 s, its limit".to_string()
        )]
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stopped_check_that_still_runs_is_said_once_and_a_press_after_it_is_answered_at_once() {
    let dir = every_minute("stuck-said");
    let (held, release, _entered) = Held::new();
    let clock = Arc::new(FixedClock(clock::parse(OUTSIDE).unwrap()));
    let mut watcher = watcher(&dir, held, clock);
    bounded(&mut watcher, Duration::ZERO);

    watcher.check().await;
    let pressed = within(watcher.check_now()).await;

    assert_eq!(
        pressed,
        json!({"ok": false, "message": "PR Watch starts again now"})
    );
    assert_eq!(
        watcher.ask_check().when(),
        "once PR Watch has started again"
    );
    let said: Vec<_> = records(&dir)
        .into_iter()
        .map(|record| record.message)
        .collect();
    assert_eq!(said, [STUCK]);
    drop(release);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_press_in_manual_that_starts_no_check_names_your_next_check_now() {
    let dir = manual("ask-manual");
    let clock = Arc::new(FixedClock(clock::parse(OUTSIDE).unwrap()));
    let watcher = watcher(&dir, Arc::new(Sighting(false)), clock);

    watcher.mark().stuck = true;
    assert_eq!(
        watcher.ask_check().when(),
        "at your next Check now, once PR Watch has started again"
    );
    watcher.off.store(true, Ordering::SeqCst);
    assert_eq!(
        watcher.ask_check().when(),
        "at your next Check now, after Power on"
    );
    assert!(!watcher.due());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_daily_cleanup_that_still_runs_after_its_stop_asks_for_a_restart_and_no_check() {
    let dir = every_minute("stuck-daily");
    let (held, release, _entered) = Held::new();
    let (restart, mut restarts) = counted();
    let clock = Arc::new(FixedClock(clock::parse(OUTSIDE).unwrap()));
    let mut watcher = restarting(&dir, Arc::<Held>::clone(&held), clock, restart);
    bounded(&mut watcher, Duration::ZERO);
    watcher.mark().daily.clear();
    let (let_go, holding) = std::sync::mpsc::sync_channel::<()>(1);
    let holding = Mutex::new(holding);
    Arc::get_mut(&mut watcher).unwrap().daily_work = Arc::new(move |_, _, _| {
        let _ = holding.lock().unwrap().recv();
        Ok(())
    });
    let stop = CancellationToken::new();
    let run = tokio::spawn(Arc::clone(&watcher).run(stop.clone()));

    within(restarts.recv()).await;
    stop.cancel();
    within(run).await.unwrap();

    assert_eq!(held.calls.load(Ordering::SeqCst), 0);
    let said: Vec<_> = records(&dir)
        .into_iter()
        .map(|record| record.message)
        .collect();
    assert_eq!(
        said,
        ["daily cleanup: stopped after 0 s, its limit; a part of it still runs, so PR Watch starts again"]
    );
    drop((let_go, release));
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_check_that_enters_after_shutdown_starts_nothing() {
    let dir = every_minute("shutdown-race");
    let clock = Arc::new(FixedClock(clock::parse(OUTSIDE).unwrap()));
    let watcher = watcher(&dir, Arc::new(Sighting(false)), clock);

    let down = watcher.act(LoopButton::Shutdown).await;
    assert_eq!(down["ok"], true, "{down}");
    watcher.check().await;

    assert_eq!(watcher.mark().begun, 0, "a check ran while shut down");
    assert_eq!(*watcher.ended.borrow(), 0);
    std::fs::remove_dir_all(&dir).unwrap();
}

fn break_db(dir: &Path) {
    for name in ["pr-watch.db", "pr-watch.db-wal", "pr-watch.db-shm"] {
        let _ = std::fs::remove_file(dir.join(name));
    }
    std::fs::create_dir_all(dir.join("pr-watch.db")).unwrap();
}

fn refuse_writes(dir: &Path) {
    let db = dir.join("pr-watch.db");
    TestDb::refuse_inserts(&db, "serve", "disk says no").unwrap();
    TestDb::refuse_updates(&db, "serve", "disk says no").unwrap();
}

#[tokio::test]
async fn shutdown_and_power_on_that_save_answer_their_words() {
    let dir = every_minute("power-saved");
    let clock = Arc::new(FixedClock(clock::parse(OUTSIDE).unwrap()));
    let watcher = watcher(&dir, Arc::new(Sighting(false)), clock);

    let down = watcher.act(LoopButton::Shutdown).await;
    assert_eq!(down, json!({"ok": true, "message": "shut down"}));
    let up = watcher.act(LoopButton::PowerOn).await;
    assert_eq!(up, json!({"ok": true, "message": "powered on"}));

    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_shutdown_that_cannot_be_saved_stops_the_checks_and_says_it_comes_back() {
    let dir = every_minute("shutdown-unsaved");
    let clock = Arc::new(FixedClock(clock::parse(OUTSIDE).unwrap()));
    let watcher = watcher(&dir, Arc::new(Sighting(false)), clock);
    break_db(&dir);

    let down = watcher.act(LoopButton::Shutdown).await;
    assert_eq!(down["ok"], false, "{down}");
    let said = down["message"].as_str().unwrap();
    assert!(said.starts_with("shut down, but not saved ("), "{said}");
    assert!(
        said.ends_with("PR Watch checks again after its next start"),
        "{said}"
    );
    assert_eq!(watcher.status().json()["power"], "shut down");
    watcher.check().await;
    assert_eq!(watcher.mark().begun, 0, "a check ran while shut down");

    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_power_on_that_cannot_be_saved_runs_and_says_it_shuts_down_again() {
    let dir = every_minute("power-on-unsaved");
    let clock = Arc::new(FixedClock(clock::parse(OUTSIDE).unwrap()));
    let watcher = watcher(&dir, Arc::new(Sighting(false)), clock);
    let down = watcher.act(LoopButton::Shutdown).await;
    assert_eq!(down["ok"], true, "{down}");
    refuse_writes(&dir);

    let up = watcher.act(LoopButton::PowerOn).await;
    assert_eq!(up["ok"], false, "{up}");
    let said = up["message"].as_str().unwrap();
    assert!(said.starts_with("powered on, but not saved ("), "{said}");
    assert!(
        said.ends_with("PR Watch is shut down again after its next start"),
        "{said}"
    );
    assert_eq!(watcher.status().json()["power"], "on");

    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_reopen_while_on_that_cannot_be_saved_says_powered_on_as_the_choice_is_on() {
    let dir = every_minute("reopen-unsaved");
    let clock = Arc::new(FixedClock(clock::parse(OUTSIDE).unwrap()));
    let watcher = watcher(&dir, Arc::new(Sighting(false)), clock);
    let down = watcher.act(LoopButton::Shutdown).await;
    assert_eq!(down["ok"], true, "{down}");
    let up = watcher.act(LoopButton::PowerOn).await;
    assert_eq!(up["ok"], true, "{up}");
    refuse_writes(&dir);

    let reopened = watcher.act(LoopButton::Reopen).await;
    assert_eq!(reopened, json!({"ok": true, "message": "powered on"}));
    assert_eq!(watcher.status().json()["power"], "on");

    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_power_on_with_an_unreadable_database_warns_as_the_next_start_is_shut_down() {
    let dir = every_minute("power-on-unreadable");
    let clock = Arc::new(FixedClock(clock::parse(OUTSIDE).unwrap()));
    let watcher = watcher(&dir, Arc::new(Sighting(false)), clock);
    let down = watcher.act(LoopButton::Shutdown).await;
    assert_eq!(down["ok"], true, "{down}");
    break_db(&dir);

    let up = watcher.act(LoopButton::PowerOn).await;
    assert_eq!(up["ok"], false, "{up}");
    let said = up["message"].as_str().unwrap();
    assert!(said.starts_with("powered on, but not saved ("), "{said}");
    assert!(
        said.ends_with("PR Watch is shut down again after its next start"),
        "{said}"
    );
    assert_eq!(watcher.status().json()["power"], "on");

    std::fs::remove_dir_all(&dir).unwrap();
}

fn unreadable_power(name: &str, saved: Option<bool>) -> PathBuf {
    let dir = every_minute(name);
    let state_dir = StateDir::new(&dir);
    match saved {
        Some(on) => Power::of(&state_dir).set(on).unwrap(),
        None => drop(store::open(&state_dir.db()).unwrap()),
    }
    TestDb::rename_table(&state_dir.db(), "serve", "serve_gone").unwrap();
    dir
}

fn readable_again(dir: &Path) {
    TestDb::rename_table(&dir.join("pr-watch.db"), "serve_gone", "serve").unwrap();
}

#[tokio::test]
async fn a_start_that_cannot_read_the_power_state_stays_shut_down() {
    let dir = unreadable_power("power-unread-start", None);
    let clock = Arc::new(FixedClock(clock::parse(OUTSIDE).unwrap()));
    let watcher = watcher(&dir, Arc::new(Sighting(false)), clock);

    assert_eq!(watcher.status().json()["power"], "shut down");
    watcher.check().await;
    assert_eq!(watcher.mark().begun, 0, "a check ran with the power unread");

    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_shut_down_read_late_keeps_it_shut_down() {
    let dir = unreadable_power("power-unread-off", Some(false));
    let clock = Arc::new(FixedClock(clock::parse(OUTSIDE).unwrap()));
    let watcher = watcher(&dir, Arc::new(Sighting(false)), clock);
    readable_again(&dir);

    watcher.power_again();
    assert_eq!(watcher.status().json()["power"], "shut down");
    watcher.check().await;
    assert_eq!(watcher.mark().begun, 0, "a check ran while shut down");

    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn an_on_read_late_starts_the_checks_by_itself() {
    for (name, saved) in [("power-unread-none", None), ("power-unread-on", Some(true))] {
        let dir = unreadable_power(name, saved);
        let clock = Arc::new(FixedClock(clock::parse(OUTSIDE).unwrap()));
        let watcher = watcher(&dir, Arc::new(Sighting(false)), clock);
        readable_again(&dir);

        watcher.power_again();
        assert_eq!(watcher.status().json()["power"], "on", "{name}");
        watcher.check().await;
        assert_eq!(watcher.mark().begun, 1, "{name}: no check began");

        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[tokio::test]
async fn a_read_after_power_on_never_shuts_it_down_again() {
    let dir = unreadable_power("power-unread-pressed", Some(false));
    let clock = Arc::new(FixedClock(clock::parse(OUTSIDE).unwrap()));
    let watcher = watcher(&dir, Arc::new(Sighting(false)), clock);

    let _ = watcher.act(LoopButton::PowerOn).await;
    assert_eq!(watcher.status().json()["power"], "on");
    readable_again(&dir);
    watcher.power_again();
    assert_eq!(watcher.status().json()["power"], "on");

    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn partial_gone_does_not_pause_and_both_gone_resumes_when_one_answers() {
    use prw_core::githost::MockGitHost;

    struct ScriptedGone {
        checks: AtomicU64,
        offlines: AtomicU64,
        gone: Mutex<Vec<String>>,
    }

    impl Check for ScriptedGone {
        fn check(&self, _progress: &mut dyn FnMut(Progress)) -> Result<Report, Failure> {
            self.checks.fetch_add(1, Ordering::SeqCst);
            let mut report = report_of(Vec::new());
            report.gone_servers = self.gone.lock().unwrap().clone();
            Ok(report)
        }

        fn offline(&self) {
            self.offlines.fetch_add(1, Ordering::SeqCst);
        }
    }

    let dir = fresh_dir("prw-watcher-partial");
    std::fs::write(
        dir.join("config.json"),
        r#"{"github_host": "github.com", "auto_review": {"on": false}, "repos": [
            {"repo": "acme/orders", "name": "orders"},
            {"repo": "corp/tools", "name": "tools", "host": "git.corp.test"}
        ]}"#,
    )
    .unwrap();

    let checker = Arc::new(ScriptedGone {
        checks: AtomicU64::new(0),
        offlines: AtomicU64::new(0),
        gone: Mutex::new(vec!["git.corp.test".into()]),
    });
    let both_unreachable = Arc::new(AtomicBool::new(true));
    let both_ref = Arc::clone(&both_unreachable);
    let watcher = signed_in(Watcher::with_parts(
        StateDir::new(&dir),
        Arc::new(Registry::default()),
        Arc::<ScriptedGone>::clone(&checker),
        Arc::new(FixedClock(clock::parse(OUTSIDE).unwrap())),
        untold(),
        Arc::new(move || {
            let both = both_ref.load(Ordering::SeqCst);
            let mut account = MockGitHost::default();
            account
                .expect_unreachable()
                .returning(move |host| both || host == "git.corp.test");
            Some(Arc::new(account) as Arc<dyn GitHost>)
        }),
        Arc::new(|| {}),
    ));

    watcher.check().await;
    assert_eq!(checker.checks.load(Ordering::SeqCst), 1);
    assert!(watcher.mark().paused.is_none());

    watcher.check().await;
    assert_eq!(checker.checks.load(Ordering::SeqCst), 2);
    assert!(watcher.mark().paused.is_none());

    *checker.gone.lock().unwrap() = vec!["git.corp.test".into(), "github.com".into()];
    watcher.check().await;
    assert_eq!(checker.checks.load(Ordering::SeqCst), 3);
    assert_eq!(
        watcher.mark().paused.as_ref().map(|p| p.place),
        Some(crate::net::Place::GitHub)
    );

    watcher.check().await;
    assert_eq!(checker.checks.load(Ordering::SeqCst), 3);
    assert_eq!(checker.offlines.load(Ordering::SeqCst), 2);

    both_unreachable.store(false, Ordering::SeqCst);
    *checker.gone.lock().unwrap() = vec!["git.corp.test".into()];
    watcher.check().await;
    assert_eq!(checker.checks.load(Ordering::SeqCst), 4);
    assert!(watcher.mark().paused.is_none());

    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn pause_place_switches_between_claude_and_github_and_keeps_since_when_same() {
    use prw_core::githost::MockGitHost;

    struct SwitchingCheck {
        gone: Mutex<Vec<String>>,
    }

    impl Check for SwitchingCheck {
        fn check(&self, _progress: &mut dyn FnMut(Progress)) -> Result<Report, Failure> {
            let mut report = report_of(Vec::new());
            report.gone_servers = self.gone.lock().unwrap().clone();
            Ok(report)
        }

        fn offline(&self) {}
    }

    let dir = std::env::temp_dir().join(format!("prw-watcher-switch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("config.json"),
        r#"{"github_host": "github.com", "repos": [{"repo": "acme/orders"}]}"#,
    )
    .unwrap();
    let claude_gone = Arc::new(AtomicBool::new(true));

    let clock = Arc::new(Stepped::at(OUTSIDE));
    let checker = Arc::new(SwitchingCheck {
        gone: Mutex::new(vec!["github.com".into()]),
    });
    let github_unreachable = Arc::new(AtomicBool::new(true));
    let gh_ref = Arc::clone(&github_unreachable);
    let probe_calls = Arc::new(AtomicU64::new(0));
    let probe_ref = Arc::clone(&probe_calls);

    let watcher = claude_gone_when(
        Watcher::with_parts(
            StateDir::new(&dir),
            Arc::new(Registry::default()),
            Arc::<SwitchingCheck>::clone(&checker),
            Arc::<Stepped>::clone(&clock),
            untold(),
            Arc::new(move || {
                let down = gh_ref.load(Ordering::SeqCst);
                let calls = Arc::clone(&probe_ref);
                let mut account = MockGitHost::default();
                account.expect_unreachable().returning(move |_| {
                    calls.fetch_add(1, Ordering::SeqCst);
                    down
                });
                Some(Arc::new(account) as Arc<dyn GitHost>)
            }),
            Arc::new(|| {}),
        ),
        Arc::clone(&claude_gone),
    );

    let t0 = clock.now();
    watcher.check().await;
    assert_eq!(
        watcher.mark().paused.as_ref().map(|p| (p.place, p.since)),
        Some((crate::net::Place::Claude, t0))
    );

    clock.sleep(10.0).await;
    watcher.check().await;
    assert_eq!(
        watcher.mark().paused.as_ref().map(|p| (p.place, p.since)),
        Some((crate::net::Place::Claude, t0))
    );

    claude_gone.store(false, Ordering::SeqCst);
    clock.sleep(10.0).await;
    let t1 = clock.now();
    watcher.check().await;
    assert_eq!(
        watcher.mark().paused.as_ref().map(|p| (p.place, p.since)),
        Some((crate::net::Place::GitHub, t1))
    );

    clock.sleep(65.0).await;
    watcher.check().await;
    assert_eq!(probe_calls.load(Ordering::SeqCst), 1);
    let status = watcher.status().json();
    assert_eq!(status["paused"]["waitingFor"], json!(["GitHub"]));
    assert_eq!(
        watcher.mark().paused.as_ref().map(|p| (p.place, p.since)),
        Some((crate::net::Place::GitHub, t1))
    );

    github_unreachable.store(false, Ordering::SeqCst);
    claude_gone.store(true, Ordering::SeqCst);
    clock.sleep(10.0).await;
    let t2 = clock.now();
    watcher.check().await;
    assert_eq!(
        watcher.mark().paused.as_ref().map(|p| (p.place, p.since)),
        Some((crate::net::Place::Claude, t2))
    );

    let _ = std::fs::remove_dir_all(&dir);
}

fn after_hours_answer(name: &str, paused: Option<(i64, crate::net::Place)>) -> (Value, i64) {
    let dir = hourly_after_hours(name);
    let state_dir = StateDir::new(&dir);
    let end = clock::parse(OUTSIDE).unwrap();
    Steps::new(&state_dir).begin(end - 20);
    Steps::new(&state_dir).paused("could not reach GitHub", end);
    let facts = Facts {
        off: false,
        checking: false,
        paused,
        tried: None,
        last: None,
        checks: 1,
    };
    let answer = facts
        .watcher(&state_dir, &Timing::read(&state_dir), 22 * 60, end + 5)
        .json();
    std::fs::remove_dir_all(&dir).unwrap();
    (answer, end)
}

#[test]
fn after_hours_while_github_cannot_be_reached_the_next_check_is_the_next_try() {
    let (down, end) = after_hours_answer(
        "next-try",
        Some((
            clock::parse(OUTSIDE).unwrap() - 600,
            crate::net::Place::GitHub,
        )),
    );
    assert_eq!(down["afterHours"]["next"], clock::stamp(end + 30), "{down}");

    let (up, end) = after_hours_answer("next-hour", None);
    assert_eq!(up["afterHours"]["next"], clock::stamp(end + 3600), "{up}");
}

enum Turn {
    Good,
    Gone,
    Failed(&'static str),
    Panics,
}

struct Turns(Mutex<std::collections::VecDeque<Turn>>);

impl Check for Turns {
    fn check(&self, _progress: &mut dyn FnMut(Progress)) -> Result<Report, Failure> {
        let turn = self.0.lock().unwrap().pop_front().expect("no turn left");
        let mut report = report_of(Vec::new());
        match turn {
            Turn::Good => {}
            Turn::Gone => report.gone_servers = vec!["github.com".into()],
            Turn::Failed(why) => report.failed = vec![("acme/orders".into(), why.into())],
            Turn::Panics => panic!("the check broke"),
        }
        Ok(report)
    }

    fn offline(&self) {}
}

fn on_github(name: &str) -> PathBuf {
    let dir = fresh_dir(&format!("prw-watcher-{name}"));
    std::fs::write(
        dir.join("config.json"),
        r#"{"check_interval": 0, "github_host": "github.com", "auto_review": {"on": false},
            "repos": [{"repo": "acme/orders"}]}"#,
    )
    .unwrap();
    dir
}

fn taking(dir: &Path, turns: Vec<Turn>, clock: Arc<dyn Clock>) -> Arc<Watcher> {
    watcher(dir, Arc::new(Turns(Mutex::new(turns.into()))), clock)
}

#[tokio::test]
async fn a_drop_under_a_minute_after_a_good_check_leaves_the_chip_green() {
    let dir = on_github("drop-green");
    let clock = Arc::new(Stepped::at(OUTSIDE));
    let watcher = taking(&dir, vec![Turn::Good, Turn::Gone], clock);

    watcher.check().await;
    watcher.check().await;

    assert!(watcher.mark().paused.is_some(), "the pause did not begin");
    let health = Facts::health(&watcher.status()).json();
    assert_eq!(health["level"], "green", "{health}");
    assert_eq!(health["text"], "OK", "{health}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_drop_a_minute_old_shows_cant_reach_github() {
    let dir = on_github("drop-amber");
    let clock = Arc::new(Stepped::at(OUTSIDE));
    let watcher = taking(
        &dir,
        vec![Turn::Good, Turn::Gone],
        Arc::<Stepped>::clone(&clock),
    );

    watcher.check().await;
    watcher.check().await;
    clock.sleep(60.0).await;

    let health = Facts::health(&watcher.status()).json();
    assert_eq!(health["level"], "amber", "{health}");
    assert_eq!(health["text"], "Can't reach GitHub · VPN?", "{health}");
    std::fs::remove_dir_all(&dir).unwrap();
}

fn write_timing(dir: &Path, timing: &str) {
    std::fs::write(
        dir.join("config.json"),
        format!(
            r#"{{{timing}, "github_host": "github.com", "auto_review": {{"on": false}},
                "repos": [{{"repo": "acme/orders"}}]}}"#
        ),
    )
    .unwrap();
}

fn reaching(
    dir: &Path,
    checker: Arc<Turns>,
    clock: Arc<Stepped>,
    github_gone: Arc<AtomicBool>,
    claude_gone: Arc<AtomicBool>,
) -> Arc<Watcher> {
    use prw_core::githost::MockGitHost;

    let account: HostLookup = Arc::new(move || {
        let gone = github_gone.load(Ordering::SeqCst);
        let mut account = MockGitHost::default();
        account.expect_unreachable().return_const(gone);
        Some(Arc::new(account) as Arc<dyn GitHost>)
    });
    claude_gone_when(
        Watcher::with_parts(
            StateDir::new(dir),
            Arc::new(Registry::default()),
            checker,
            clock,
            untold(),
            account,
            Arc::new(|| {}),
        ),
        claude_gone,
    )
}

async fn two_tries_into_a_pause(
    dir: &Path,
    timing: &str,
    place: crate::net::Place,
) -> (Value, i64) {
    write_timing(dir, timing);
    let github = place == crate::net::Place::GitHub;
    let turns = if github {
        vec![Turn::Good, Turn::Gone]
    } else {
        vec![Turn::Good]
    };
    let clock = Arc::new(Stepped::at(OUTSIDE));
    let claude_gone = Arc::new(AtomicBool::new(false));
    let watcher = reaching(
        dir,
        Arc::new(Turns(Mutex::new(turns.into()))),
        Arc::<Stepped>::clone(&clock),
        Arc::new(AtomicBool::new(github)),
        Arc::clone(&claude_gone),
    );

    watcher.check().await;
    clock.sleep(10.0).await;
    claude_gone.store(!github, Ordering::SeqCst);
    let paused_at = clock.now();
    watcher.check().await;
    for _ in 0..2 {
        clock.sleep(30.0).await;
        watcher.check().await;
    }
    clock.sleep(5.0).await;

    let status = watcher.status().json();
    assert_eq!(
        status["paused"]["waitingFor"],
        json!([place.name()]),
        "{status}"
    );
    (status, paused_at + 60)
}

#[tokio::test]
async fn while_github_cannot_be_reached_the_next_try_moves_with_each_try() {
    let dir = fresh_dir("prw-watcher-try-github");
    let every = r#""check_interval": 300"#;
    let (status, last_try) = two_tries_into_a_pause(&dir, every, crate::net::Place::GitHub).await;

    assert_eq!(
        status["paused"]["next"],
        clock::stamp(last_try + 30),
        "{status}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn while_claude_cannot_be_reached_the_next_try_moves_with_each_try() {
    let dir = fresh_dir("prw-watcher-try-claude");
    let every = r#""check_interval": 300"#;
    let (status, last_try) = two_tries_into_a_pause(&dir, every, crate::net::Place::Claude).await;

    assert_eq!(
        status["paused"]["next"],
        clock::stamp(last_try + 30),
        "{status}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn after_hours_the_next_try_moves_with_each_try() {
    let dir = hourly_after_hours("try-night");
    let hourly = r#""check_interval": 60, "after_hours_interval": 3600,
        "working_hours": {"on": true, "from": "08:00", "to": "19:00"}"#;
    let (status, last_try) = two_tries_into_a_pause(&dir, hourly, crate::net::Place::GitHub).await;

    let next = clock::stamp(last_try + 30);
    assert_eq!(status["afterHours"]["next"], next, "{status}");
    assert_eq!(status["paused"]["next"], next, "{status}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn in_manual_a_pause_names_no_next_try() {
    let dir = fresh_dir("prw-watcher-try-manual");
    let manual = r#""check_interval": 0"#;
    let (status, _) = two_tries_into_a_pause(&dir, manual, crate::net::Place::GitHub).await;

    assert_eq!(status["paused"].get("next"), Some(&Value::Null), "{status}");
    std::fs::remove_dir_all(&dir).unwrap();
}

const MANUAL: &str = r#""check_interval": 0"#;
const MANUAL_AT_NIGHT: &str = r#""check_interval": 60, "after_hours_interval": 0,
    "working_hours": {"on": true, "from": "08:00", "to": "19:00"}"#;

struct Dropped {
    dir: PathBuf,
    clock: Arc<Stepped>,
    turns: Arc<Turns>,
    github_gone: Arc<AtomicBool>,
    claude_gone: Arc<AtomicBool>,
    watcher: Arc<Watcher>,
}

impl Dropped {
    fn new(name: &str, timing: &str, turns: Vec<Turn>) -> Dropped {
        std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
        let dir = fresh_dir(&format!("prw-watcher-{name}"));
        write_timing(&dir, timing);
        let clock = Arc::new(Stepped::at(OUTSIDE));
        let turns = Arc::new(Turns(Mutex::new(turns.into())));
        let github_gone = Arc::new(AtomicBool::new(true));
        let claude_gone = Arc::new(AtomicBool::new(false));
        let watcher = reaching(
            &dir,
            Arc::clone(&turns),
            Arc::clone(&clock),
            Arc::clone(&github_gone),
            Arc::clone(&claude_gone),
        );
        Dropped {
            dir,
            clock,
            turns,
            github_gone,
            claude_gone,
            watcher,
        }
    }

    async fn pressed(&self) {
        assert!(matches!(self.watcher.ask_check(), NextCheck::Now { .. }));
        self.watcher.check().await;
    }

    async fn when_due_after(&self, secs: f64) {
        self.clock.sleep(secs).await;
        assert!(self.watcher.due(), "nothing looks after {secs} s");
        self.watcher.check().await;
    }

    fn checks_left(&self) -> usize {
        self.turns.0.lock().unwrap().len()
    }

    fn paused(&self) -> Option<(crate::net::Place, i64)> {
        let mark = self.watcher.mark();
        mark.paused.as_ref().map(|pause| (pause.place, pause.since))
    }

    fn end(self) {
        std::fs::remove_dir_all(&self.dir).unwrap();
    }
}

#[tokio::test]
async fn in_manual_a_look_that_finds_github_still_away_checks_nothing_and_keeps_the_pause() {
    for (name, timing) in [("look-away", MANUAL), ("look-away-night", MANUAL_AT_NIGHT)] {
        let dropped = Dropped::new(name, timing, vec![Turn::Gone, Turn::Good]);
        let since = dropped.clock.now();
        dropped.pressed().await;

        for _ in 0..3 {
            dropped.when_due_after(30.0).await;

            assert_eq!(dropped.checks_left(), 1, "{name}: the look checked PRs");
            let kept = Some((crate::net::Place::GitHub, since));
            assert_eq!(dropped.paused(), kept, "{name}");
        }
        dropped.end();
    }
}

#[tokio::test]
async fn in_manual_a_look_that_reaches_github_ends_the_pause_and_shows_the_check_before_it() {
    for (name, timing) in [("look-back", MANUAL), ("look-back-night", MANUAL_AT_NIGHT)] {
        let turns = vec![Turn::Good, Turn::Gone, Turn::Good];
        let dropped = Dropped::new(name, timing, turns);
        dropped.pressed().await;
        dropped.clock.sleep(600.0).await;
        let since = dropped.clock.now();
        dropped.pressed().await;
        dropped.when_due_after(90.0).await;
        let before = dropped.watcher.status();
        assert_eq!(
            Facts::health(&before).json()["level"],
            "amber",
            "{name}: {before:?}"
        );

        dropped.github_gone.store(false, Ordering::SeqCst);
        dropped.when_due_after(30.0).await;
        dropped.clock.sleep(3600.0).await;

        assert_eq!(dropped.paused(), None, "{name}");
        assert_eq!(dropped.checks_left(), 1, "{name}: the look checked PRs");
        assert!(!dropped.watcher.due(), "{name}: it checks by itself");
        let status = dropped.watcher.status();
        let status_json = status.json();
        assert_eq!(
            Facts::health(&status).json()["text"],
            "OK",
            "{name}: {status_json}"
        );
        assert_eq!(status_json["last"]["at"], OUTSIDE, "{name}: {status_json}");
        assert_eq!(
            status_json["lastFinished"], OUTSIDE,
            "{name}: {status_json}"
        );
        let counted = uncounted::awake(since, dropped.clock.now());
        assert_eq!(counted, 3600, "{name}: time stands still");
        dropped.end();
    }
}

#[tokio::test]
async fn a_first_check_that_found_github_away_never_shows_as_finished() {
    let dropped = Dropped::new("look-back-first", MANUAL, vec![Turn::Gone]);
    dropped.pressed().await;

    dropped.github_gone.store(false, Ordering::SeqCst);
    dropped.when_due_after(30.0).await;

    let status = dropped.watcher.status().json();
    assert_eq!(dropped.paused(), None);
    assert!(status["lastFinished"].is_null(), "{status}");
    dropped.end();
}

#[tokio::test]
async fn in_manual_a_pause_for_claude_goes_on_while_github_is_away_too() {
    let dropped = Dropped::new("look-both", MANUAL, vec![Turn::Good]);
    dropped.claude_gone.store(true, Ordering::SeqCst);
    dropped.pressed().await;
    let place = |dropped: &Dropped| dropped.paused().map(|(place, _)| place);
    assert_eq!(place(&dropped), Some(crate::net::Place::Claude));

    dropped.claude_gone.store(false, Ordering::SeqCst);
    dropped.when_due_after(30.0).await;

    assert_eq!(place(&dropped), Some(crate::net::Place::GitHub));
    assert_eq!(dropped.checks_left(), 1, "the look checked PRs");
    dropped.end();
}

#[tokio::test]
async fn a_press_during_a_look_gets_one_full_check_and_its_answer() {
    let turns = vec![
        Turn::Gone,
        Turn::Failed("acme/orders: GitHub answered 502"),
        Turn::Good,
    ];
    let mut dropped = Dropped::new("look-press", MANUAL, turns);
    let target = Arc::new(AtomicU64::new(0));
    let pressed = Arc::clone(&target);
    Arc::get_mut(&mut dropped.watcher).unwrap().on_begun =
        Some(Box::new(move |watcher: &Watcher| {
            let looking = watcher.mark().paused.is_some();
            if looking && pressed.load(Ordering::SeqCst) == 0 {
                assert!(!watcher.status().checking, "a look is no check");
                let NextCheck::Now { number } = watcher.ask_check() else {
                    panic!("the press asked for no check");
                };
                pressed.store(number, Ordering::SeqCst);
            }
        }));
    dropped.pressed().await;

    dropped.github_gone.store(false, Ordering::SeqCst);
    dropped.when_due_after(30.0).await;
    let target = target.load(Ordering::SeqCst);
    assert_eq!(dropped.checks_left(), 2, "the look checked PRs");
    assert!(*dropped.watcher.ended.borrow() < target, "the look answers");
    dropped.when_due_after(0.0).await;

    assert_eq!(*dropped.watcher.ended.borrow(), target);
    assert_eq!(dropped.checks_left(), 1);
    assert!(!dropped.watcher.due(), "a second check for one press");
    let status = dropped.watcher.status().json();
    let last = &status["last"];
    assert_eq!(last["said"], "acme/orders: GitHub answered 502", "{last}");
    dropped.end();
}

#[tokio::test]
async fn with_an_interval_a_pause_that_ends_checks_at_once() {
    let every = r#""check_interval": 60"#;
    let dropped = Dropped::new("look-interval", every, vec![Turn::Gone, Turn::Good]);
    dropped.pressed().await;

    dropped.github_gone.store(false, Ordering::SeqCst);
    dropped.when_due_after(30.0).await;

    assert_eq!(dropped.paused(), None);
    assert_eq!(dropped.checks_left(), 0);
    dropped.end();
}

#[tokio::test]
async fn while_shut_down_nothing_looks_for_the_network() {
    let dropped = Dropped::new("look-off", MANUAL, vec![Turn::Gone]);
    dropped.pressed().await;
    dropped.watcher.act(LoopButton::Shutdown).await;

    dropped.clock.sleep(3600.0).await;

    assert!(!dropped.watcher.due());
    dropped.end();
}

#[tokio::test]
async fn a_drop_under_a_minute_after_a_failed_check_keeps_that_failure() {
    let dir = on_github("drop-red");
    let clock = Arc::new(Stepped::at(OUTSIDE));
    let watcher = taking(
        &dir,
        vec![Turn::Failed("acme/orders: GitHub answered 502"), Turn::Gone],
        clock,
    );

    watcher.check().await;
    watcher.check().await;

    let health = Facts::health(&watcher.status()).json();
    assert_eq!(health["level"], "red", "{health}");
    assert_eq!(health["text"], "Last check failed", "{health}");
    assert_eq!(
        health["detail"], "acme/orders: GitHub answered 502",
        "{health}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_drop_under_a_minute_keeps_the_last_finished_check_before_it() {
    let dir = on_github("drop-finished");
    let clock = Arc::new(Stepped::at(OUTSIDE));
    let watcher = taking(
        &dir,
        vec![Turn::Good, Turn::Gone],
        Arc::<Stepped>::clone(&clock),
    );

    watcher.check().await;
    clock.sleep(10.0).await;
    watcher.check().await;

    assert_eq!(watcher.status().json()["lastFinished"], OUTSIDE);
    std::fs::remove_dir_all(&dir).unwrap();
}

async fn pressed_after(name: &str, turns: Vec<Turn>) -> Value {
    let dir = on_github(name);
    let clock = Arc::new(FixedClock(clock::parse(OUTSIDE).unwrap()));
    let watcher = taking(&dir, turns, clock);
    watcher.check().await;
    watcher.mark().daily = clock::day(watcher.clock.now());
    let stop = CancellationToken::new();
    let run = tokio::spawn(Arc::clone(&watcher).run(stop.clone()));

    let pressed = within(watcher.check_now()).await;
    stop.cancel();
    within(run).await.unwrap();
    assert_eq!(*watcher.ended.borrow(), 2, "{pressed}");
    std::fs::remove_dir_all(&dir).unwrap();
    pressed
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_press_that_finds_github_gone_after_a_good_check_says_it_cannot_reach_it() {
    let pressed = pressed_after("press-gone-good", vec![Turn::Good, Turn::Gone]).await;

    assert_eq!(pressed["ok"], false, "{pressed}");
    assert_eq!(pressed["message"], "Can't reach GitHub · VPN?", "{pressed}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_good_press_after_a_paused_check_answers_ok() {
    let pressed = pressed_after("press-good-after-gone", vec![Turn::Gone, Turn::Good]).await;

    assert_eq!(pressed["ok"], true, "{pressed}");
    assert_ne!(pressed["message"], "Can't reach GitHub · VPN?", "{pressed}");
}

fn ended_with_nothing_running(dir: &Path) {
    let round = Steps::new(&StateDir::new(dir)).shown();
    assert!(round["endedAt"].is_string(), "{round}");
    let running = round["steps"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|step| step["state"] == "running")
        .count();
    assert_eq!(running, 0, "{round}");
    let now = clock::parse(OUTSIDE).unwrap();
    assert!(!Power::of(&StateDir::new(dir)).checking(now));
    std::fs::remove_dir_all(dir).unwrap();
}

#[tokio::test]
async fn a_check_that_panics_ends_its_round() {
    let dir = on_github("panicked-round");
    let clock = Arc::new(FixedClock(clock::parse(OUTSIDE).unwrap()));
    let watcher = taking(&dir, vec![Turn::Panics], clock);

    watcher.check().await;

    ended_with_nothing_running(&dir);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_check_stopped_at_its_limit_ends_its_round() {
    let dir = on_github("stopped-round");
    let clock = Arc::new(FixedClock(clock::parse(OUTSIDE).unwrap()));
    let mut watcher = watcher(&dir, Arc::new(Halting(AtomicU64::new(0))), clock);
    bounded(&mut watcher, Duration::from_secs(30));

    watcher.check().await;

    ended_with_nothing_running(&dir);
}

struct Switches {
    review: bool,
    private: bool,
    rebase: bool,
}

const ALL_ON: Switches = Switches {
    review: true,
    private: true,
    rebase: true,
};

const ONE_OFF: [(&str, Switches); 3] = [
    (
        "automatic-review",
        Switches {
            review: false,
            ..ALL_ON
        },
    ),
    (
        "private-review",
        Switches {
            private: false,
            ..ALL_ON
        },
    ),
    (
        "auto-rebase",
        Switches {
            rebase: false,
            ..ALL_ON
        },
    ),
];

fn write_switches(dir: &Path, interval: u64, on: &Switches) {
    let config = json!({
        "check_interval": interval, "after_hours_interval": interval,
        "auto_review": {"on": on.review, "mine": {"on": on.private}},
        "auto_rebase": {"on": on.rebase},
        "repos": [{"repo": "acme/orders"}],
        "working_hours": {"on": true, "from": "08:00", "to": "19:00"},
    });
    std::fs::write(dir.join("config.json"), config.to_string()).unwrap();
}

async fn due_after_the_switch(
    name: &str,
    interval: u64,
    before: &Switches,
    after: &Switches,
) -> bool {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let dir = fresh_dir(&format!("prw-watcher-switch-{name}"));
    write_switches(&dir, interval, before);
    let clock = Arc::new(FixedClock(clock::parse(OUTSIDE).unwrap()));
    let watcher = watcher(&dir, Arc::new(Sighting(false)), clock);
    watcher.check().await;
    watcher.switched_on();
    assert!(!watcher.due(), "{name}: due before the switch");

    write_switches(&dir, interval, after);
    watcher.switched_on();
    let due = watcher.due();
    std::fs::remove_dir_all(&dir).unwrap();
    due
}

#[tokio::test]
async fn a_switch_turned_on_after_hours_makes_a_check_due_at_once() {
    let mut waits = Vec::new();
    for (name, off) in &ONE_OFF {
        if !due_after_the_switch(&format!("on-{name}"), 3600, off, &ALL_ON).await {
            waits.push(*name);
        }
    }
    assert!(waits.is_empty(), "no check at once for {waits:?}");
}

#[tokio::test]
async fn a_switch_turned_on_in_manual_starts_no_check() {
    for (name, off) in &ONE_OFF {
        let due = due_after_the_switch(&format!("manual-{name}"), 0, off, &ALL_ON).await;
        assert!(!due, "{name}");
    }
}

#[tokio::test]
async fn a_switch_turned_off_starts_no_check() {
    for (name, off) in &ONE_OFF {
        let due = due_after_the_switch(&format!("off-{name}"), 3600, &ALL_ON, off).await;
        assert!(!due, "{name}");
    }
}

type Turn5s = Box<dyn FnOnce() + Send>;

struct Turning {
    at: i64,
    turns: Mutex<std::collections::VecDeque<Turn5s>>,
}

impl Clock for Turning {
    fn now(&self) -> i64 {
        self.at
    }

    fn begin(&self) -> Instant {
        clock::begin()
    }

    fn elapsed(&self, _since: Instant) -> f64 {
        0.0
    }

    fn sleep(&self, _secs: f64) -> Sleeping {
        if let Some(turn) = self.turns.lock().unwrap().pop_front() {
            turn();
        }
        Box::pin(tokio::task::yield_now())
    }
}

#[tokio::test]
async fn in_manual_a_config_with_a_typo_is_one_critical_record_until_it_reads_again() {
    let dir = manual_at_night("config-typo", 0, 0);
    let state_dir = StateDir::new(&dir);
    let good = std::fs::read_to_string(state_dir.config()).unwrap();
    assert_eq!(Settings::of(&state_dir).check_interval(), 0);
    std::fs::write(state_dir.config(), "{\n oops").unwrap();

    let seen = Arc::new(Mutex::new(Vec::new()));
    let (stop, look) = (CancellationToken::new(), Arc::clone(&seen));
    let (ended, looked_at) = (stop.clone(), dir.clone());
    let clock = Turning {
        at: clock::parse(OUTSIDE).unwrap(),
        turns: Mutex::new(
            [
                Box::new(|| {}) as Turn5s,
                Box::new(move || {
                    look.lock().unwrap().extend(records(&looked_at));
                    std::fs::write(StateDir::new(&looked_at).config(), good).unwrap();
                }),
                Box::new(move || ended.cancel()),
            ]
            .into(),
        ),
    };
    let watcher = watcher(&dir, Arc::new(NoCheck), Arc::new(clock));
    watcher.mark().daily = clock::day(clock::parse(OUTSIDE).unwrap());
    within(Arc::clone(&watcher).run(stop)).await;

    let seen = seen.lock().unwrap();
    assert_eq!(watcher.mark().begun, 0, "Manual: no check ran");
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].source, "config");
    assert_eq!(seen[0].severity, "critical");
    assert_eq!(seen[0].count, 1, "two looks at one typo are one report");
    assert!(
        seen[0]
            .message
            .starts_with("config.json does not parse: line 2: "),
        "{}",
        seen[0].message
    );
    assert!(records(&dir).is_empty(), "it reads again");
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stopped_check_while_paused_keeps_the_pause() {
    let dir = every_minute("stopped-while-paused");
    let checker = Arc::new(Halting(AtomicU64::new(0)));
    let clock = Arc::new(FixedClock(clock::parse(OUTSIDE).unwrap()));
    let mut watcher = watcher(&dir, checker, clock);
    bounded(&mut watcher, Duration::from_secs(30));
    let since = watcher.clock.now();
    watcher.mark().paused = Some(Pause::begin(since, Place::GitHub, &*watcher.clock));

    watcher.check().await;

    assert_eq!(
        watcher.mark().paused.as_ref().map(|pause| pause.place),
        Some(Place::GitHub),
        "a timed-out check must not clear the pause"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
