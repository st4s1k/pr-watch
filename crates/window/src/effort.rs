use std::time::Duration;

use prw_types::computer::Computer;

pub struct Effort {
    pub own: Option<Duration>,
    pub load: f64,
    pub busy: bool,
}

impl Effort {
    pub fn now(own: Option<Duration>) -> Self {
        Self {
            own,
            load: Computer::load(),
            busy: Computer::loaded(),
        }
    }
}
