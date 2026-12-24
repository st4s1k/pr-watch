use std::time::Duration;

use prw_types::computer::Computer;

pub struct Effort {
    pub own: Option<Duration>,
    pub load: f64,
    pub busy: bool,
}

impl Effort {
    pub fn now(own: Option<Duration>) -> Self {
        Self::at(own, Computer::load(), Computer::cores())
    }

    pub fn at(own: Option<Duration>, load: f64, cores: usize) -> Self {
        Self {
            own,
            load,
            busy: Computer::busy_at(load, cores),
        }
    }
}
