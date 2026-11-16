// How a ship ended.

/// How a ship ended: on main, parked (the queue goes on), held (Bugs are queued, or its item changed: the branch
/// is kept, the item is neither shipped nor parked), or the runner stops: unpushed (main moved and the item does not replay
/// over it) or stopping (anything else)
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shipped {
    Shipped,
    Parked,
    Held,
    Unpushed,
    Stopping,
}

impl Shipped {
    /// The word in the answer file
    pub fn word(self) -> &'static str {
        match self {
            Shipped::Shipped => "shipped",
            Shipped::Parked => "parked",
            Shipped::Held => "held",
            Shipped::Unpushed => "unpushed",
            Shipped::Stopping => "stopping",
        }
    }

    /// The command's exit status: 0 shipped, 2 parked, 1 held back, not pushed or stopping
    pub fn exit(self) -> i32 {
        match self {
            Shipped::Shipped => 0,
            Shipped::Parked => 2,
            _ => 1,
        }
    }
}
