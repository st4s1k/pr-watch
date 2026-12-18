use num_traits::ToPrimitive;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use prw_core::notifier::MockNotifier;
use prw_pr::check::{JiraStep, Progress, Report};
use prw_pr::engine::{Answer, Waits};
use prw_types::clock::{self, FixedClock};
use prw_types::clocks::Sleeping;
use prw_types::failure::{refused, Failure};

use super::*;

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
    Watcher::with_parts(
        StateDir::new(dir),
        Arc::new(Registry::default()),
        checker,
        clock,
        Arc::new(MockNotifier::new()),
        Arc::new(|| None),
    )
}

fn status_at(dir: &Path, at: &str) -> Value {
    let clock = FixedClock(clock::parse(at).unwrap());
    watcher(dir, Arc::new(NoCheck), Arc::new(clock)).status()
}

#[test]
fn the_status_says_after_hours_from_the_clock() {
    let dir = hourly_after_hours("status");

    let night = status_at(&dir, OUTSIDE);
    assert_eq!(night["mode"], "after hours · every 1 h");
    assert_eq!(night["afterHours"]["from"], "08:00");
    let day = status_at(&dir, "2026-11-02T10:00:00Z");
    assert_eq!(day["mode"], "every 1 min");
    assert!(day["afterHours"].is_null(), "{day}");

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
        main: Vec::new(),
    }
}

#[tokio::test]
async fn watcher_reads_account_fresh_on_each_check() {
    use prw_core::githost::MockGitHost;
    use prw_types::failure::refused;

    struct OfflineCheck {
        checks: AtomicU64,
        offlines: AtomicU64,
        offline: AtomicBool,
    }

    impl Check for OfflineCheck {
        fn check(&self, _progress: &mut dyn FnMut(Progress)) -> Result<Report, Failure> {
            self.checks.fetch_add(1, Ordering::SeqCst);
            if self.offline.load(Ordering::SeqCst) {
                Err(refused("dial tcp: no such host").as_network())
            } else {
                Ok(report_of(Vec::new()))
            }
        }

        fn offline(&self) {
            self.offlines.fetch_add(1, Ordering::SeqCst);
        }
    }

    let dir = std::env::temp_dir().join(format!("prw-watcher-account-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("config.json"),
        r#"{"github_host": "github.com", "repos": [{"repo": "acme/orders"}]}"#,
    )
    .unwrap();
    let checker = Arc::new(OfflineCheck {
        checks: AtomicU64::new(0),
        offlines: AtomicU64::new(0),
        offline: AtomicBool::new(false),
    });
    let installed = Arc::new(AtomicBool::new(false));
    let installed_in = Arc::clone(&installed);
    let watcher = Watcher::with_parts(
        StateDir::new(&dir),
        Arc::new(Registry::default()),
        Arc::<OfflineCheck>::clone(&checker),
        Arc::new(FixedClock(clock::parse(OUTSIDE).unwrap())),
        Arc::new(MockNotifier::new()),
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
    );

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
    let dir = std::env::temp_dir().join(format!("prw-watcher-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("config.json"), r#"{"check_interval": 0}"#).unwrap();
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
            pressed.store(watcher.press(), Ordering::SeqCst);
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

    let target = watcher.press();
    assert!(watcher.due());
    watcher.check().await;

    assert_eq!(target, 1);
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
async fn a_failed_daily_cleanup_is_tried_again_at_each_tick_and_told_once_a_day() {
    let dir = manual("daily-again");
    prw_core::log::Logs::new(&StateDir::new(&dir)).init();
    let clock = Arc::new(Stepped::at(OUTSIDE));
    let mut watcher = watcher(&dir, Arc::new(NoCheck), Arc::<Stepped>::clone(&clock));
    let tries = Tries::on(&mut watcher, 2, false);
    let today = clock::day(clock.now());

    watcher.daily().await;
    watcher.daily().await;
    assert_eq!(tries.count(), 2, "not tried again at the next tick");
    assert_ne!(watcher.mark().daily, today);
    watcher.daily().await;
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
