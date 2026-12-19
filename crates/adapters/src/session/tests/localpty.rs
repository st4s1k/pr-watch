use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Clone, Debug)]
struct FakeKiller {
    kills: Arc<AtomicUsize>,
}

impl ChildKiller for FakeKiller {
    fn kill(&mut self) -> std::io::Result<()> {
        self.kills.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    fn clone_killer(&self) -> Box<dyn ChildKiller + Send + Sync> {
        Box::new(self.clone())
    }
}

#[test]
fn stop_process_skips_killing_after_child_already_exited() {
    let signal = Arc::new((Mutex::new(true), Condvar::new()));
    let kills = Arc::new(AtomicUsize::new(0));
    let mut killer = FakeKiller {
        kills: Arc::clone(&kills),
    };
    let killed = LiveTab::stop_process(&signal, Some(999_999_999), &mut killer);
    assert!(!killed);
    assert_eq!(kills.load(Ordering::SeqCst), 0);
}

#[test]
fn stop_process_kills_running_child() {
    let signal = Arc::new((Mutex::new(false), Condvar::new()));
    let kills = Arc::new(AtomicUsize::new(0));
    let mut killer = FakeKiller {
        kills: Arc::clone(&kills),
    };
    let killed = LiveTab::stop_process(&signal, None, &mut killer);
    assert!(killed);
    assert_eq!(kills.load(Ordering::SeqCst), 1);
}
