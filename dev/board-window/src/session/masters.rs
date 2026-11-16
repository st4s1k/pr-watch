// Which master switches are on, and what a lane's pick counts as while they are.
use crate::reader::settings::Source;

/// Which master switches are on
#[derive(Clone, Copy, Default)]
pub struct Masters {
    pub api: bool,
    pub agy: bool,
}

impl Masters {
    /// A pick as it counts now: the subscription while its master switch is off
    pub fn in_effect(self, pick: Source) -> &'static str {
        match pick {
            Source::Api if self.api => "api",
            Source::Antigravity if self.agy => "antigravity",
            _ => "subscription",
        }
    }
}
