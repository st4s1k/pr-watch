use std::any::Any;

pub const REASON: &str = "Watching pull requests and tickets";

pub trait Activity {
    fn begin(&self, reason: &str) -> Box<dyn Any>;
}

pub struct Awake {
    _held: Box<dyn Any>,
}

impl Awake {
    pub fn hold(activity: &dyn Activity) -> Self {
        Awake {
            _held: activity.begin(REASON),
        }
    }
}
