//! `prw cards --json`: the cards of the PRs prw keeps, versioned, for tools outside PR Watch.
use prw_core::wire::{self, Args, Reply};

use crate::app::App;

pub fn run(app: &App, args: &Args) -> Reply {
    let conn = app.open()?;
    let cards = prw_cards::public(app.state_dir(), &conn, app.registry())?;
    Ok(if args.json() {
        wire::json(cards)
    } else {
        format!("{} cards\n", cards["cards"].as_array().map_or(0, Vec::len))
    })
}
