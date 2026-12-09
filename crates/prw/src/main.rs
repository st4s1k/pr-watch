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
mod places;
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

use prw_action::action::Word;
use prw_action::wire::{finish, split_command, Args};
use prw_adapters::notify::HostNotifier;
use prw_core::log::Logs;
use prw_core::spans::Spans;
use prw_types::failure::{usage, Reply};
use prw_types::statedir::StateDir;

use crate::app::App;
use crate::places::Places;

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
    prw_errors::Report::notices_through(std::sync::Arc::new(HostNotifier));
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
    if first_is(&raw, Word::Guard) {
        match rest {
            [flag, word, limits] if flag == "--cli" => {
                let cli = prw_core::cli::Cli::parse(word).unwrap_or(prw_core::cli::Cli::Claude);
                return prw_guard::hook_for(
                    cli,
                    limits,
                    in_cache_usage,
                    Places::locate,
                    is_tracked,
                );
            }
            [limits] if limits.starts_with('{') => {
                return prw_guard::hook_for(
                    prw_core::cli::Cli::Claude,
                    limits,
                    in_cache_usage,
                    Places::locate,
                    is_tracked,
                );
            }
            _ => {}
        }
    }
    finish(run(&raw))
}

fn in_cache_usage(path: &str, home: &str, dir: &Path) -> Option<&'static str> {
    prw_libfile::in_a_cache(path, home, dir).then_some(prw_libfile::USAGE)
}

fn is_tracked(script: &Path) -> bool {
    let (Some(folder), Some(name)) = (script.parent(), script.file_name()) else {
        return false;
    };
    let name = name.to_string_lossy();
    adapters::Adapters::git_tracks(folder, &name)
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
    Spans::over_budget_to(prw_errors::Report::over_budget);
    Logs::new(&state_dir).init();
    prw_errors::Report::release_from(adapters::Adapters::running_version);
    App::new(state_dir).run(&args, command)
}

#[cfg(all(test, feature = "dev"))]
#[path = "tests/main_dev.rs"]
mod tests;
