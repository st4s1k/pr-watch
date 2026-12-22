#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leave {
    Quit,
    Restart,
}

impl Leave {
    pub const fn reason(self) -> &'static str {
        match self {
            Leave::Quit => "prw quit / api",
            Leave::Restart => "stuck check",
        }
    }
}
