//! prw: PR Watch's own commands, one word each. This file only wires: a call is parsed once into an `Action`
//! (prw-core), `act` does it by one call on the file that owns its words, the tables come from the feature crates,
//! and everything that touches the outside is in prw-core.
mod cards;
mod chatwords;
mod check;
mod errorwords;
mod fixwords;
mod flowwords;
mod follow;
mod help;
mod installwords;
mod mergewords;
mod passwords;
mod pushwords;
mod rebasewords;
mod reviewwords;
mod sessions;
mod settingswords;
mod state;
mod tickets;
mod ticketwords;
mod updatewords;
mod watchwords;
mod words;

use std::path::Path;
use std::process::ExitCode;

use prw_core::action::{Action, Word};
use prw_core::here::Here;
use prw_core::table::Registry;
use prw_core::wire::{finish, split_command, usage, Args, Reply};
use prw_core::{daily, home, log};
use prw_push::checkout::Press;

fn main() -> ExitCode {
    let raw: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    let rest = raw.get(1..).unwrap_or_default();
    if first_is(&raw, Word::Libfile) {
        return prw_libfile::run(rest);
    }
    match rest.first() {
        // the hook answers at once; a refusal keeps one error record
        Some(limits) if first_is(&raw, Word::Guard) && limits.starts_with('{') => {
            prw_guard::hook(limits)
        }
        _ => finish(run(&raw)),
    }
}

/// Is the first word of the call `word`?
fn first_is(raw: &[String], word: Word) -> bool {
    raw.first().and_then(|first| Word::parse(first)) == Some(word)
}

/// The tables of every feature.
fn registry() -> Registry {
    let mut registry = Registry::default();
    prw_pr::register(&mut registry);
    prw_tickets::register(&mut registry);
    prw_sessions::register(&mut registry);
    prw_reviews::register(&mut registry);
    registry
}

fn run(raw: &[String]) -> Reply {
    // only `prw host <id> -- <command>` takes a command after `--`; after any other word it starts paths
    // (`prw read refs grep <pattern> <repo> -- <path>`)
    let (raw, command) = if first_is(raw, Word::Host) {
        split_command(raw)
    } else {
        (raw, &[][..])
    };
    let args = Args::parse(raw)?;
    let state_dir = home::state_dir(args.flag("--state-dir")).map_err(usage)?;
    log::init(&state_dir);
    prw_errors::release_from(Here::running_version);
    let words = args.words();
    if args.has("--help") {
        return help::answer(&words);
    }
    match (Action::parse(&words, &args), words.as_slice()) {
        (Some(action), _) => act(&state_dir, &args, command, action),
        // the switches are the settings' own words, `<id>-on` and `<id>-off`
        (None, [word, rest @ ..]) if settingswords::is_switch(word) => {
            settingswords::switch(&state_dir, word, rest)
        }
        (None, _) => Err(usage(help::unknown(&words))),
    }
}

/// Do one action: each arm is one call on the file that owns its words.
fn act(state_dir: &Path, args: &Args, command: &[String], action: Action) -> Reply {
    match action {
        Action::Version => Ok(words::version(args)),
        Action::Db => words::db(state_dir, args),
        Action::Paths => Ok(words::paths(state_dir, args)),
        Action::Tables => Ok(words::tables(state_dir, &registry(), args)),
        Action::State(rest) => state::run(state_dir, &registry(), args, rest),
        Action::Check => check::run(state_dir, &registry(), args),
        Action::LogsRotate => words::rotate(state_dir),
        Action::LogsOpen(name) => follow::open_log(state_dir, name),
        Action::EventsFollow => follow::events(state_dir),
        Action::Report { text, number } => errorwords::report(state_dir, args, text, number),
        Action::Errors => errorwords::errors(state_dir, args),
        Action::ErrorsAck(ids) => errorwords::acknowledge(state_dir, args, ids),
        Action::Health => errorwords::health(state_dir, &registry(), args),
        Action::Daily => daily::run(state_dir, &registry()),
        Action::Serve => serve(state_dir, args),
        Action::Quit => prw_serve::quit(state_dir),
        Action::Press(word) => prw_serve::press(state_dir, word.as_str(), args.json()),
        Action::Cards => cards::run(state_dir, &registry(), args),
        Action::Host(id) => sessions::host(state_dir, args, id, command),
        Action::Attach(id) => sessions::attach(state_dir, id),
        Action::Send { id, text } => sessions::send(state_dir, id, &text.join(" ")),
        Action::Screen(id) => sessions::screen(state_dir, args, id),
        Action::Sessions => sessions::list(state_dir, args),
        Action::ChatSessions { chat, rest } => chatwords::sessions(state_dir, args, chat, rest),
        Action::SessionsStart(kind) => sessions::start_job(state_dir, args, kind),
        Action::SessionsRestart { id, text } => sessions::restart(state_dir, id, &text.join(" ")),
        Action::SessionsTell { pr, text } => sessions::tell(state_dir, pr, &text.join(" ")),
        Action::Chat(rest) => chatwords::chat(state_dir, args, rest),
        Action::TicketDraft(rest) => chatwords::ticket_draft(state_dir, rest),
        Action::ReadRefs(rest) => settingswords::read_refs(state_dir, args, rest),
        Action::Read(rest) => chatwords::read(state_dir, rest),
        Action::Event { id, word } => sessions::event(state_dir, id, word),
        Action::SessionStart => sessions::session_start(state_dir, &registry(), args),
        Action::GuardWords(kind) => prw_guard::kind_words(args, kind),
        Action::MacWaits => prw_guard::mac_waits(state_dir, args),
        Action::Checkout { repo, pr } => pushwords::checkout(state_dir, &registry(), repo, pr),
        Action::CheckoutKeep { repo, pr } => {
            pushwords::checkout_press(state_dir, &registry(), (repo, pr), Press::Keep)
        }
        Action::CheckoutThrow { repo, pr } => {
            pushwords::checkout_press(state_dir, &registry(), (repo, pr), Press::Throw)
        }
        Action::FixesStaged { repo, pr } => {
            pushwords::fixes_staged(state_dir, &registry(), args, repo, pr)
        }
        Action::Reply { repo, pr, id, text } => pushwords::reply(
            state_dir,
            &registry(),
            args,
            (repo, pr, id),
            &text.join(" "),
        ),
        Action::ReplyDrop { repo, pr, id, text } => {
            pushwords::reply_drop(state_dir, &registry(), (repo, pr, id), text)
        }
        Action::PrEdit(key) => pushwords::pr_edit(state_dir, &registry(), args, key),
        Action::Switch { key, name, value } => pushwords::switch(state_dir, key, name, value),
        Action::Conflict(word, rest) => rebasewords::run(state_dir, &registry(), args, word, rest),
        Action::Fix(word, rest) => fixwords::run(state_dir, &registry(), args, word, rest),
        Action::ReviewQueue(word, rest) => {
            reviewwords::run(state_dir, &registry(), word, args, rest)
        }
        Action::Review(rest) => passwords::run(state_dir, &registry(), args, rest),
        Action::Merge(word, rest) => mergewords::run(state_dir, &registry(), args, word, rest),
        Action::Jira(rest) => prw_jira::run(state_dir, args, rest),
        Action::Ticketboard(rest) => prw_ticketboard::run(state_dir, rest),
        Action::Tickets => tickets::run(state_dir, args),
        Action::Ticket(word, rest) => ticketwords::run(state_dir, &registry(), args, word, rest),
        Action::NotifyTest => settingswords::notify_test(),
        Action::AutoReviewHours(rest) => settingswords::hours(state_dir, rest),
        Action::Switches { repo, number } => {
            settingswords::pr_switches(state_dir, args, repo, number)
        }
        Action::Config(key) => settingswords::config(state_dir, key),
        Action::Rules => settingswords::rules(args),
        Action::InstallOldFiles => installwords::old_files(state_dir, args),
        Action::InstallSwitch => installwords::switch(state_dir, &registry(), args),
        Action::Install => installwords::install(state_dir, args),
        Action::Uninstall => installwords::uninstall(state_dir, args),
        Action::Setup => installwords::setup(state_dir),
        Action::Watch(rest) => watchwords::run(state_dir, rest),
        Action::Update(rest) => updatewords::run(state_dir, args, rest),
        Action::WritingCheck(paths) => prw_writing::run(paths),
    }
}

/// `prw serve`: the page's server, with the switch's steps before it starts and once it listens.
fn serve(state_dir: &Path, args: &Args) -> Reply {
    prw_switch::on_start(state_dir, &registry());
    let kept = state_dir.to_path_buf();
    prw_serve::run(
        state_dir,
        args,
        registry(),
        Box::new(move || prw_switch::on_listen(&kept)),
    )
}
