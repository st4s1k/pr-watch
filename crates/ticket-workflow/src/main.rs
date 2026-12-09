mod acts;
mod adapters;
mod app;
mod appshell;
mod buildwords;
mod buttonwords;
mod chatwords;
#[cfg(feature = "dev")]
mod devchat;
mod errorwords;
mod fixwords;
mod flowwords;
mod follow;
mod help;
mod installwords;
mod mergewords;
mod passwords;
mod processes;
mod pushwords;
mod rebasewords;
mod reviewwords;
mod sessions;
mod settingswords;
mod state;
mod ticketwords;
mod updatewords;
mod watchwords;
mod windowwords;
mod words;

use std::process::ExitCode;

use prw_action::action::Word;
use prw_action::wire::{finish, split_command, Args};
use prw_cli::adapters::Adapters;
use prw_cli::front::Front;
use prw_core::log::Logs;
use prw_core::spans::Spans;
use prw_store::store::Store;
use prw_store::Role;
use prw_types::failure::{usage, Reply};
use prw_types::statedir::StateDir;

use crate::app::App;

#[cfg(feature = "dev")]
fn dev_path(path: &str, home: &str) -> String {
    prw_dev::dockpath::DockPath::fixed(path, home)
}

fn main() -> ExitCode {
    #[cfg(feature = "dev")]
    {
        let path = std::env::var("PATH").unwrap_or_default();
        let home = std::env::var("HOME").unwrap_or_default();
        std::env::set_var("PATH", dev_path(&path, &home));
    }
    Adapters::init_notices();
    let mut args = std::env::args_os();
    let program = args.next();
    let raw = windowwords::WindowWords::as_the_app(
        program.as_deref(),
        args.map(|arg| arg.to_string_lossy().into_owned()).collect(),
    );
    if let Some(code) = Front::early(&raw) {
        return code;
    }
    finish(run(&raw))
}

fn first_is(raw: &[String], word: Word) -> bool {
    raw.first().and_then(|first| Word::parse(first)) == Some(word)
}

fn run(raw: &[String]) -> Reply {
    let (raw, command) = if first_is(raw, Word::Host) {
        split_command(raw)
    } else {
        (raw, &[][..])
    };
    let args = Args::parse(raw)?;
    let role = if args.words().first().copied() == Some("serve") {
        Role::App
    } else {
        Role::TicketWorkflow
    };
    Store::set_process_role(role);
    let state_dir = StateDir::find(args.flag("--state-dir")).map_err(usage)?;
    Spans::over_budget_to(prw_errors::Report::over_budget);
    Logs::new(&state_dir).init();
    prw_errors::Report::release_from(Adapters::running_version);
    App::new(state_dir).run(&args, command)
}

#[cfg(all(test, feature = "dev"))]
#[path = "tests/main_dev.rs"]
mod tests;
