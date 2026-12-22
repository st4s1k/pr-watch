#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reset {
    Named(i64),
    Guessed(i64),
}

impl Reset {
    pub fn at(self) -> i64 {
        match self {
            Reset::Named(at) | Reset::Guessed(at) => at,
        }
    }
}
