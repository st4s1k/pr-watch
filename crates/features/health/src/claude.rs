//! Is Claude Code logged in? The line of Health's tab; the asking (and the 10 minutes it is kept) is `claudenet`'s.
use std::path::Path;

use prw_core::claudenet;

use crate::Problem;

const OTHER_FIX: &str = "Open Logs.";

pub fn problem(state_dir: &Path) -> Option<Problem> {
    claudenet::login_problem(state_dir).map(|why| {
        let problem = Problem::new("background", format!("Claude Code cannot be used: {why}"));
        // A login fixes only a logout Claude itself reports; any other failure points to the log.
        if claudenet::is_logged_out(&why) {
            problem
        } else {
            problem.with_fix(OTHER_FIX)
        }
    })
}
