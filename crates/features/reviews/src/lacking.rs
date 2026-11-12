//! While Automatic review and background sessions are on, a Claude Code that is not installed is in Errors at each
//! check (a pass cannot start without it); the record closes once it is there or the sessions are off.

use prw_core::session::env;
use prw_core::statedir::StateDir;
use prw_errors::Report;

use crate::rules;

const SOURCE: &str = "background reviews";

pub fn run(state_dir: &StateDir) {
    let rules = rules::read(state_dir);
    if rules.on && rules.background && env::claude().is_err() {
        let mut error = Report::new(
            SOURCE,
            "warning",
            "Background reviews cannot start: Claude Code is not installed",
        );
        error.fix_hint = Some(
            "Install it: ⚙ Settings → Re-run setup → Check, Fix next to Claude Code. Or turn Automatic review off."
                .into(),
        );
        error.recovers = true;
        prw_errors::report(state_dir, &error);
    } else {
        prw_errors::recovered(state_dir, SOURCE);
    }
}
