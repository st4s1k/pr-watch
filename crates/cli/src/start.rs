use std::process::ExitCode;

use prw_action::action::Word;
use prw_action::wire::{finish, split_command, Args};
use prw_core::log::{Logs, OrLog};
use prw_core::session::Tool;
use prw_core::spans::Spans;
use prw_store::store::Store;
use prw_store::Role;
use prw_types::binary::Binary;
use prw_types::failure::Reply;
use prw_types::statedir::StateDir;

use crate::adapters::Adapters;
use crate::front::Front;
use crate::help::{Help, WordList};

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

    pub(crate) fn early_info(&self, raw: &[String]) -> Option<Reply> {
        let slices: Vec<&str> = raw.iter().map(String::as_str).collect();
        match slices.as_slice() {
            ["--version" | "-V"] => Some(Ok(format!(
                "{} {}\n",
                self.0.binary(),
                Adapters::running_version()
            ))),
            ["--help" | "-h" | "help"] => Some(
                Help {
                    list: WordList::for_tool(self.0),
                    words: &[],
                }
                .answer(),
            ),
            ["--help" | "-h" | "help", word] | [word, "--help" | "-h"]
                if !word.starts_with('-') =>
            {
                Some(
                    Help {
                        list: WordList::for_tool(self.0),
                        words: &[word],
                    }
                    .answer(),
                )
            }
            _ => None,
        }
    }

    fn run(self, raw: &[String], app: impl FnOnce(StateDir, &Args, &[String]) -> Reply) -> Reply {
        if let Some(reply) = self.early_info(raw) {
            return reply;
        }
        let hosts = raw.first().and_then(|first| Word::parse(first)) == Some(Word::Host);
        let (raw, command) = if hosts {
            split_command(raw)
        } else {
            (raw, &[][..])
        };
        let args = Args::parse(raw)?;
        Store::set_process_role(self.role());
        let state_dir = args.state_dir()?;
        Spans::over_budget_to(prw_errors::Report::over_budget);
        prw_core::log::save_failed_to(prw_errors::Report::save_failed);
        Logs::new(&state_dir).init();
        prw_types::uncounted::read_from(&state_dir.sleep_spans()).or_log("read of the sleep spans");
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

#[cfg(test)]
#[path = "tests/start.rs"]
mod tests;
