//! Is Claude Code logged in? The line of Health's tab; the asking (and the 10 minutes it is kept) is `claudenet`'s.
use std::path::Path;

use prw_core::claudenet;

use crate::Problem;

pub fn problem(state_dir: &Path) -> Option<Problem> {
    claudenet::login_problem(state_dir)
        .map(|why| Problem::new("background", format!("Claude Code cannot be used: {why}")))
}
