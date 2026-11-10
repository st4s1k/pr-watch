//! The words of the fix session: `prw open | ack | not-mine | reply | comment | change | change-done | claim | unclaim |
//! now | net-failed | post-replies | waiting | threads | resolve`. They parse the call and print the answer, one line each; what
//! they do is in prw-fix (`threads` and `resolve` are a review session's, in prw-reviews).
use prw_core::prkey::PrKey;
use std::path::Path;

use prw_core::settings::Repo;
use prw_core::table::Registry;
use prw_core::wire::{refused, usage, Args, Failure, Reply};
use prw_core::{clock, paths, settings, store};
use prw_fix::{claim, comments, hand, items, report};
use prw_pr::engine::Ctx;
use prw_pr::request::PullRequest;
use prw_push::{number, waiting as push_waiting};
use prw_reviews::session;

/// True for the words this file answers.
pub fn answers(word: &str) -> bool {
    [
        "open",
        "ack",
        "not-mine",
        "comment",
        "change",
        "change-done",
        "claim",
        "unclaim",
        "now",
        "net-failed",
        "post-replies",
        "waiting",
        "threads",
        "resolve",
    ]
    .contains(&word)
}

/// The repo prw watches that `name` names.
pub fn watched(state_dir: &Path, name: &str) -> Result<Repo, Failure> {
    settings::repo_called(state_dir, name)
        .ok_or_else(|| refused(format!("{name} is not a repo prw watches")))
}

fn open(state_dir: &Path) -> Result<store::Connection, Failure> {
    store::open(&paths::db(state_dir)).map_err(usage)
}

/// Run `word` with the PR it names; `rest` are the words after `<repo> <pr>`.
pub fn run(
    state_dir: &Path,
    registry: &Registry,
    args: &Args,
    word: &str,
    words: &[&str],
) -> Reply {
    let mut conn = open(state_dir)?;
    let mut ctx = Ctx {
        conn: &mut conn,
        reg: registry,
        now: clock::now(),
        auto_push: settings::auto_push(state_dir),
        auto_fix: settings::auto_fix(state_dir),
        auto_merge: settings::auto_merge(state_dir),
    };
    if word == "now" {
        return now(&mut ctx, args, words);
    }
    if word == "resolve" {
        return resolve(state_dir, words);
    }
    let [repo, pr, rest @ ..] = words else {
        return Err(usage(format!("usage: prw {word} <repo> <pr> ...")));
    };
    let on = (*repo, number(pr)?);
    let folder = args.flag("--folder");
    let key = PrKey::new(*repo, on.1).to_string();
    match (word, rest) {
        ("open", []) => items::open(&ctx, &key),
        ("ack", ids) => items::ack(&mut ctx, &key, ids),
        ("not-mine", [why, ids @ ..]) => items::not_mine(&mut ctx, &key, why, ids),
        ("comment", [thread, say, why]) => comments::comment(
            &mut ctx,
            on,
            thread,
            say,
            why,
            (args.flag("--reply"), folder),
        ),
        ("change", [what]) => hand::change(
            &mut ctx,
            state_dir,
            on,
            (what, args.flag("--why"), args.flag("--finding")),
        ),
        ("change-done", [id, did]) => hand::done(
            &mut ctx,
            state_dir,
            on,
            (id, did),
            (folder, args.has("--no-code")),
        ),
        ("claim", []) => claim::take(&mut ctx, on),
        ("unclaim", []) => claim::give_back(&mut ctx, on),
        ("net-failed", [step, error]) => report::net_failed(&mut ctx, on, step, error),
        ("post-replies", []) => report::post_replies(&mut ctx, state_dir, on),
        ("waiting", []) => waiting(&ctx, &key),
        ("threads", []) => session::threads(&watched(state_dir, repo)?, on.1),
        _ => Err(usage(format!(
            "that is not how prw {word} is written: see prw guard words fix"
        ))),
    }
}

/// `prw waiting <repo> <pr>`: one line for each write the PR still has to post or push, from the owner of each; nothing is written.
fn waiting(ctx: &Ctx, key: &str) -> Reply {
    PullRequest::load(ctx, key)?;
    let mut lines = push_waiting::lines(ctx.conn, key)?;
    lines.extend(prw_reviews::pass_end_waiting(ctx, key));
    if lines.is_empty() {
        lines.push("nothing waits".into());
    }
    Ok(lines.join("\n") + "\n")
}

/// `prw resolve <repo> <thread id>`: the session resolves a thread it fixed. PR Watch never resolves one itself.
fn resolve(state_dir: &Path, words: &[&str]) -> Reply {
    let [repo, thread] = words else {
        return Err(usage("usage: prw resolve <repo> <thread id>"));
    };
    session::resolve(&watched(state_dir, repo)?, thread)
}

/// `prw now <repo> <pr> <text> [--waits <what> --on <who>]`, `prw now <KEY> <text>`, or either with `--clear`.
fn now(ctx: &mut Ctx, args: &Args, words: &[&str]) -> Reply {
    let session = std::env::var("PR_WATCH_BACKGROUND")
        .map_err(|_| refused("prw now is for a session PR Watch started"))?;
    let text = match words {
        _ if args.has("--clear") => "",
        [_, pr, text] if number(pr).is_ok() => text,
        [_, text] => text,
        _ => "",
    };
    let waits = match (args.flag("--waits"), args.flag("--on")) {
        (Some(what), Some(who)) => Some((what, who)),
        (None, None) => None,
        _ => return Err(usage("--waits and --on go together")),
    };
    if text.is_empty() && !args.has("--clear") {
        return Err(usage(
            "usage: prw now <repo> <pr> \"<doing>\" [--waits <what> --on <who>] | --clear",
        ));
    }
    report::now(ctx, &session, text, waits)
}
