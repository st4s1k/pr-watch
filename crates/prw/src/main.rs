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

use std::path::Path;
use std::process::ExitCode;

use prw_action::action::Word;
use prw_action::wire::{finish, split_command, Args};
use prw_core::here::Here;
use prw_core::log::Logs;
use prw_types::failure::{usage, Reply};
use prw_types::statedir::StateDir;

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
    if first_is(&raw, Word::Guard) {
        match rest {
            [flag, word, limits] if flag == "--cli" => {
                let cli = prw_core::cli::Cli::parse(word).unwrap_or(prw_core::cli::Cli::Claude);
                return prw_guard::hook_for(cli, limits, in_cache_usage, place_of, is_tracked);
            }
            [limits] if limits.starts_with('{') => {
                return prw_guard::hook_for(
                    prw_core::cli::Cli::Claude,
                    limits,
                    in_cache_usage,
                    place_of,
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

fn place_of(path: &Path) -> Option<prw_guard::Place> {
    let state_dir = StateDir::find(None).ok()?;
    let real =
        |folder: &Path| std::fs::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf());
    let target = real(path);
    let holds = |folder: &Path| target.starts_with(real(folder));
    prw_settings::refs::RefRepos::of(&state_dir)
        .folders()
        .into_iter()
        .find_map(|(folder, name)| holds(Path::new(&folder)).then_some(prw_guard::Place::Ref(name)))
        .or_else(|| holds(&state_dir.checkouts()).then_some(prw_guard::Place::Checkouts))
        .or_else(|| holds(&state_dir.tickets()).then_some(prw_guard::Place::TicketNotes))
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
    Logs::new(&state_dir).init();
    prw_errors::Report::release_from(Here::running_version);
    App::new(state_dir).run(&args, command)
}
