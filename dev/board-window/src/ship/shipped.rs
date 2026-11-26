#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shipped {
    Shipped,
    Parked,
    Held,
    Unpushed,
    Stopping,
}

impl Shipped {
    pub fn word(self) -> &'static str {
        match self {
            Shipped::Shipped => "shipped",
            Shipped::Parked => "parked",
            Shipped::Held => "held",
            Shipped::Unpushed => "unpushed",
            Shipped::Stopping => "stopping",
        }
    }

    pub fn exit(self) -> i32 {
        match self {
            Shipped::Shipped => 0,
            Shipped::Parked => 2,
            _ => 1,
        }
    }
}
