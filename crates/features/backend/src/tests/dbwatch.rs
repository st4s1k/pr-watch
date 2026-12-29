use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use prw_store::asks::{Ask, Asks};
use prw_store::store::{Db, Store};
use prw_store::Role;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};
use tokio::sync::Notify;
use tokio::task::JoinHandle;

use super::*;
use crate::eyes::Eyes;
use crate::slices::SliceStore;
use prw_types::fresh_dir;

#[tokio::test(start_paused = true)]
async fn dbwatch_polls_at_200ms_reads_slices_into_arcswap_and_repaints_only_on_diff() {
    let dir = std::env::temp_dir().join(format!("prw-dbwatch-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let state = StateDir::new(&dir);
    let app_db = Store::open_app(&state).unwrap();
    let cli_db = Store::open_cli(&state, Role::PrWatch).unwrap();

    let slices = SliceStore::new_store();
    let repaints = Arc::new(AtomicUsize::new(0));
    let asks_seen = Arc::new(AtomicUsize::new(0));
    let scanned = Arc::new(Notify::new());
    let repainted = Arc::new(Notify::new());
    let repaint_count = Arc::clone(&repaints);
    let repainted_wake = Arc::clone(&repainted);
    let asks_count = Arc::clone(&asks_seen);
    let scanned_wake = Arc::clone(&scanned);
    let db_path = state.db();
    let read_path = db_path.clone();

    let reader: SliceReader = Arc::new(move || {
        let conn = Store::open_read(&read_path).unwrap();
        let count: i64 = conn
            .rx()
            .query_row("SELECT COUNT(*) FROM asks", [], |row| row.get(0))
            .unwrap();
        scanned_wake.notify_one();
        Ok(Slices {
            mine_keys: Some(vec![format!("asks:{count}")]),
            ..Default::default()
        })
    });

    let watcher = DbWatch::new(
        db_path,
        Arc::clone(&slices),
        Arc::new(move || {
            repaint_count.fetch_add(1, Ordering::SeqCst);
            repainted_wake.notify_one();
        }),
        reader,
        Arc::new(move || {
            asks_count.fetch_add(1, Ordering::SeqCst);
        }),
    )
    .with_wal_watch(false);

    let stop = CancellationToken::new();
    let run_stop = stop.clone();
    let handle = tokio::spawn(async move { watcher.run(run_stop).await });

    repainted.notified().await;
    assert_eq!(repaints.load(Ordering::SeqCst), 1);
    assert_eq!(slices.load().mine_keys, Some(vec!["asks:0".into()]));

    tokio::time::advance(Duration::from_millis(190)).await;
    tokio::task::yield_now().await;
    assert_eq!(repaints.load(Ordering::SeqCst), 1);

    Asks::on(&cli_db)
        .enqueue(Ask::Status, &json!({}), "2026-12-09T00:00:00Z")
        .unwrap();

    tokio::time::advance(Duration::from_millis(20)).await;
    repainted.notified().await;
    assert_eq!(slices.load().mine_keys, Some(vec!["asks:1".into()]));
    assert_eq!(repaints.load(Ordering::SeqCst), 2);
    assert!(asks_seen.load(Ordering::SeqCst) >= 2);
    let shown = slices.load_full();

    app_db
        .write(|tx| {
            tx.exec(
                "INSERT OR REPLACE INTO memory (key, value, at) VALUES ('other', 'x', 1)",
                [],
            )
        })
        .unwrap();
    tokio::time::advance(Duration::from_millis(200)).await;
    scanned.notified().await;
    tokio::task::yield_now().await;
    assert_eq!(repaints.load(Ordering::SeqCst), 2);
    assert!(Arc::ptr_eq(&slices.load_full(), &shown));

    stop.cancel();
    handle.await.unwrap();
    drop(cli_db);
    drop(app_db);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(start_paused = true)]
async fn idle_pulse_ticks_over_three_minutes_do_not_trigger_slice_reads() {
    let dir = std::env::temp_dir().join(format!("prw-dbwatch-idle-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let state = StateDir::new(&dir);
    let mut app_db = Store::open_app(&state).unwrap();

    let slices = SliceStore::new_store();
    let reads = Arc::new(AtomicUsize::new(0));
    let scanned = Arc::new(Notify::new());
    let read_count = Arc::clone(&reads);
    let scanned_wake = Arc::clone(&scanned);

    let reader: SliceReader = Arc::new(move || {
        read_count.fetch_add(1, Ordering::SeqCst);
        scanned_wake.notify_one();
        Ok(Slices {
            mine_keys: Some(vec!["idle".into()]),
            ..Default::default()
        })
    });

    let watcher = DbWatch::new(
        state.db(),
        Arc::clone(&slices),
        Arc::new(|| {}),
        reader,
        Arc::new(|| {}),
    )
    .with_wal_watch(false);

    let stop = CancellationToken::new();
    let run_stop = stop.clone();
    let handle = tokio::spawn(async move { watcher.run(run_stop).await });

    scanned.notified().await;
    assert_eq!(reads.load(Ordering::SeqCst), 1);

    let base = 1_800_000_000_i64;
    let sessions = prw_core::sessions::MockSessions::new();
    let programs = prw_core::programs::MockPrograms::new();
    let claude = prw_core::cli::provider::MockProvider::new();
    let notifier = prw_core::notifier::MockNotifier::new();

    for minute in 0..3 {
        prw_types::clock::fix(&prw_types::clock::stamp(base + minute * 60));
        prw_sessions::pulse::Reach {
            state_dir: &state,
            sessions: &sessions,
            programs: &programs,
            claude: &claude,
            notifier: &notifier,
        }
        .run(&prw_sessions::lane::Direct::on(&mut app_db));
        tokio::time::advance(Duration::from_millis(250)).await;
        tokio::task::yield_now().await;
        tokio::time::advance(Duration::from_secs(60)).await;
        tokio::task::yield_now().await;
    }

    assert_eq!(
        reads.load(Ordering::SeqCst),
        1,
        "idle pulse ticks must not trigger slice reads"
    );

    stop.cancel();
    handle.await.unwrap();
    drop(app_db);
    let _ = std::fs::remove_dir_all(&dir);
}

struct Rig {
    reads: Arc<AtomicUsize>,
    read_started: Arc<Notify>,
    fails: Arc<AtomicUsize>,
    panics: Arc<AtomicUsize>,
    told: Arc<Mutex<Vec<ReadHealth>>>,
    unkept: Arc<AtomicUsize>,
    heard: Arc<Notify>,
    slices: Arc<ArcSwap<Slices>>,
    owed: Arc<OwedRead>,
    icon_reads: Arc<AtomicUsize>,
    asks: Arc<AtomicUsize>,
    frames: Arc<AtomicUsize>,
    held: Arc<AtomicBool>,
    eyes: Eyes,
    press: Arc<Notify>,
    news: Arc<Notify>,
    cli: Db,
    stop: CancellationToken,
    handle: JoinHandle<()>,
    dir: std::path::PathBuf,
}

impl Rig {
    async fn start(name: &str, held: bool) -> Rig {
        Self::start_with(name, held, false).await
    }

    async fn start_with_icon(name: &str) -> Rig {
        Self::start_with(name, false, true).await
    }

    async fn start_with(name: &str, held: bool, with_icon: bool) -> Rig {
        let dir = std::env::temp_dir().join(format!("prw-dbwatch-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let state = StateDir::new(&dir);
        let _app = Store::open_app(&state).unwrap();
        let cli = Store::open_cli(&state, Role::PrWatch).unwrap();
        let reads = Arc::new(AtomicUsize::new(0));
        let icon_reads = Arc::new(AtomicUsize::new(0));
        let asks = Arc::new(AtomicUsize::new(0));
        let frames = Arc::new(AtomicUsize::new(0));
        let read_started = Arc::new(Notify::new());
        let framed = Arc::new(Notify::new());
        let held_flag = Arc::new(AtomicBool::new(held));
        let eyes = Eyes::on_tokio_clock(Duration::from_secs(2));
        let press = Arc::new(Notify::new());
        let news = Arc::new(Notify::new());
        let fails = Arc::new(AtomicUsize::new(0));
        let panics = Arc::new(AtomicUsize::new(0));
        let told = Arc::new(Mutex::new(Vec::new()));
        let unkept = Arc::new(AtomicUsize::new(0));
        let heard = Arc::new(Notify::new());
        let slices = SliceStore::new_store();
        let owed = Arc::new(OwedRead::default());
        let read_count = Arc::clone(&reads);
        let read_held = Arc::clone(&held_flag);
        let started = Arc::clone(&read_started);
        let to_fail = Arc::clone(&fails);
        let to_panic = Arc::clone(&panics);
        let reader: SliceReader = Arc::new(move || {
            let number = read_count.fetch_add(1, Ordering::SeqCst) + 1;
            started.notify_one();
            while read_held.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(1));
            }
            assert!(!Rig::take(&to_panic), "read {number} panicked");
            if Rig::take(&to_fail) {
                return Err(FailedRead::new(
                    Slices {
                        mine_keys: Some(vec!["partial".into()]),
                        ..Default::default()
                    },
                    format!("read {number} broke"),
                ));
            }
            Ok(Slices {
                mine_keys: Some(vec!["same".into()]),
                ..Default::default()
            })
        });
        let told_list = Arc::clone(&told);
        let to_drop = Arc::clone(&unkept);
        let heard_wake = Arc::clone(&heard);
        let ask_count = Arc::clone(&asks);
        let frame_count = Arc::clone(&frames);
        let framed_wake = Arc::clone(&framed);
        let mut watcher = DbWatch::new(
            state.db(),
            Arc::clone(&slices),
            Arc::new(move || {
                frame_count.fetch_add(1, Ordering::SeqCst);
                framed_wake.notify_one();
            }),
            reader,
            Arc::new(move || {
                ask_count.fetch_add(1, Ordering::SeqCst);
            }),
        )
        .with_wal_watch(false)
        .with_wake(Arc::clone(&press))
        .with_news(Arc::clone(&news))
        .with_owed(Arc::clone(&owed))
        .with_eyes(eyes.clone())
        .with_health(Arc::new(move |health| {
            told_list
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(health);
            heard_wake.notify_one();
            !Rig::take(&to_drop)
        }));
        if with_icon {
            let count = Arc::clone(&icon_reads);
            watcher = watcher.with_icon_read(Arc::new(move || {
                count.fetch_add(1, Ordering::SeqCst);
                Ok(Slices {
                    panel: Some(prw_answers::panel::PanelAnswer::default()),
                    ..Default::default()
                })
            }));
        }
        let stop = CancellationToken::new();
        let run_stop = stop.clone();
        let handle = tokio::spawn(async move { watcher.run(run_stop).await });
        let rig = Rig {
            reads,
            read_started: Arc::clone(&read_started),
            fails,
            panics,
            told,
            unkept,
            heard,
            slices,
            owed,
            icon_reads,
            asks,
            frames,
            held: held_flag,
            eyes,
            press,
            news,
            cli,
            stop,
            handle,
            dir,
        };
        if held {
            read_started.notified().await;
        } else {
            framed.notified().await;
        }
        rig.pass(Duration::from_secs(3)).await;
        rig
    }

    async fn start_with_a_told_page_fault_then_an_icon_read(name: &str) -> (Rig, ReadHealth) {
        let rig = Self::start_with_icon(name).await;
        let second = rig.reads() + 2;
        rig.fail_next(2);
        rig.press.notify_one();
        rig.read_number(second).await;
        rig.hears(2).await;
        rig.commit();
        rig.pass(31 * SECOND).await;
        assert_eq!(rig.icon_reads(), 1, "icon read ran after NET");
        assert_eq!(rig.reads(), second, "no full read while unseen");
        (rig, ReadHealth::Failing(format!("read {second} broke")))
    }

    async fn pass(&self, span: Duration) {
        if !self.held.load(Ordering::SeqCst) {
            tokio::time::sleep(span).await;
            return;
        }
        let mut left = span;
        while !left.is_zero() {
            let step = left.min(Duration::from_millis(100));
            tokio::time::advance(step).await;
            for _ in 0..3 {
                tokio::task::yield_now().await;
                tokio::task::spawn_blocking(|| {}).await.unwrap();
            }
            left -= step;
        }
    }

    async fn watch(&self, span: Duration) {
        let mut left = span;
        while !left.is_zero() {
            let step = left.min(Duration::from_millis(100));
            self.eyes.mark();
            self.pass(step).await;
            left -= step;
        }
    }

    fn commit(&self) {
        Asks::on(&self.cli)
            .enqueue(Ask::Status, &json!({}), "2026-12-17T00:00:00Z")
            .unwrap();
    }

    fn is_fresh(&self) -> bool {
        self.owed.fresh(&self.slices).is_some()
    }

    fn reads(&self) -> usize {
        self.reads.load(Ordering::SeqCst)
    }

    fn take(left: &AtomicUsize) -> bool {
        left.try_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1))
            .is_ok()
    }

    fn fail_next(&self, count: usize) {
        self.fails.store(count, Ordering::SeqCst);
    }

    fn keep_none_of_next(&self, count: usize) {
        self.unkept.store(count, Ordering::SeqCst);
    }

    async fn press_and_read(&self) -> usize {
        let number = self.reads() + 1;
        self.press.notify_one();
        self.read_number(number).await;
        self.pass(SECOND).await;
        number
    }

    async fn counted(&self, number: usize) -> Instant {
        while self.reads() < number {
            self.read_started.notified().await;
        }
        Instant::now()
    }

    async fn read_number(&self, number: usize) -> Instant {
        self.read_within(number, 10 * SECOND)
            .await
            .unwrap_or_else(|| panic!("read {number} did not come, {} did", self.reads()))
    }

    async fn read_within(&self, number: usize, span: Duration) -> Option<Instant> {
        tokio::time::timeout(span, self.counted(number)).await.ok()
    }

    async fn next_read_within(&self, span: Duration) -> Option<Instant> {
        self.read_within(self.reads() + 1, span).await
    }

    fn told(&self) -> Vec<ReadHealth> {
        self.told
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    async fn hears(&self, count: usize) {
        let heard = async {
            while self.told().len() < count {
                self.heard.notified().await;
            }
        };
        tokio::time::timeout(Duration::from_secs(5), heard)
            .await
            .unwrap_or_else(|_| panic!("the hook heard {:?}, not {count} calls", self.told()));
    }

    fn icon_reads(&self) -> usize {
        self.icon_reads.load(Ordering::SeqCst)
    }

    fn asks(&self) -> usize {
        self.asks.load(Ordering::SeqCst)
    }

    fn frames(&self) -> usize {
        self.frames.load(Ordering::SeqCst)
    }

    async fn end(self) {
        self.held.store(false, Ordering::SeqCst);
        self.stop.cancel();
        self.handle.await.unwrap();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

const SECOND: Duration = Duration::from_secs(1);

#[tokio::test(start_paused = true)]
async fn out_of_sight_five_commits_read_once_30_seconds_after_the_first() {
    let rig = Rig::start("hidden-five", false).await;
    let base = rig.reads();
    for _ in 0..4 {
        rig.commit();
        rig.pass(SECOND).await;
        assert_eq!(rig.reads(), base);
    }
    rig.pass(Duration::from_secs(24)).await;
    rig.commit();
    rig.pass(Duration::from_secs(4)).await;
    assert_eq!(rig.reads(), base + 1);
    rig.pass(Duration::from_secs(60)).await;
    assert_eq!(rig.reads(), base + 1);
    rig.end().await;
}

#[tokio::test(start_paused = true)]
async fn out_of_sight_with_no_check_a_commit_waits_for_the_30_seconds_too() {
    let rig = Rig::start("hidden-idle", false).await;
    let base = rig.reads();
    rig.commit();
    rig.pass(Duration::from_secs(20)).await;
    assert_eq!(rig.reads(), base);
    rig.pass(Duration::from_secs(11)).await;
    assert_eq!(rig.reads(), base + 1);
    rig.end().await;
}

#[tokio::test(start_paused = true)]
async fn in_sight_commits_seconds_apart_each_read() {
    let rig = Rig::start("seen", false).await;
    let base = rig.reads();
    for round in 1..=3 {
        rig.eyes.mark();
        rig.commit();
        rig.pass(SECOND).await;
        assert_eq!(rig.reads(), base + round);
        rig.pass(2 * SECOND).await;
    }
    rig.end().await;
}

#[tokio::test(start_paused = true)]
async fn in_sight_a_burst_of_commits_100_ms_apart_for_3_seconds_reads_twice() {
    let rig = Rig::start("burst", false).await;
    let base = rig.reads();
    for _ in 0..30 {
        rig.eyes.mark();
        rig.commit();
        rig.pass(Duration::from_millis(100)).await;
    }
    assert_eq!(rig.reads(), base + 1, "reads during the burst");
    rig.watch(3 * SECOND).await;
    assert_eq!(
        rig.reads(),
        base + 2,
        "the last commit is read after the burst"
    );
    rig.watch(10 * SECOND).await;
    assert_eq!(rig.reads(), base + 2);
    rig.end().await;
}

#[tokio::test(start_paused = true)]
async fn in_sight_a_press_in_a_burst_reads_at_once() {
    let rig = Rig::start("burst-press", false).await;
    let base = rig.reads();
    for _ in 0..5 {
        rig.eyes.mark();
        rig.commit();
        rig.pass(Duration::from_millis(100)).await;
    }
    assert_eq!(rig.reads(), base);
    rig.press.notify_one();
    rig.pass(Duration::from_millis(100)).await;
    assert_eq!(rig.reads(), base + 1);
    rig.end().await;
}

#[tokio::test(start_paused = true)]
async fn in_sight_a_commit_soon_after_a_read_is_still_read_two_seconds_after_it() {
    let rig = Rig::start("trailing", false).await;
    let base = rig.reads();
    rig.eyes.mark();
    rig.commit();
    rig.pass(Duration::from_millis(500)).await;
    assert_eq!(rig.reads(), base + 1);
    rig.eyes.mark();
    rig.commit();
    rig.pass(Duration::from_millis(500)).await;
    assert_eq!(rig.reads(), base + 1);
    rig.watch(2 * SECOND).await;
    assert_eq!(rig.reads(), base + 2);
    rig.watch(10 * SECOND).await;
    assert_eq!(rig.reads(), base + 2);
    rig.end().await;
}

#[tokio::test(start_paused = true)]
async fn a_frame_after_old_parts_reads_at_once() {
    let rig = Rig::start("looked", false).await;
    let base = rig.reads();
    rig.commit();
    rig.pass(SECOND).await;
    assert_eq!(rig.reads(), base);
    rig.eyes.mark();
    rig.pass(Duration::from_millis(300)).await;
    assert_eq!(rig.reads(), base + 1);
    rig.pass(Duration::from_secs(60)).await;
    assert_eq!(rig.reads(), base + 1);
    rig.end().await;
}

#[tokio::test(start_paused = true)]
async fn a_press_out_of_sight_reads_at_once_and_the_30_seconds_add_no_second_read() {
    let rig = Rig::start("press", false).await;
    let base = rig.reads();
    rig.commit();
    rig.pass(SECOND).await;
    rig.press.notify_one();
    rig.pass(Duration::from_millis(300)).await;
    assert_eq!(rig.reads(), base + 1);
    rig.pass(Duration::from_secs(60)).await;
    assert_eq!(rig.reads(), base + 1);
    rig.end().await;
}

#[tokio::test(start_paused = true)]
async fn a_commit_out_of_sight_runs_the_asks_and_asks_for_a_frame_but_reads_nothing() {
    let rig = Rig::start("asks", false).await;
    let (reads, asks, frames) = (rig.reads(), rig.asks(), rig.frames());
    rig.commit();
    rig.pass(Duration::from_millis(400)).await;
    assert_eq!(rig.asks(), asks + 1);
    assert!(rig.frames() > frames);
    assert_eq!(rig.reads(), reads);
    rig.end().await;
}

#[tokio::test(start_paused = true)]
async fn a_read_in_flight_when_a_commit_comes_out_of_sight_is_not_followed_by_another_at_once() {
    let rig = Rig::start("flight", true).await;
    let base = rig.reads();
    rig.commit();
    rig.pass(SECOND).await;
    rig.held.store(false, Ordering::SeqCst);
    rig.pass(Duration::from_secs(3)).await;
    assert_eq!(rig.reads(), base);
    rig.pass(Duration::from_secs(30)).await;
    assert_eq!(rig.reads(), base + 1);
    rig.end().await;
}

#[tokio::test(start_paused = true)]
async fn a_job_end_without_a_commit_waits_out_of_sight_and_reads_after_a_quiet_moment_in_sight() {
    let rig = Rig::start("job", false).await;
    let base = rig.reads();
    rig.news.notify_one();
    rig.pass(SECOND).await;
    assert_eq!(rig.reads(), base);
    rig.pass(Duration::from_secs(30)).await;
    assert_eq!(rig.reads(), base + 1);
    rig.eyes.mark();
    rig.news.notify_one();
    rig.pass(Duration::from_millis(200)).await;
    assert_eq!(rig.reads(), base + 1);
    rig.pass(Duration::from_millis(300)).await;
    assert_eq!(rig.reads(), base + 2);
    rig.end().await;
}

#[tokio::test(start_paused = true)]
async fn out_of_sight_a_commit_runs_only_the_icon_reader_until_the_window_is_seen() {
    let rig = Rig::start_with_icon("icon-only").await;
    let base = rig.reads();
    assert_eq!(rig.icon_reads(), 0);

    rig.commit();
    rig.pass(Duration::from_secs(31)).await;
    assert_eq!(rig.reads(), base, "no full read while unseen");
    assert_eq!(rig.icon_reads(), 1, "icon read ran after NET");

    rig.pass(Duration::from_secs(60)).await;
    assert_eq!(rig.reads(), base);
    assert_eq!(rig.icon_reads(), 1);

    rig.eyes.mark();
    rig.pass(Duration::from_millis(300)).await;
    assert_eq!(
        rig.reads(),
        base + 1,
        "full read runs once the window is seen"
    );
    assert_eq!(rig.icon_reads(), 1);

    rig.pass(Duration::from_secs(60)).await;
    assert_eq!(rig.reads(), base + 1);
    rig.end().await;
}

#[tokio::test(start_paused = true)]
async fn out_of_sight_a_commit_leaves_the_kept_lists_old_until_a_full_read_ends() {
    let rig = Rig::start_with_icon("owed").await;
    assert!(rig.is_fresh());

    rig.commit();
    rig.pass(SECOND).await;
    assert!(!rig.is_fresh());
    rig.pass(31 * SECOND).await;
    assert_eq!(rig.icon_reads(), 1);
    assert!(!rig.is_fresh(), "the icon's read brings no list");

    let next = rig.reads() + 1;
    rig.held.store(true, Ordering::SeqCst);
    rig.eyes.mark();
    rig.read_number(next).await;
    let fresh_once_begun = rig.is_fresh();
    rig.held.store(false, Ordering::SeqCst);
    assert!(!fresh_once_begun, "the read has only begun");
    rig.pass(SECOND).await;
    assert!(rig.is_fresh());
    rig.end().await;
}

#[tokio::test(start_paused = true)]
async fn a_full_read_that_began_before_a_commit_leaves_the_kept_lists_old() {
    let rig = Rig::start("owed-flight", true).await;
    rig.commit();
    rig.pass(SECOND).await;
    rig.held.store(false, Ordering::SeqCst);
    rig.pass(SECOND).await;
    assert!(rig.slices.load().mine_keys.is_some(), "the read has ended");
    assert!(!rig.is_fresh());
    rig.pass(31 * SECOND).await;
    assert!(rig.is_fresh());
    rig.end().await;
}

#[tokio::test(start_paused = true)]
async fn a_failed_full_read_leaves_the_kept_lists_old() {
    let rig = Rig::start("owed-failed", false).await;
    rig.commit();
    rig.pass(SECOND).await;
    let next = rig.reads() + 1;
    rig.fail_next(1);
    rig.eyes.mark();
    rig.read_number(next).await;
    rig.pass(SECOND).await;
    assert!(!rig.is_fresh());
    rig.pass(3 * SECOND).await;
    assert_eq!(rig.reads(), next + 1);
    assert!(rig.is_fresh());
    rig.end().await;
}

#[test]
fn each_page_read_writes_one_page_read_span_with_its_time_cpu_kind_and_cause() {
    let dir = fresh_dir("prw-dbwatch-spans");
    let state = StateDir::new(&dir);
    let ((), lines) = prw_core::spans::Spans::caught(&state, || {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .start_paused(true)
            .build()
            .unwrap()
            .block_on(async {
                let rig = Rig::start("page-read", false).await;
                rig.eyes.mark();
                rig.news.notify_one();
                rig.pass(Duration::from_millis(500)).await;
                rig.end().await;
            });
    });
    let reads: Vec<_> = lines
        .iter()
        .filter(|line| line["span"] == "page.read")
        .collect();
    let causes: Vec<_> = reads
        .iter()
        .map(|line| (line["kind"].as_str(), line["why"].as_str()))
        .collect();
    assert_eq!(
        causes,
        [(Some("full"), Some("start")), (Some("full"), Some("news"))]
    );
    for line in reads {
        assert_eq!(line["ok"], true, "{line:?}");
        assert!(line["ms"].as_f64().is_some(), "{line:?}");
        assert_eq!(
            line.get("cpu_ms").is_some_and(Value::is_f64),
            cfg!(unix),
            "{line:?}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(start_paused = true)]
async fn looking_after_a_full_net_read_without_an_icon_reader_does_not_read_again() {
    let rig = Rig::start("seen-after-net", false).await;
    let base = rig.reads();
    rig.commit();
    rig.pass(Duration::from_secs(31)).await;
    assert_eq!(rig.reads(), base + 1);
    rig.eyes.mark();
    rig.pass(Duration::from_millis(300)).await;
    assert_eq!(rig.reads(), base + 1);
    rig.end().await;
}

struct NoDb {
    state: StateDir,
    reads: Arc<AtomicUsize>,
    frames: Arc<AtomicUsize>,
    framed: Arc<Notify>,
    stop: CancellationToken,
    handle: JoinHandle<()>,
    dir: std::path::PathBuf,
}

impl NoDb {
    fn start(name: &str) -> NoDb {
        let dir = fresh_dir(&format!("prw-dbwatch-nodb-{name}"));
        let state = StateDir::new(&dir);
        let reads = Arc::new(AtomicUsize::new(0));
        let frames = Arc::new(AtomicUsize::new(0));
        let framed = Arc::new(Notify::new());
        let read_count = Arc::clone(&reads);
        let frame_count = Arc::clone(&frames);
        let framed_wake = Arc::clone(&framed);
        let watcher = DbWatch::new(
            state.db(),
            SliceStore::new_store(),
            Arc::new(move || {
                frame_count.fetch_add(1, Ordering::SeqCst);
                framed_wake.notify_one();
            }),
            Arc::new(move || {
                read_count.fetch_add(1, Ordering::SeqCst);
                Ok(Slices {
                    mine_keys: Some(vec!["came".into()]),
                    ..Default::default()
                })
            }),
            Arc::new(|| {}),
        )
        .with_wal_watch(false);
        let stop = CancellationToken::new();
        let run_stop = stop.clone();
        let handle = tokio::spawn(async move { watcher.run(run_stop).await });
        NoDb {
            state,
            reads,
            frames,
            framed,
            stop,
            handle,
            dir,
        }
    }

    fn make_db(&self) {
        drop(Store::open_app(&self.state).unwrap());
    }

    async fn end(self) {
        self.stop.cancel();
        self.handle.await.unwrap();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[tokio::test(start_paused = true)]
async fn the_reader_reads_by_itself_once_the_database_appears() {
    let rig = NoDb::start("appears");
    tokio::time::sleep(Duration::from_millis(3500)).await;
    rig.make_db();
    let made = Instant::now();
    tokio::time::timeout(Duration::from_secs(5), rig.framed.notified())
        .await
        .expect("no read within 5 s of the database appearing");
    let took = made.elapsed();
    assert!(took <= Duration::from_secs(1), "{took:?}");
    assert_eq!(rig.reads.load(Ordering::SeqCst), 1);
    assert_eq!(rig.frames.load(Ordering::SeqCst), 1);
    rig.end().await;
}

#[tokio::test(start_paused = true)]
async fn stop_ends_the_reader_while_it_waits_for_the_database() {
    let rig = NoDb::start("stops");
    tokio::time::sleep(Duration::from_millis(1500)).await;
    rig.stop.cancel();
    let NoDb { handle, dir, .. } = rig;
    tokio::time::timeout(Duration::from_secs(2), handle)
        .await
        .expect("the reader did not end within 2 s of stop")
        .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

fn page_reader_lines(work: impl FnOnce(&tokio::runtime::Runtime)) -> Vec<String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .start_paused(true)
        .build()
        .unwrap();
    let ((), lines) = prw_core::log::captured(|| work(&runtime));
    lines
        .into_iter()
        .filter(|line| line.starts_with("page reader:"))
        .collect()
}

#[test]
fn a_failed_start_logs_once_and_logs_again_when_the_database_opens() {
    let lines = page_reader_lines(|runtime| {
        runtime.block_on(async {
            let rig = NoDb::start("logs");
            tokio::time::sleep(Duration::from_millis(3500)).await;
            rig.make_db();
            let _ = tokio::time::timeout(Duration::from_secs(5), rig.framed.notified()).await;
            rig.end().await;
        });
    });
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(
        lines[0].starts_with(
            "page reader: the database could not be opened, trying again every second: "
        ),
        "{lines:?}"
    );
    assert!(lines[0].contains("cannot be opened"), "{lines:?}");
    assert_eq!(lines[1], "page reader: the database opened");
}

#[test]
fn a_start_that_opens_at_once_logs_nothing() {
    let lines = page_reader_lines(|runtime| {
        runtime.block_on(async {
            let rig = NoDb::start("quiet");
            rig.make_db();
            rig.framed.notified().await;
            rig.end().await;
        });
    });
    assert!(lines.is_empty(), "{lines:?}");
}

const AGAIN_WITHIN: Duration = Duration::from_millis(2250);

fn tried_again_in_time(failed: Instant, again: Instant) {
    let after = again - failed;
    assert!(
        after >= 2 * SECOND && after <= AGAIN_WITHIN,
        "the second read came {after:?} after the failed one"
    );
}

#[tokio::test(start_paused = true)]
async fn a_failed_read_is_read_again_two_seconds_later_and_tells_no_fault() {
    let rig = Rig::start("again", false).await;
    let base = rig.reads();
    rig.fail_next(1);
    rig.press.notify_one();
    let failed = rig.read_number(base + 1).await;
    let again = rig
        .next_read_within(10 * SECOND)
        .await
        .expect("no second read after a failed one");
    tried_again_in_time(failed, again);
    rig.pass(10 * SECOND).await;
    assert_eq!(rig.reads(), base + 2);
    assert_eq!(rig.told(), [ReadHealth::Works]);
    rig.end().await;
}

#[tokio::test(start_paused = true)]
async fn two_failed_reads_in_a_row_tell_the_fault_once_and_a_third_tells_nothing() {
    let rig = Rig::start("in-a-row", false).await;
    let base = rig.reads();
    let told = [
        ReadHealth::Works,
        ReadHealth::Failing(format!("read {} broke", base + 2)),
    ];
    rig.fail_next(2);
    rig.press.notify_one();
    rig.read_number(base + 2).await;
    rig.hears(2).await;
    rig.pass(10 * SECOND).await;
    assert_eq!(rig.reads(), base + 2, "a third read with no change");
    assert_eq!(rig.told(), told);

    rig.fail_next(1);
    rig.eyes.mark();
    rig.commit();
    rig.next_read_within(5 * SECOND)
        .await
        .expect("no read after a change");
    rig.pass(10 * SECOND).await;
    assert_eq!(rig.reads(), base + 3);
    assert_eq!(rig.told(), told);
    rig.end().await;
}

#[tokio::test(start_paused = true)]
async fn a_good_read_after_a_told_fault_tells_works_again_once() {
    let rig = Rig::start("works-again", false).await;
    let base = rig.reads();
    rig.fail_next(2);
    rig.press.notify_one();
    rig.read_number(base + 2).await;
    rig.hears(2).await;
    rig.press.notify_one();
    rig.read_number(base + 3).await;
    rig.hears(3).await;
    rig.press.notify_one();
    rig.read_number(base + 4).await;
    rig.pass(SECOND).await;
    assert_eq!(
        rig.told(),
        [
            ReadHealth::Works,
            ReadHealth::Failing(format!("read {} broke", base + 2)),
            ReadHealth::Works
        ]
    );
    rig.end().await;
}

#[tokio::test(start_paused = true)]
async fn a_fault_that_was_not_kept_is_told_again_at_each_failure_until_it_is_kept() {
    let rig = Rig::start("unkept", false).await;
    let base = rig.reads();
    let mut told = vec![
        ReadHealth::Works,
        ReadHealth::Failing(format!("read {} broke", base + 2)),
    ];
    rig.keep_none_of_next(1);
    rig.fail_next(4);
    rig.press.notify_one();
    rig.read_number(base + 2).await;
    rig.hears(2).await;
    rig.pass(10 * SECOND).await;
    assert_eq!(rig.reads(), base + 2, "a third read with no change");
    assert_eq!(rig.told(), told);

    let third = rig.press_and_read().await;
    told.push(ReadHealth::StillFailing(format!("read {third} broke")));
    assert_eq!(rig.told(), told);

    rig.press_and_read().await;
    assert_eq!(rig.told(), told);
    rig.end().await;
}

#[tokio::test(start_paused = true)]
async fn a_good_read_after_a_fault_that_was_never_kept_tells_works_again_once() {
    let rig = Rig::start("never-kept", false).await;
    let base = rig.reads();
    rig.keep_none_of_next(2);
    rig.fail_next(3);
    rig.press.notify_one();
    rig.read_number(base + 2).await;
    rig.hears(2).await;
    let third = rig.press_and_read().await;
    rig.press_and_read().await;
    rig.press_and_read().await;
    assert_eq!(
        rig.told(),
        [
            ReadHealth::Works,
            ReadHealth::Failing(format!("read {} broke", base + 2)),
            ReadHealth::StillFailing(format!("read {third} broke")),
            ReadHealth::Works
        ]
    );
    rig.end().await;
}

#[tokio::test(start_paused = true)]
async fn a_good_icon_read_after_a_told_page_fault_tells_nothing() {
    let (rig, fault) = Rig::start_with_a_told_page_fault_then_an_icon_read("icon-silent").await;
    assert_eq!(rig.told(), [ReadHealth::Works, fault]);
    rig.end().await;
}

#[tokio::test(start_paused = true)]
async fn a_good_page_read_after_an_icon_read_tells_works_again_once() {
    let (rig, fault) = Rig::start_with_a_told_page_fault_then_an_icon_read("icon-then-page").await;
    let base = rig.reads();
    rig.press.notify_one();
    rig.read_number(base + 1).await;
    rig.pass(SECOND).await;
    assert_eq!(rig.told(), [ReadHealth::Works, fault, ReadHealth::Works]);
    rig.end().await;
}

#[tokio::test(start_paused = true)]
async fn a_page_that_fails_again_after_an_icon_read_is_the_same_fault() {
    let (rig, fault) = Rig::start_with_a_told_page_fault_then_an_icon_read("icon-same-fault").await;
    let base = rig.reads();
    rig.fail_next(2);
    rig.eyes.mark();
    rig.read_number(base + 1).await;
    rig.pass(10 * SECOND).await;
    assert_eq!(rig.told(), [ReadHealth::Works, fault]);
    rig.end().await;
}

#[tokio::test(start_paused = true)]
async fn a_read_that_panics_is_read_again_two_seconds_later() {
    let rig = Rig::start("panics", false).await;
    let base = rig.reads();
    rig.panics.store(1, Ordering::SeqCst);
    rig.press.notify_one();
    let failed = rig.read_number(base + 1).await;
    let again = rig
        .next_read_within(10 * SECOND)
        .await
        .expect("no second read after a panic");
    tried_again_in_time(failed, again);
    rig.end().await;
}

#[tokio::test(start_paused = true)]
async fn a_failed_read_hands_over_what_it_read_and_asks_one_frame() {
    let rig = Rig::start("partial", false).await;
    let (base, frames) = (rig.reads(), rig.frames());
    rig.fail_next(1);
    rig.press.notify_one();
    rig.read_number(base + 1).await;
    rig.pass(Duration::from_millis(500)).await;
    assert_eq!(rig.slices.load().mine_keys, Some(vec!["partial".into()]));
    assert_eq!(rig.frames(), frames + 1);
    rig.end().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stop_waits_for_an_in_flight_slice_read_to_finish_before_returning() {
    let dir = fresh_dir("prw-dbwatch-stop-slice");
    let state = StateDir::new(&dir);
    let _app = Store::open_app(&state).unwrap();
    let in_flight = Arc::new(AtomicBool::new(false));
    let release = Arc::new(AtomicBool::new(false));
    let started = Arc::new(Notify::new());
    let reader_in_flight = Arc::clone(&in_flight);
    let reader_release = Arc::clone(&release);
    let reader_started = Arc::clone(&started);
    let watcher = DbWatch::new(
        state.db(),
        SliceStore::new_store(),
        Arc::new(|| {}),
        Arc::new(move || {
            reader_in_flight.store(true, Ordering::SeqCst);
            reader_started.notify_one();
            while !reader_release.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(1));
            }
            reader_in_flight.store(false, Ordering::SeqCst);
            Ok(Slices::default())
        }),
        Arc::new(|| {}),
    )
    .with_wal_watch(false);
    let stop = CancellationToken::new();
    let handle = tokio::spawn(watcher.run(stop.clone()));
    started.notified().await;

    stop.cancel();
    tokio::time::sleep(Duration::from_millis(20)).await;
    let finished_early = handle.is_finished();
    release.store(true, Ordering::SeqCst);
    handle.await.unwrap();

    assert!(!finished_early);
    assert!(!in_flight.load(Ordering::SeqCst));
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stop_waits_for_in_flight_asks_to_finish_before_returning() {
    let dir = fresh_dir("prw-dbwatch-stop-asks");
    let state = StateDir::new(&dir);
    let _app = Store::open_app(&state).unwrap();
    let in_flight = Arc::new(AtomicBool::new(false));
    let release = Arc::new(AtomicBool::new(false));
    let started = Arc::new(Notify::new());
    let asks_in_flight = Arc::clone(&in_flight);
    let asks_release = Arc::clone(&release);
    let asks_started = Arc::clone(&started);
    let watcher = DbWatch::new(
        state.db(),
        SliceStore::new_store(),
        Arc::new(|| {}),
        Arc::new(|| Ok(Slices::default())),
        Arc::new(move || {
            asks_in_flight.store(true, Ordering::SeqCst);
            asks_started.notify_one();
            while !asks_release.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(1));
            }
            asks_in_flight.store(false, Ordering::SeqCst);
        }),
    )
    .with_wal_watch(false);
    let stop = CancellationToken::new();
    let handle = tokio::spawn(watcher.run(stop.clone()));
    started.notified().await;

    stop.cancel();
    tokio::time::sleep(Duration::from_millis(20)).await;
    let finished_early = handle.is_finished();
    release.store(true, Ordering::SeqCst);
    handle.await.unwrap();

    assert!(!finished_early);
    assert!(!in_flight.load(Ordering::SeqCst));
    let _ = std::fs::remove_dir_all(&dir);
}
