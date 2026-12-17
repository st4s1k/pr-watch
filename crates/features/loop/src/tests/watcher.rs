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
                Err(refused("dial tcp: no such host"))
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

enum Way {
    Fine,
    Panic,
    Slow,
}

struct Probe {
    way: Way,
    inside: Mutex<Option<watch::Receiver<bool>>>,
    during: Mutex<Vec<bool>>,
}

impl Probe {
    fn new(way: Way) -> Arc<Probe> {
        Arc::new(Probe {
            way,
            inside: Mutex::new(None),
            during: Mutex::default(),
        })
    }
}

impl Check for Probe {
    fn check(&self, _progress: &mut dyn FnMut(Progress)) -> Result<Report, Failure> {
        if let Some(rx) = self.inside.lock().unwrap().as_ref() {
            self.during.lock().unwrap().push(*rx.borrow());
        }
        match self.way {
            Way::Fine => Ok(report_of(Vec::new())),
            Way::Panic => panic!("a check that breaks"),
            Way::Slow => {
                std::thread::sleep(Duration::from_secs(2));
                Ok(report_of(Vec::new()))
            }
        }
    }

    fn offline(&self) {}
}

async fn signal_around(name: &str, way: Way) {
    let dir = hourly_after_hours(name);
    if matches!(way, Way::Slow) {
        std::env::set_var("PRW_CHECK_LIMIT_SECS", "1");
    }
    let clock = Arc::new(FixedClock(clock::parse(OUTSIDE).unwrap()));
    let probe = Probe::new(way);
    let watcher = watcher(&dir, Arc::<Probe>::clone(&probe), clock);
    let mut signal = watcher.checking();
    *probe.inside.lock().unwrap() = Some(watcher.checking());
    assert!(!*signal.borrow());

    let work = {
        let watcher = Arc::clone(&watcher);
        tokio::spawn(async move { watcher.check().await })
    };
    signal.wait_for(|checking| *checking).await.unwrap();
    signal.wait_for(|checking| !*checking).await.unwrap();
    let status = watcher.status();
    work.await.unwrap();

    assert_eq!(*probe.during.lock().unwrap(), [true]);
    assert_eq!(status["checking"], false, "{status}");
    assert!(!status["last"].is_null(), "{status}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn the_check_signal_is_true_during_a_check_and_false_with_its_result_after_it() {
    signal_around("signal-ok", Way::Fine).await;
}

#[tokio::test]
async fn the_check_signal_falls_after_a_check_that_panicked() {
    signal_around("signal-panic", Way::Panic).await;
}

#[tokio::test]
async fn the_check_signal_falls_after_a_check_that_hit_its_limit() {
    signal_around("signal-limit", Way::Slow).await;
}
