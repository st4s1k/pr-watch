//! A look that finds GitHub or Claude out of reach starts no check; what needs no network still happens: the review
//! passes the drop cut off are paused.
use std::path::Path;

use prw_core::settings;
use prw_core::store::Connection;
use prw_core::table::Registry;
use prw_pr::engine::Ctx;

pub fn pause_cut_passes(state_dir: &Path, registry: &Registry, conn: &mut Connection, now: i64) {
    let mut ctx = Ctx {
        conn,
        reg: registry,
        now,
        auto_push: settings::auto_push(state_dir),
        auto_fix: settings::auto_fix(state_dir),
        auto_merge: settings::auto_merge(state_dir),
    };
    prw_reviews::act::offline(&mut ctx, state_dir);
}
