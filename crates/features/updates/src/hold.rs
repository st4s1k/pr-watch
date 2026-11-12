//! An automatic update that does not install now and is tried again by itself. Running sessions never hold an update:
//! they go on calling the new `prw`, whose words keep their old forms (the guard's word fixture says so).

use prw_core::statedir::StateDir;
use prw_core::{clock, log};
use serde_json::json;

use crate::saved;

/// An automatic update of `release` that does not install now and is tried again after `after` seconds: `autoWait`
/// (the Update button and its dialog say it), and one actions.log line the first time per release and reason.
pub fn wait_auto(state_dir: &StateDir, release: &str, why: &str, after: i64) {
    let saved = saved::read(state_dir);
    let before = &saved["autoWait"];
    if (before["release"].as_str(), before["why"].as_str()) != (Some(release), Some(why)) {
        log::action(&format!("auto-update of {release} not now: {why}"));
    }
    let now = clock::now();
    saved::remember(
        state_dir,
        json!({"autoResult": null, "autoWait": {"release": release, "why": why, "at": clock::stamp(now),
            "next": clock::stamp(now + after)}}),
    );
}
