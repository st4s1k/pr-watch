use std::sync::mpsc::sync_channel;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use prw_dev::discard::Discard;

struct OverflowProbe(Arc<std::sync::Mutex<Vec<thread::ThreadId>>>);

impl Drop for OverflowProbe {
    fn drop(&mut self) {
        self.0.lock().unwrap().push(thread::current().id());
    }
}

struct Blocker {
    entered: std::sync::mpsc::SyncSender<()>,
    release: std::sync::mpsc::Receiver<()>,
}

impl Drop for Blocker {
    fn drop(&mut self) {
        let _ = self.entered.try_send(());
        let _ = self.release.recv_timeout(Duration::from_secs(5));
    }
}

#[test]
fn full_discard_drops_overflow_inline_without_blocking() {
    let discard = Discard::with_capacity(1);
    let (entered_tx, entered_rx) = sync_channel::<()>(1);
    let (release_tx, release_rx) = sync_channel::<()>(1);
    let caller_id = thread::current().id();
    let overflow_threads = Arc::new(std::sync::Mutex::new(Vec::new()));

    discard.later(Blocker {
        entered: entered_tx,
        release: release_rx,
    });
    entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();

    discard.later(0u8);

    let started = Instant::now();
    discard.later(OverflowProbe(Arc::clone(&overflow_threads)));
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "later() must not block when discard channel is full"
    );

    assert_eq!(*overflow_threads.lock().unwrap(), vec![caller_id]);
    let _ = release_tx.send(());
}
