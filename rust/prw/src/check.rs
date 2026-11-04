//! `prw check --once [--json]`: one check of GitHub. What it does is in prw-check.
use std::path::Path;

use prw_core::table::Registry;
use prw_core::wire::{self, usage, Args, Reply};
use prw_core::{clock, paths, store};

pub fn run(state_dir: &Path, registry: &Registry, args: &Args) -> Reply {
    if !args.has("--once") {
        return Err(usage("usage: prw check --once [--json]"));
    }
    let mut conn = store::open(&paths::db(state_dir)).map_err(usage)?;
    let report = prw_check::once(state_dir, registry, &mut conn, clock::now(), &mut |_| {})?;
    Ok(if args.json() {
        wire::json(report.json())
    } else {
        report.text()
    })
}
