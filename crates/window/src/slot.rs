use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Slot {
    LeftTop,
    RightTop,
    LeftBottom,
    RightBottom,
}

impl Slot {
    pub const ALL: [Slot; 4] = [
        Slot::LeftTop,
        Slot::RightTop,
        Slot::LeftBottom,
        Slot::RightBottom,
    ];
}
