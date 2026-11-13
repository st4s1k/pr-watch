//! Settings › Usage. With `usage.read` on, your plan's numbers (`reading`), PR Watch's share of them (`share`, counted
//! from the Claude Code logs of its sessions in `units`) and the limits of Settings (`limits`, the pure numbers) that
//! hold a pass before it starts (`hold`); `answer` is GET /api/usage. Nothing here touches the plan with the read off.
pub mod answer;
mod chart;
mod chartwords;
pub mod hold;
pub mod limits;
pub mod reading;
pub mod series;
pub mod share;
mod store;
pub mod units;
pub mod week;
mod words;

pub use words::TURN_ON;
mod zigzag;

pub use share::Pass;
