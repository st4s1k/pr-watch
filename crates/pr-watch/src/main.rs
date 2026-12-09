mod app;
mod help;

use std::process::ExitCode;

use prw_action::wire::{finish, Args};
use prw_cli::adapters::Adapters;
use prw_cli::front::Front;
use prw_core::log::Logs;
use prw_core::spans::Spans;
use prw_store::store::Store;
use prw_store::Role;
use prw_types::failure::{usage, Reply};
use prw_types::statedir::StateDir;

use crate::app::ReviewApp;

fn main() -> ExitCode {
    Adapters::init_notices();
    let raw: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    if let Some(code) = Front::early(&raw) {
        return code;
    }
    finish(run(&raw))
}

fn run(raw: &[String]) -> Reply {
    let args = Args::parse(raw)?;
    Store::set_process_role(Role::PrWatch);
    let state_dir = StateDir::find(args.flag("--state-dir")).map_err(usage)?;
    Spans::over_budget_to(prw_errors::Report::over_budget);
    Logs::new(&state_dir).init();
    prw_errors::Report::release_from(Adapters::running_version);
    ReviewApp::new(state_dir).run(&args)
}
