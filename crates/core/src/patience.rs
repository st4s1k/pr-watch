use std::time::Duration;

pub struct Patience {
    limit: Duration,
    poll: Duration,
}

impl Patience {
    pub const RESTART: Patience = Patience {
        limit: Duration::from_secs(30),
        poll: Duration::from_millis(200),
    };

    pub const fn limit(&self) -> Duration {
        self.limit
    }

    pub fn until(&self, mut done: impl FnMut() -> bool, mut pause: impl FnMut(Duration)) -> bool {
        let polls = self.limit.as_millis() / self.poll.as_millis();
        for _ in 0..polls {
            if done() {
                return true;
            }
            pause(self.poll);
        }
        done()
    }
}
