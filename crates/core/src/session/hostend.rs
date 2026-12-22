use std::time::Duration;

pub struct HostEnd;

impl HostEnd {
    pub const STOP_GRACE: Duration = Duration::from_millis(1500);
    pub const OUTPUT_DRAIN: Duration = Duration::from_secs(1);
    const CLEAN_UP: Duration = Duration::from_millis(500);
    pub const LIMIT: Duration = Self::STOP_GRACE
        .saturating_add(Self::OUTPUT_DRAIN)
        .saturating_add(Self::CLEAN_UP);
}
