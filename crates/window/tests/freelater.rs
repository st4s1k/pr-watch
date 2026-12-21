use prw_window::freelater::FreeLater;
use std::sync::mpsc::{self, Sender};
use std::thread::{self, ThreadId};
use std::time::Duration;

struct Probe(Sender<ThreadId>);

impl Drop for Probe {
    fn drop(&mut self) {
        let _ = self.0.send(thread::current().id());
    }
}

#[test]
fn a_value_handed_over_is_freed_on_another_thread() {
    let (send, freed_on) = mpsc::channel();

    FreeLater::hand(Probe(send));

    let freed_on = freed_on.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_ne!(freed_on, thread::current().id());
}
