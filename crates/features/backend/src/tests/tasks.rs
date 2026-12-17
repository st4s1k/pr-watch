#![allow(clippy::disallowed_methods)]
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use prw_store::store::Store;

use super::*;

#[tokio::test]
async fn stop_tells_each_task_to_quit_and_waits_for_it_to_end() {
    let cancel = CancellationToken::new();
    let mut tasks = Tasks::new(cancel.clone());
    let ended = Arc::new(AtomicBool::new(false));
    let marked = Arc::clone(&ended);
    tasks.spawn("waiter", async move {
        cancel.cancelled().await;
        tokio::time::sleep(Duration::from_millis(20)).await;
        marked.store(true, Ordering::SeqCst);
    });
    tasks.stop(Duration::from_secs(5)).await;
    assert!(ended.load(Ordering::SeqCst));
}

#[tokio::test]
async fn a_task_that_does_not_quit_is_aborted_once_the_wait_is_over() {
    let mut tasks = Tasks::new(CancellationToken::new());
    let held = Arc::new(());
    let inside = Arc::clone(&held);
    tasks.spawn("stuck", async move {
        std::future::pending::<()>().await;
        drop(inside);
    });
    tokio::time::timeout(
        Duration::from_secs(5),
        tasks.stop(Duration::from_millis(50)),
    )
    .await
    .expect("stop returns once the wait is over");
    for _ in 0..10 {
        tokio::task::yield_now().await;
    }
    assert_eq!(Arc::strong_count(&held), 1);
}

#[tokio::test]
async fn a_panicking_task_is_reported_while_the_others_still_run() {
    let dir = std::env::temp_dir().join(format!("prw-tasks-panic-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let state_dir = StateDir::new(&dir);
    let db = Store::open_app(&state_dir).unwrap();

    let mut tasks = Tasks::new(CancellationToken::new()).with_state_dir(state_dir.clone());
    tasks.spawn("boom", async move {
        panic!("worker exploded");
    });
    let reported = || {
        prw_errors::Record::list(&db, true)
            .unwrap()
            .iter()
            .any(|row| row.message.contains("boom task panicked: worker exploded"))
    };
    let mut turns = 0;
    while !reported() && turns < 1000 {
        tokio::task::yield_now().await;
        turns += 1;
    }

    assert!(reported(), "the panic was not reported while the set ran");

    tasks.stop(Duration::from_secs(5)).await;
    drop(db);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_new_task_clears_the_ended_ones_from_the_set() {
    let mut tasks = Tasks::new(CancellationToken::new());
    for _ in 0..3 {
        let (done, ended) = tokio::sync::oneshot::channel::<()>();
        tasks.spawn("short", async move {
            let _ = done.send(());
        });
        let _ = ended.await;
        for _ in 0..10 {
            tokio::task::yield_now().await;
        }
    }
    tasks.spawn("last", std::future::pending());
    assert_eq!(tasks.set.len(), 1, "only the running task is kept");
    tasks.stop(Duration::from_millis(50)).await;
}
