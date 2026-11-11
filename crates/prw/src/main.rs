//! prw: PR Watch's own commands, one word each. This file only wires: the words are in `words` and `state`, the
//! tables come from the feature crates, and everything that touches the outside is in prw-core.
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

use std::process::ExitCode;

use prw_core::here::Here;
use prw_core::table::Registry;
use prw_core::wire::{finish, split_command, usage, Args, Reply};
use prw_core::{daily, home, log};

fn main() -> ExitCode {
    let raw: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    match raw.split_first() {
        Some((word, rest)) if word == "libfile" => prw_libfile::run(rest),
        // the hook answers at once; a refusal keeps one error record
        Some((word, rest))
            if word == "guard" && rest.first().is_some_and(|arg| arg.starts_with('{')) =>
        {
            prw_guard::hook(&rest[0])
        }
        _ => finish(run(&raw)),
    }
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
    let (raw, command) = match raw.first() {
        Some(word) if word == "host" => split_command(raw),
        _ => (raw, &[][..]),
    };
    let args = Args::parse(raw)?;
    let state_dir = home::state_dir(args.flag("--state-dir")).map_err(usage)?;
    log::init(&state_dir);
    prw_errors::release_from(Here::running_version);
    let words = args.words();
    if args.has("--help") {
        return help::answer(&words);
    }
    match words.as_slice() {
        ["version"] => Ok(words::version(&args)),
        ["db"] => words::db(&state_dir, &args),
        ["paths"] => Ok(words::paths(&state_dir, &args)),
        ["tables"] => Ok(words::tables(&state_dir, &registry(), &args)),
        ["logs", "rotate"] => words::rotate(&state_dir),
        ["logs", "open", name] => follow::open_log(&state_dir, name),
        ["events"] if args.has("--follow") => follow::events(&state_dir),
        ["report", text] => errorwords::report(&state_dir, &args, text, None),
        ["report", text, number] => errorwords::report(&state_dir, &args, text, Some(number)),
        ["errors"] => errorwords::errors(&state_dir, &args),
        ["errors-ack", ids @ ..] => errorwords::acknowledge(&state_dir, &args, ids),
        ["health"] => errorwords::health(&state_dir, &registry(), &args),
        ["daily"] => daily::run(&state_dir, &registry()),
        ["state", rest @ ..] => state::run(&state_dir, &registry(), &args, rest),
        ["check"] => check::run(&state_dir, &registry(), &args),
        ["serve"] => {
            prw_switch::on_start(&state_dir, &registry());
            let kept = state_dir.clone();
            prw_serve::run(
                &state_dir,
                &args,
                registry(),
                Box::new(move || prw_switch::on_listen(&kept)),
            )
        }
        ["cards"] => cards::run(&state_dir, &registry(), &args),
        ["quit"] => prw_serve::quit(&state_dir),
        [word @ ("status" | "run" | "shutdown" | "power-on" | "reopen")] => {
            prw_serve::press(&state_dir, word, args.json())
        }
        ["host", id] => sessions::host(&state_dir, &args, id, command),
        ["attach", id] => sessions::attach(&state_dir, id),
        ["send", id, text @ ..] if !text.is_empty() => {
            sessions::send(&state_dir, id, &text.join(" "))
        }
        ["screen", id] => sessions::screen(&state_dir, &args, id),
        ["sessions"] => sessions::list(&state_dir, &args),
        ["chat", rest @ ..] => chatwords::chat(&state_dir, &args, rest),
        ["sessions", id, rest @ ..] if prw_core::chat::Chat::is_id(id) => {
            chatwords::sessions(&state_dir, &args, id, rest)
        }
        ["ticket-draft", rest @ ..] => chatwords::ticket_draft(&state_dir, rest),
        ["sessions", "start", kind] => sessions::start_job(&state_dir, &args, kind),
        ["event", id, word] => sessions::event(&state_dir, id, word),
        ["session-start"] => sessions::session_start(&state_dir, &registry(), &args),
        ["sessions", "restart", id, text @ ..] => {
            sessions::restart(&state_dir, id, &text.join(" "))
        }
        ["sessions", "tell", pr, text @ ..] if !text.is_empty() => {
            sessions::tell(&state_dir, pr, &text.join(" "))
        }
        ["guard", "words", kind] => prw_guard::kind_words(&args, kind),
        ["checkout", repo, pr] => pushwords::checkout(&state_dir, &registry(), repo, pr),
        ["checkout-keep", repo, pr] => pushwords::checkout_press(
            &state_dir,
            &registry(),
            (repo, pr),
            prw_push::checkout::Press::Keep,
        ),
        ["checkout-throw", repo, pr] => pushwords::checkout_press(
            &state_dir,
            &registry(),
            (repo, pr),
            prw_push::checkout::Press::Throw,
        ),
        ["fixes-staged" | "check-staged", repo, pr] => {
            pushwords::fixes_staged(&state_dir, &registry(), &args, repo, pr)
        }
        ["reply", repo, pr, id, text @ ..] if args.has("--drop") => {
            pushwords::reply_drop(&state_dir, &registry(), (repo, pr, id), text)
        }
        ["reply", repo, pr, id, text @ ..] if !text.is_empty() => pushwords::reply(
            &state_dir,
            &registry(),
            &args,
            (repo, pr, id),
            &text.join(" "),
        ),
        ["pr-edit", key] => pushwords::pr_edit(&state_dir, &registry(), &args, key),
        ["switch", key, name, value] => pushwords::switch(&state_dir, key, name, value),
        ["auto-review-hours", rest @ ..] => settingswords::hours(&state_dir, rest),
        ["notify-test"] => settingswords::notify_test(),
        ["switches", repo, number] => settingswords::pr_switches(&state_dir, &args, repo, number),
        ["config", key] => settingswords::config(&state_dir, key),
        ["rules"] => settingswords::rules(&args),
        ["read", "refs", rest @ ..] => settingswords::read_refs(&state_dir, &args, rest),
        ["read", rest @ ..] => chatwords::read(&state_dir, rest),
        [word, rest @ ..] if settingswords::is_switch(word) => {
            settingswords::switch(&state_dir, word, rest)
        }
        [word @ ("conflicts-solved" | "conflicts-call"), rest @ ..] => {
            rebasewords::run(&state_dir, &registry(), &args, word, rest)
        }
        [word @ ("wait" | "unwait" | "check-call"), rest @ ..] => {
            mergewords::run(&state_dir, &registry(), &args, word, rest)
        }
        ["review", rest @ ..] => passwords::run(&state_dir, &registry(), &args, rest),
        [word, rest @ ..] if reviewwords::answers(word) => {
            reviewwords::run(&state_dir, &registry(), word, &args, rest)
        }
        [word, rest @ ..] if fixwords::answers(word) => {
            fixwords::run(&state_dir, &registry(), &args, word, rest)
        }
        ["update", rest @ ..] => updatewords::run(&state_dir, &args, rest),
        ["writing", "check", paths @ ..] => prw_writing::run(paths),
        ["install"] if args.has("--old-files") => installwords::old_files(&state_dir, &args),
        ["install"] if args.has("--switch") => installwords::switch(&state_dir, &registry(), &args),
        ["install"] => installwords::install(&state_dir, &args),
        ["uninstall"] => installwords::uninstall(&state_dir, &args),
        ["setup"] => installwords::setup(&state_dir),
        ["tickets"] => tickets::run(&state_dir, &args),
        [word, rest @ ..] if ticketwords::answers(word) => {
            ticketwords::run(&state_dir, &registry(), &args, word, rest)
        }
        ["jira", rest @ ..] => prw_jira::run(&state_dir, &args, rest),
        ["ticketboard", rest @ ..] => prw_ticketboard::run(&state_dir, rest),
        ["watch", rest @ ..] => watchwords::run(&state_dir, rest),
        ["mac-waits"] => prw_guard::mac_waits(&state_dir, &args),
        _ => Err(usage(help::unknown(&words))),
    }
}
