use std::process::ExitCode;

use prw_action::action::Word;
use prw_action::wire::{finish, split_command, Args};
use prw_core::log::Logs;
use prw_core::session::Tool;
use prw_core::spans::Spans;
use prw_store::store::Store;
use prw_store::Role;
use prw_types::binary::Binary;
use prw_types::failure::{usage, Reply};
use prw_types::statedir::StateDir;

use crate::adapters::Adapters;
use crate::front::Front;

pub struct Start(pub Tool);

impl Start {
    pub fn main(self, app: impl FnOnce(StateDir, &Args, &[String]) -> Reply) -> ExitCode {
        prw_adapters::handles::Handles::uninherit_std();
        Binary::set(self.0.binary());
        Adapters::init_notices();
        let raw: Vec<String> = std::env::args_os()
            .skip(1)
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        if let Some(code) = Front::early(&raw) {
            return code;
        }
        finish(self.run(&raw, app))
    }

    fn run(self, raw: &[String], app: impl FnOnce(StateDir, &Args, &[String]) -> Reply) -> Reply {
        let hosts = raw.first().and_then(|first| Word::parse(first)) == Some(Word::Host);
        let (raw, command) = if hosts {
            split_command(raw)
        } else {
            (raw, &[][..])
        };
        let args = Args::parse(raw)?;
        Store::set_process_role(self.role());
        let state_dir = StateDir::find(args.flag("--state-dir")).map_err(usage)?;
        prw_types::uncounted::use_file(state_dir.sleep_spans());
        Spans::over_budget_to(prw_errors::Report::over_budget);
        prw_core::log::save_failed_to(prw_errors::Report::save_failed);
        Logs::new(&state_dir).init();
        prw_errors::Report::release_from(Adapters::running_version);
        app(state_dir, &args, command)
    }

    fn role(&self) -> Role {
        match self.0 {
            Tool::PrWatch => Role::PrWatch,
            Tool::TicketWorkflow => Role::TicketWorkflow,
        }
    }
}
