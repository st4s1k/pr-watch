#[derive(Clone, Copy, PartialEq, Eq)]
pub enum How {
    Update,
    Auto,
}

impl How {
    pub fn word(self) -> &'static str {
        match self {
            How::Update => "update",
            How::Auto => "auto-update",
        }
    }

    pub fn quiet(self) -> bool {
        self == How::Auto
    }
}
