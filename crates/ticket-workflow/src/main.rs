mod adapters;
mod app;
mod appclient;
mod buildwords;
mod buttonwords;
mod chatwords;
mod errorwords;
mod fixwords;
mod flowwords;
mod follow;
mod help;
mod installwords;
mod mergewords;
mod notwritten;
mod pushwords;
mod rebasewords;
mod sessions;
mod settingswords;
mod state;
mod ticketwords;
mod updatewords;
mod watchwords;
mod words;

use std::process::ExitCode;

use prw_cli::start::Start;
use prw_core::session::Tool;

use crate::app::App;

fn main() -> ExitCode {
    Start(Tool::TicketWorkflow)
        .main(|state_dir, args, command| App::new(state_dir).run(args, command))
}
