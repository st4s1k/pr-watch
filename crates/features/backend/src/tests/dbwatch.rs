use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use prw_store::asks::{Ask, Asks};
use prw_store::store::Store;
use prw_store::Role;
use prw_types::statedir::StateDir;
use serde_json::json;
use tokio::sync::Notify;

use super::*;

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
