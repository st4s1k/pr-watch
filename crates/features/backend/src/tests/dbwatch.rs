use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use prw_store::asks::{Ask, Asks};
use prw_store::store::{Db, Store};
use prw_store::Role;
use prw_types::statedir::StateDir;
use serde_json::json;
use tokio::sync::{watch, Notify};
use tokio::task::JoinHandle;

use super::*;
use crate::eyes::Eyes;

#[tokio::test(start_paused = true)]
async fn dbwatch_polls_at_200ms_reads_slices_into_arcswap_and_repaints_only_on_diff() {
    let dir = std::env::temp_dir().join(format!("prw-dbwatch-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let state = StateDir::new(&dir);
    let app_db = Store::open_app(&state).unwrap();
    let cli_db = Store::open_cli(&state, Role::PrWatch).unwrap();

    let slices = Slices::new_store();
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
        vec![("status", json!({"asks": count}))]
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
    assert_eq!(slices.load().status, json!({"asks": 0}));

    tokio::time::advance(Duration::from_millis(190)).await;
    tokio::task::yield_now().await;
    assert_eq!(repaints.load(Ordering::SeqCst), 1);

    Asks::on(&cli_db)
        .enqueue(Ask::Status, &json!({}), "2026-12-09T00:00:00Z")
        .unwrap();

    tokio::time::advance(Duration::from_millis(20)).await;
    repainted.notified().await;
    assert_eq!(slices.load().status, json!({"asks": 1}));
    assert_eq!(repaints.load(Ordering::SeqCst), 2);
    assert!(asks_seen.load(Ordering::SeqCst) >= 2);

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

    let slices = Slices::new_store();
    let reads = Arc::new(AtomicUsize::new(0));
    let scanned = Arc::new(Notify::new());
    let read_count = Arc::clone(&reads);
    let scanned_wake = Arc::clone(&scanned);

    let reader: SliceReader = Arc::new(move || {
        read_count.fetch_add(1, Ordering::SeqCst);
        scanned_wake.notify_one();
        vec![("status", json!({"idle": true}))]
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
        prw_sessions::pulse::Pulse::new(
            &mut app_db,
            &state,
            &sessions,
            &programs,
            &claude,
            &notifier,
            None,
        )
        .run();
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
    asks: Arc<AtomicUsize>,
    frames: Arc<AtomicUsize>,
    held: Arc<AtomicBool>,
    eyes: Eyes,
    checking: watch::Sender<bool>,
    press: Arc<Notify>,
    news: Arc<Notify>,
    cli: Db,
    stop: CancellationToken,
    handle: JoinHandle<()>,
    dir: std::path::PathBuf,
}

impl Rig {
    async fn start(name: &str, held: bool) -> Rig {
        let dir = std::env::temp_dir().join(format!("prw-dbwatch-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let state = StateDir::new(&dir);
        let _app = Store::open_app(&state).unwrap();
        let cli = Store::open_cli(&state, Role::PrWatch).unwrap();
        let reads = Arc::new(AtomicUsize::new(0));
        let asks = Arc::new(AtomicUsize::new(0));
        let frames = Arc::new(AtomicUsize::new(0));
        let held = Arc::new(AtomicBool::new(held));
        let eyes = Eyes::on_tokio_clock(Duration::from_secs(2));
        let (checking, listening) = watch::channel(false);
        let press = Arc::new(Notify::new());
        let news = Arc::new(Notify::new());
        let (read_count, read_held) = (Arc::clone(&reads), Arc::clone(&held));
        let reader: SliceReader = Arc::new(move || {
            read_count.fetch_add(1, Ordering::SeqCst);
            while read_held.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(1));
            }
            vec![("status", json!({"same": true}))]
        });
        let (ask_count, frame_count) = (Arc::clone(&asks), Arc::clone(&frames));
        let watcher = DbWatch::new(
            state.db(),
            Slices::new_store(),
            Arc::new(move || {
                frame_count.fetch_add(1, Ordering::SeqCst);
            }),
            reader,
            Arc::new(move || {
                ask_count.fetch_add(1, Ordering::SeqCst);
            }),
        )
        .with_wal_watch(false)
        .with_wake(Arc::clone(&press))
        .with_news(Arc::clone(&news))
        .with_eyes(eyes.clone())
        .with_checking(listening);
        let stop = CancellationToken::new();
        let run_stop = stop.clone();
        let handle = tokio::spawn(async move { watcher.run(run_stop).await });
        let rig = Rig {
            reads,
            asks,
            frames,
            held,
            eyes,
            checking,
            press,
            news,
            cli,
            stop,
            handle,
            dir,
        };
        rig.pass(Duration::from_secs(3)).await;
        rig
    }

    async fn pass(&self, span: Duration) {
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

    fn commit(&self) {
        Asks::on(&self.cli)
            .enqueue(Ask::Status, &json!({}), "2026-12-17T00:00:00Z")
            .unwrap();
    }

    fn check(&self, running: bool) {
        self.checking.send_replace(running);
    }

    fn reads(&self) -> usize {
        self.reads.load(Ordering::SeqCst)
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
async fn out_of_sight_in_a_check_five_commits_read_nothing_until_the_check_ends() {
    let rig = Rig::start("hidden-five", false).await;
    let base = rig.reads();
    rig.check(true);
    for _ in 0..4 {
        rig.commit();
        rig.pass(SECOND).await;
        assert_eq!(rig.reads(), base);
    }
    rig.commit();
    rig.check(false);
    rig.pass(SECOND).await;
    assert_eq!(rig.reads(), base + 1);
    rig.pass(Duration::from_secs(5)).await;
    assert_eq!(rig.reads(), base + 1);
    rig.end().await;
}

#[tokio::test(start_paused = true)]
async fn out_of_sight_with_no_check_a_commit_reads_at_once() {
    let rig = Rig::start("hidden-idle", false).await;
    let base = rig.reads();
    rig.commit();
    rig.pass(Duration::from_millis(400)).await;
    assert_eq!(rig.reads(), base + 1);
    rig.end().await;
}

#[tokio::test(start_paused = true)]
async fn in_sight_in_a_check_every_commit_reads() {
    let rig = Rig::start("seen-check", false).await;
    let base = rig.reads();
    rig.check(true);
    for round in 1..=3 {
        rig.eyes.mark();
        rig.commit();
        rig.pass(SECOND).await;
        assert_eq!(rig.reads(), base + round);
    }
    rig.end().await;
}

#[tokio::test(start_paused = true)]
async fn a_frame_after_old_parts_reads_at_once_before_the_check_ends() {
    let rig = Rig::start("looked", false).await;
    let base = rig.reads();
    rig.check(true);
    rig.commit();
    rig.pass(SECOND).await;
    assert_eq!(rig.reads(), base);
    rig.eyes.mark();
    rig.pass(Duration::from_millis(300)).await;
    assert_eq!(rig.reads(), base + 1);
    rig.end().await;
}

#[tokio::test(start_paused = true)]
async fn a_check_that_never_ends_reads_once_30_seconds_after_the_first_commit() {
    let rig = Rig::start("net", false).await;
    let base = rig.reads();
    rig.check(true);
    rig.commit();
    rig.pass(Duration::from_secs(10)).await;
    rig.commit();
    rig.pass(Duration::from_secs(10)).await;
    rig.commit();
    rig.pass(Duration::from_secs(9)).await;
    assert_eq!(rig.reads(), base);
    rig.pass(Duration::from_secs(2)).await;
    assert_eq!(rig.reads(), base + 1);
    rig.end().await;
}

#[tokio::test(start_paused = true)]
async fn a_press_in_a_hidden_check_reads_at_once_and_the_end_adds_no_second_read() {
    let rig = Rig::start("press", false).await;
    let base = rig.reads();
    rig.check(true);
    rig.commit();
    rig.pass(SECOND).await;
    rig.press.notify_one();
    rig.pass(Duration::from_millis(300)).await;
    assert_eq!(rig.reads(), base + 1);
    rig.check(false);
    rig.pass(Duration::from_secs(2)).await;
    assert_eq!(rig.reads(), base + 1);
    rig.end().await;
}

#[tokio::test(start_paused = true)]
async fn a_commit_in_a_hidden_check_runs_the_asks_and_asks_for_a_frame_but_reads_nothing() {
    let rig = Rig::start("asks", false).await;
    let (reads, asks, frames) = (rig.reads(), rig.asks(), rig.frames());
    rig.check(true);
    rig.commit();
    rig.pass(Duration::from_millis(400)).await;
    assert_eq!(rig.asks(), asks + 1);
    assert!(rig.frames() > frames);
    assert_eq!(rig.reads(), reads);
    rig.end().await;
}

#[tokio::test(start_paused = true)]
async fn a_read_in_flight_when_a_hidden_check_commits_is_not_followed_by_another_until_the_end() {
    let rig = Rig::start("flight", true).await;
    let base = rig.reads();
    rig.check(true);
    rig.commit();
    rig.pass(SECOND).await;
    rig.held.store(false, Ordering::SeqCst);
    rig.pass(Duration::from_secs(3)).await;
    assert_eq!(rig.reads(), base);
    rig.check(false);
    rig.pass(SECOND).await;
    assert_eq!(rig.reads(), base + 1);
    rig.end().await;
}

#[tokio::test(start_paused = true)]
async fn a_job_end_without_a_commit_reads_at_the_check_end_or_at_once_with_no_check() {
    let rig = Rig::start("job", false).await;
    let base = rig.reads();
    rig.check(true);
    rig.news.notify_one();
    rig.pass(SECOND).await;
    assert_eq!(rig.reads(), base);
    rig.check(false);
    rig.pass(SECOND).await;
    assert_eq!(rig.reads(), base + 1);
    rig.news.notify_one();
    rig.pass(Duration::from_millis(300)).await;
    assert_eq!(rig.reads(), base + 2);
    rig.end().await;
}

#[tokio::test(start_paused = true)]
async fn a_check_end_with_nothing_old_and_no_commit_reads_nothing() {
    let rig = Rig::start("quiet-end", false).await;
    let base = rig.reads();
    rig.check(true);
    rig.pass(Duration::from_secs(5)).await;
    rig.check(false);
    rig.pass(Duration::from_secs(2)).await;
    assert_eq!(rig.reads(), base);
    rig.end().await;
}
