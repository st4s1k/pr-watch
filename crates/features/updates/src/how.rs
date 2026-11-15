//! Who started an update: it starts the actions.log line and says whether a failure is quiet.

/// Who started the update.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum How {
    /// The Update button, or `prw update apply`.
    Update,
    /// The automatic update, tried between checks.
    Auto,
}

impl How {
    /// The first word of the actions.log line.
    pub fn word(self) -> &'static str {
        match self {
            How::Update => "update",
            How::Auto => "auto-update",
        }
    }

    /// An automatic update's failure is not shown at once: it is tried again.
    pub fn quiet(self) -> bool {
        self == How::Auto
    }
}
