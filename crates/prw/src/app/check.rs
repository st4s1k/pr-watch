//! `App::check`: one check of GitHub, for `prw check --once [--json]` and for the loop of `prw serve`. What it does is
//! in prw-check.
use prw_core::wire::{self, usage, Args, Failure, Reply};
use prw_core::{clock, paths, store};
use prw_pr::check::{Check, Progress, Report};

use super::App;

impl Check for App {
    /// One check, now, on the app's own database.
    fn check(&self, progress: &mut dyn FnMut(Progress)) -> Result<Report, Failure> {
        let mut conn = store::open(&paths::db(&self.state_dir)).map_err(usage)?;
        prw_check::once(
            &self.state_dir,
            &self.registry,
            &mut conn,
            clock::now(),
            progress,
        )
    }

    /// The review passes the drop cut off are paused. A database that does not open is left for the next check.
    fn offline(&self) {
        if let Ok(mut conn) = store::open(&paths::db(&self.state_dir)) {
            prw_check::pause_cut_passes(&self.state_dir, &self.registry, &mut conn, clock::now());
        }
    }
}

impl App {
    /// `prw check --once [--json]`: the check, told as text or as JSON.
    pub(super) fn check_once(&self, args: &Args) -> Reply {
        if !args.has("--once") {
            return Err(usage("usage: prw check --once [--json]"));
        }
        let report = self.check(&mut |_| {})?;
        Ok(if args.json() {
            wire::json(report.json())
        } else {
            report.text()
        })
    }
}
