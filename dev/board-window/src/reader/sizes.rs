// An item's size and kind (the item files' `size` and `kind`), in the order a queue takes them: a size S, M, L or XL, a kind
// bug, parity, behaviour, feature, docs or polish. Twin of the lists in devboard/hooks/reader/item.ts and order.ts.
use serde::{Deserialize, Serialize};

/// An item's size; an XL takes an L's turn, after the L's
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Size {
    S,
    M,
    L,
    XL,
}

impl Size {
    /// The size as the item file and the board write it: "S"
    pub fn word(self) -> &'static str {
        match self {
            Size::S => "S",
            Size::M => "M",
            Size::L => "L",
            Size::XL => "XL",
        }
    }
}

/// An item's kind, in the order a size takes them: bug, parity, behaviour, feature, docs, polish
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Bug,
    Parity,
    Behaviour,
    Feature,
    Docs,
    Polish,
}

impl Kind {
    /// The kind as the item file and the board write it: "bug"
    pub fn word(self) -> &'static str {
        match self {
            Kind::Bug => "bug",
            Kind::Parity => "parity",
            Kind::Behaviour => "behaviour",
            Kind::Feature => "feature",
            Kind::Docs => "docs",
            Kind::Polish => "polish",
        }
    }
}
