mod acts;
mod app;
mod appshell;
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

use std::path::Path;
use std::process::ExitCode;

use prw_core::action::Word;
use prw_core::here::Here;
use prw_core::log::Logs;
use prw_core::statedir::StateDir;
use prw_core::wire::{finish, split_command, usage, Args, Reply};

use crate::app::App;

fn main() -> ExitCode {
    let mut args = std::env::args_os();
    let program = args.next();
    let raw = windowwords::WindowWords::as_the_app(
        program.as_deref(),
        args.map(|arg| arg.to_string_lossy().into_owned()).collect(),
    );
    let rest = raw.get(1..).unwrap_or_default();
    if first_is(&raw, Word::Libfile) {
        return prw_libfile::run(rest);
    }
    match rest.first() {
        Some(limits) if first_is(&raw, Word::Guard) && limits.starts_with('{') => {
            prw_guard::hook(limits, in_cache_usage)
        }
        _ => finish(run(&raw)),
    }
}

fn in_cache_usage(path: &str, home: &str, dir: &Path) -> Option<&'static str> {
    prw_libfile::in_a_cache(path, home, dir).then_some(prw_libfile::USAGE)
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
    let state_dir = StateDir::find(args.flag("--state-dir")).map_err(usage)?;
    Logs::new(&state_dir).init();
    prw_errors::Report::release_from(Here::running_version);
    App::new(state_dir).run(&args, command)
}
