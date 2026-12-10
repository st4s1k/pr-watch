mod app;
mod help;

use std::process::ExitCode;

use prw_cli::start::Start;
use prw_core::session::Tool;

use crate::app::ReviewApp;

fn main() -> ExitCode {
    Start(Tool::PrWatch).main(|state_dir, args, _| ReviewApp::new(state_dir).run(args))
}
