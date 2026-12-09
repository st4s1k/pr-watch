use prw_core::notifier::MockNotifier;
use prw_core::spans::Spans;
use prw_pr::check::{Progress, Report};
use prw_types::clock::FixedClock;
use prw_types::failure::{refused, Failure};

use super::*;

struct Refusing;

impl Check for Refusing {
    fn check(&self, _progress: &mut dyn FnMut(Progress)) -> Result<Report, Failure> {
        Err(refused("no check in this test"))
    }

    fn offline(&self) {}
}

#[test]
fn a_check_round_writes_one_span() {
    let dir = std::env::temp_dir().join(format!("prw-round-span-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);
    let (outcome, lines) = Spans::caught(&state_dir, || {
        Outcome::run(
            &state_dir,
            &Refusing,
            &FixedClock(1_800_000_000),
            &MockNotifier::new(),
            None,
        )
    });
    assert!(!outcome.ok);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["span"], "check.round");
    assert_eq!(lines[0]["ok"], false);
}
