//! Who owns a PR's Fixing: the fix session while the PR's Auto-fix is on, you while it is off (the fix session never
//! starts then, so nothing but you can move the PR on).
use prw_core::table::{Owner, StateDef};
use prw_core::wire::Failure;
use prw_core::{keep, store::Connection};

use crate::engine::PR;

/// The switch of each card (`auto_fix`).
pub const SWITCH: &str = "auto_fix";

/// Auto-fix on for `key`: the global switch and the card's own, which is off until its owner flips it.
pub fn on(conn: &Connection, global: bool, key: &str) -> Result<bool, Failure> {
    Ok(global && keep::switch(conn, key, SWITCH)?.unwrap_or(false))
}

/// True when the PR `key` in `state` is in Fixing with Auto-fix off: the open work waits for you.
pub fn yours(conn: &Connection, global: bool, key: &str, state: &str) -> bool {
    state == "fixing" && !on(conn, global, key).unwrap_or(true)
}

/// The state as this one PR lives it: in `tbl`'s Fixing with Auto-fix off you own it, with no time limit.
pub fn lived(conn: &Connection, global: bool, tbl: &str, key: &str, def: StateDef) -> StateDef {
    if tbl == PR && yours(conn, global, key, def.id) {
        StateDef {
            owner: Owner::You,
            limit: None,
            ..def
        }
    } else {
        def
    }
}
