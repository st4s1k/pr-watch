//! `App::check`: one check of GitHub, the one `prw check --once [--json]` asks for. What it does is in prw-check.
use prw_check::Report;
use prw_core::wire::{self, usage, Args, Failure, Reply};
use prw_core::{clock, paths, store};

use super::App;

impl App {
    /// One check, now, on the app's own database.
    fn check(&self) -> Result<Report, Failure> {
        let mut conn = store::open(&paths::db(&self.state_dir)).map_err(usage)?;
        prw_check::once(
            &self.state_dir,
            &self.registry,
            &mut conn,
            clock::now(),
            &mut |_| {},
        )
    }

    /// `prw check --once [--json]`: the check, told as text or as JSON.
    pub(super) fn check_once(&self, args: &Args) -> Reply {
        if !args.has("--once") {
            return Err(usage("usage: prw check --once [--json]"));
        }
        let report = self.check()?;
        Ok(if args.json() {
            wire::json(report.json())
        } else {
            report.text()
        })
    }
}
