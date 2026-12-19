#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    In,
    Out,
    Unknown,
}

impl Standing {
    pub fn is_in(self) -> bool {
        self == Standing::In
    }

    pub fn is_out(self) -> bool {
        self == Standing::Out
    }
}
