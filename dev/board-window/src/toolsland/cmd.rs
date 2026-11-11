// `prw-dev run tools-land <land|park|settle>`: the tools runner's check, landing, park and the clone's take of main, by hand.
// The tools loop calls the same three in its own process (loops/toolsworld.rs).
use super::world::Real;
use super::{land, park_item, settle_live};
use std::path::Path;

/// The words after `tools-land`, for the help and a wrong call
pub const ARGS: &str = "land <item> <branch> | park <item> <branch> <why> | settle";

/// Exit 0 when done, parked too; 2 for a wrong call. The runner is the tools runner, whatever started it
pub fn main(tools: &Path, args: &[String]) -> i32 {
    std::env::set_var("LANE", "tools");
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let mut w = Real::at(tools);
    match words.as_slice() {
        ["land", item, branch] => land(&mut w, item, branch),
        ["park", item, branch, why] => park_item(&mut w, item, branch, why),
        ["settle"] => settle_live(&mut w),
        _ => {
            eprintln!("usage: prw-dev run tools-land {ARGS}");
            return 2;
        }
    }
    0
}
