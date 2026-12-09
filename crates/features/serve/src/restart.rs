use prw_core::programs::Programs;
use prw_core::session::Tool;
use prw_types::statedir::StateDir;
use prw_types::window::Window;

use crate::error::Restart;

pub struct NextServe<'a> {
    state_dir: &'a StateDir,
    programs: &'a dyn Programs,
}

impl<'a> NextServe<'a> {
    pub fn of(state_dir: &'a StateDir, programs: &'a dyn Programs) -> Self {
        Self {
            state_dir,
            programs,
        }
    }

    pub fn start(&self, reopen: Option<Window>) -> Result<(), Restart> {
        let mut args = vec![
            "serve".into(),
            "--state-dir".into(),
            self.state_dir.display().to_string(),
            "--restarted".into(),
        ];
        if let Some(window) = reopen {
            args.push("--reopen".into());
            args.push(window.word().into());
        }
        self.programs
            .prw(Tool::TicketWorkflow, &args)
            .map(|_| ())
            .map_err(Restart::NotStarted)
    }
}
