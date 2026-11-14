//! What the My PRs band asks of the cards: the band of a status and what a press on a row keeps.
//! The server hands over the functions, so these pages never depend on the cards' crate.
use serde_json::Value;

/// A card's kept fold by its key ("orders#12"), none when its row was never pressed.
pub type Kept<'a> = &'a dyn Fn(&str) -> Option<Value>;

/// The cards' words these pages call, each a plain function.
#[derive(Clone, Copy)]
pub struct Cards {
    /// The band of a status at a time: `{count, counts, writes, cards}`.
    pub band: fn(&Value, Kept, i64) -> Value,
    /// Whether the status has a card of this key.
    pub has: fn(&Value, &str) -> bool,
}
