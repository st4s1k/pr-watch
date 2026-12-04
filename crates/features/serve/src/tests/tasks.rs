use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use super::*;

#[tokio::test]
async fn stop_tells_each_task_to_quit_and_waits_for_it_to_end() {
    let (quit, mut heard) = watch::channel(false);
    let mut tasks = Tasks::new(quit);
    let ended = Arc::new(AtomicBool::new(false));
    let marked = Arc::clone(&ended);
    tasks.spawn(async move {
        let _ = heard.changed().await;
        tokio::time::sleep(Duration::from_millis(50)).await;
        marked.store(true, Ordering::SeqCst);
    });
    tasks.stop(Duration::from_secs(5)).await;
    assert!(ended.load(Ordering::SeqCst));
}

#[tokio::test]
async fn a_task_that_does_not_quit_is_aborted_once_the_wait_is_over() {
    let (quit, _heard) = watch::channel(false);
    let mut tasks = Tasks::new(quit);
    let held = Arc::new(());
    let inside = Arc::clone(&held);
    tasks.spawn(async move {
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
