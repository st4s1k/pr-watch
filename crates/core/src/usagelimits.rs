//! The limits Settings › Usage offers, in % of your plan: what PR Watch may use of the week or the 5-hour window (its
//! budget) and where it stops itself. One list for the answer that shows them and the save that checks them.

/// The choices of the limit lists.
pub struct UsageChoices;

impl UsageChoices {
    /// What PR Watch may use: the choices of the budget, besides none.
    pub const SHARES: [i64; 5] = [5, 10, 20, 30, 50];

    /// Where PR Watch stops itself, counting everything you use: the choices, besides off.
    pub const STOPS: [i64; 3] = [70, 80, 90];
}
