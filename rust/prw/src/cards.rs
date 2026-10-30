//! `prw cards --json`: the cards of the PRs prw keeps, versioned, for tools outside PR Watch.
use std::path::Path;

use prw_core::table::Registry;
use prw_core::wire::{self, usage, Args, Reply};
use prw_core::{paths, store};

pub fn run(state_dir: &Path, registry: &Registry, args: &Args) -> Reply {
    let conn = store::open(&paths::db(state_dir)).map_err(usage)?;
    let cards = prw_cards::public(state_dir, &conn, registry)?;
    Ok(if args.json() {
        wire::json(cards)
    } else {
        format!("{} cards\n", cards["cards"].as_array().map_or(0, Vec::len))
    })
}
