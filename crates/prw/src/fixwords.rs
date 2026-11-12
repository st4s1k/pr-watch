//! The words of the fix session: `prw open | ack | settled | your-call | change | claim | unclaim | now | net-failed |
//! post-replies | waiting | threads | resolve` (and the old `not-mine`, `comment` and `change-done`, which only say what
//! replaced them). The call is parsed in prw-core (`Fix`); here they print the answer, one line each; what
//! they do is in prw-fix (`threads` and `resolve` are a review session's, in prw-reviews).
use std::path::Path;

use prw_core::action::{Fix, Parsed, Word};
use prw_core::prkey::PrKey;
use prw_core::settings::Repo;
use prw_core::table::Registry;
use prw_core::wire::{refused, usage, Args, Failure, Reply};
use prw_core::{clock, paths, settings, store};
use prw_fix::settled::{Close, Outcome, Place};
use prw_fix::{claim, comments, hand, items, report};
use prw_pr::engine::Ctx;
use prw_pr::request::PullRequest;
use prw_push::waiting as push_waiting;
use prw_reviews::session;

/// The repo prw watches that `name` names.
pub fn watched(state_dir: &Path, name: &str) -> Result<Repo, Failure> {
    settings::repo_called(state_dir, name)
        .ok_or_else(|| refused(format!("{name} is not a repo prw watches")))
}

fn open(state_dir: &Path) -> Result<store::Connection, Failure> {
    store::open(&paths::db(state_dir)).map_err(usage)
}

/// Do one word of the fix session. A call in a wrong shape says its line once the db is open, as it always did.
pub fn run(state_dir: &Path, registry: &Registry, args: &Args, said: Parsed<Fix>) -> Reply {
    let mut conn = open(state_dir)?;
    let mut ctx = Ctx {
        conn: &mut conn,
        reg: registry,
        now: clock::now(),
        auto_push: settings::auto_push(state_dir),
        auto_fix: settings::auto_fix(state_dir),
        auto_merge: settings::auto_merge(state_dir),
    };
    match said? {
        Fix::Open(pr) => items::open(&ctx, &pr.to_string()),
        Fix::Ack { pr, ids } => items::ack(&mut ctx, &pr.to_string(), ids),
        Fix::Settled {
            pr,
            ids,
            outcome,
            why,
        } => settled(&mut ctx, state_dir, &pr, ids, outcome, why, args),
        Fix::YourCall { pr, id, why } => {
            comments::your_call(&mut ctx, &pr, (id, why), args.flag("--reply"))
        }
        Fix::Change { pr, what } => hand::change(
            &mut ctx,
            state_dir,
            &pr,
            (what, args.flag("--why"), args.flag("--finding")),
        ),
        Fix::Claim(pr) => claim::take(&mut ctx, &pr),
        Fix::Unclaim(pr) => claim::give_back(&mut ctx, &pr),
        Fix::NetFailed { pr, step, error } => report::net_failed(&mut ctx, &pr, step, error),
        Fix::PostReplies(pr) => report::post_replies(&mut ctx, state_dir, &pr),
        Fix::Waiting(pr) => waiting(&ctx, &pr.to_string()),
        Fix::Threads(pr) => session::threads(&watched(state_dir, pr.repo())?, &pr),
        Fix::Resolve { repo, thread } => session::resolve(&watched(state_dir, repo)?, thread),
        Fix::Now(doing) => now(&mut ctx, args, doing),
        Fix::Gone(word) => Err(refused(gone(word))),
    }
}

/// The old words answer one line that names the new word, and do nothing.
fn gone(word: Word) -> String {
    if word == Word::Comment {
        format!("{}, or prw your-call <id> <why>", items::GONE)
    } else {
        items::GONE.to_string()
    }
}

/// `prw settled <repo> <pr> <ids> <outcome> ["<why>"] [--reply <text>] [--folder <path> | --diff <file>]`.
fn settled(
    ctx: &mut Ctx,
    state_dir: &Path,
    pr: &PrKey,
    ids: &str,
    outcome: &str,
    why: &str,
    args: &Args,
) -> Reply {
    let place = match (args.flag("--folder"), args.flag("--diff")) {
        (Some(_), Some(_)) => {
            return Err(usage(
                "say where the fix is with --folder or --diff, not both",
            ))
        }
        (_, Some(file)) => Place::Diff(file),
        (folder, None) => Place::Folder(folder),
    };
    let close = Close {
        outcome: Outcome::parse(outcome)?,
        why,
        reply: args.flag("--reply"),
        place,
    };
    close.settle(ctx, state_dir, pr, ids)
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

/// `prw now <repo> <pr> <text> [--waits <what> --on <who>]`, `prw now <KEY> <text>`, or either with `--clear`. A
/// call with no text says its usage line last: the session and the two flags are checked first.
fn now(ctx: &mut Ctx, args: &Args, doing: Parsed<&str>) -> Reply {
    let session = std::env::var("PR_WATCH_BACKGROUND")
        .map_err(|_| refused("prw now is for a session PR Watch started"))?;
    let waits = match (args.flag("--waits"), args.flag("--on")) {
        (Some(what), Some(who)) => Some((what, who)),
        (None, None) => None,
        _ => return Err(usage("--waits and --on go together")),
    };
    report::now(ctx, &session, doing?, waits)
}
