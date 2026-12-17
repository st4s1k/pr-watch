use std::sync::Arc;
use std::time::Duration;

use prw_types::seen::Seen;
use tokio::sync::Notify;
use tokio::time::Instant;

pub const SEEN_FOR: Duration = Duration::from_secs(2);

#[derive(Clone)]
pub struct Eyes {
    seen: Arc<Seen>,
    looked: Arc<Notify>,
}

impl Eyes {
    pub fn on_tokio_clock(seen_for: Duration) -> Eyes {
        let looked = Arc::new(Notify::new());
        let base = Instant::now();
        let wake = Arc::clone(&looked);
        let seen = Seen::new(
            seen_for,
            Box::new(move || base.elapsed()),
            Box::new(move || wake.notify_one()),
        );
        Eyes {
            seen: Arc::new(seen),
            looked,
        }
    }

    pub fn mark(&self) {
        self.seen.mark();
    }

    pub fn is_seen(&self) -> bool {
        self.seen.is_seen()
    }

    pub async fn looked(&self) {
        self.looked.notified().await;
    }
}
