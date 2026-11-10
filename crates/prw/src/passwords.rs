//! The words of a review session: `prw review claim|start-pass|heartbeat|threads|resolve|hide|post|end-pass|release|
//! status|conflict-start|conflict-end|checks-start|checks-end|tidy`, and the plan's `ask|answer|searched|limit`. They say what the pass does on GitHub, in the lines the pr-review skill reads; the doing is in
//! prw-reviews.
use std::path::Path;

use prw_core::prkey::PrKey;
use prw_core::settings::{self, Repo};
use prw_core::table::Registry;
use prw_core::wire::{usage, Args, Reply};
use prw_core::{clock, paths, store};
use prw_pr::engine::Ctx;
use prw_push::number;
use prw_reviews::{
    session::{self, Beat},
    Ask,
};

use crate::fixwords::watched;

const USAGE: &str = "prw review <claim|start-pass|heartbeat|ask|answer|searched|limit|threads|resolve|hide|post|end-pass|release|status|self-start|self-end|settle|conflict-start|conflict-end|checks-start|checks-end> <repo> <pr> ..., prw review tidy";

pub fn run(state_dir: &Path, registry: &Registry, args: &Args, rest: &[&str]) -> Reply {
    let mut conn = store::open(&paths::db(state_dir)).map_err(usage)?;
    let mut ctx = Ctx {
        conn: &mut conn,
        reg: registry,
        now: clock::now(),
        auto_push: settings::auto_push(state_dir),
        auto_fix: settings::auto_fix(state_dir),
        auto_merge: settings::auto_merge(state_dir),
    };
    let session_id = std::env::var("PR_WATCH_BACKGROUND").unwrap_or_default();
    let in_session = || {
        Some(session_id.as_str())
            .filter(|id| !id.is_empty())
            .ok_or_else(|| {
                usage("this word runs inside a review session (PR_WATCH_BACKGROUND names it)")
            })
    };
    let repo_of = |name: &str| watched(state_dir, name);
    match rest {
        ["tidy"] => Ok(session::tidy(&mut ctx, state_dir)),
        ["status", repo, pr] => session::status(
            &ctx,
            &PrKey::new(&repo_of(repo)?.name, number(pr)?).to_string(),
        ),
        ["resolve", repo, thread] => session::resolve(&repo_of(repo)?, thread),
        [word, repo, pr, more @ ..] => {
            let repo: Repo = repo_of(repo)?;
            let pr = PrKey::new(&repo.name, number(pr)?);
            on_pr(
                &mut ctx,
                state_dir,
                args,
                (word, &repo, &pr),
                (more, in_session()?),
            )
        }
        _ => Err(usage(format!(
            "that is not how prw review is written: {USAGE}"
        ))),
    }
}

fn on_pr(
    ctx: &mut Ctx,
    state_dir: &Path,
    args: &Args,
    (word, repo, pr): (&str, &Repo, &PrKey),
    (more, id): (&[&str], &str),
) -> Reply {
    match (word, more) {
        ("claim", []) => session::claim_pr(
            ctx,
            state_dir,
            repo,
            pr,
            (id, args.flag("--head"), args.has("--full")),
        ),
        ("start-pass", []) => {
            session::start_pass(ctx, state_dir, repo, pr, (id, args.has("--full")))
        }
        ("heartbeat", []) => session::heartbeat(
            ctx,
            state_dir,
            (repo, pr),
            &Beat {
                session: id,
                step: args.flag("--step"),
                detail: args.flag("--detail"),
                waiting: args.flag("--waiting"),
                skips: args.all("--skip"),
            },
        ),
        ("ask" | "answer" | "searched" | "limit", more) => {
            prw_reviews::plan(ctx.conn, &pr.to_string(), word, more)
        }
        ("threads", []) => session::threads(repo, pr),
        ("hide", [review]) => session::hide(repo, pr, review),
        ("post", [file]) => session::post(ctx, repo, pr, id, file),
        ("release", []) => session::release(ctx, state_dir, repo, (pr, id)),
        ("end-pass", []) => end_pass(ctx, state_dir, args, (repo, pr), id),
        ("settle", [finding, word, texts @ ..]) => {
            prw_reviews::settle::verdict(ctx, &pr.to_string(), id, (finding, word, texts))
        }
        ("self-start", []) => {
            prw_reviews::mine::start(ctx, state_dir, &pr.to_string(), id, |conn, ticket, repo| {
                prw_tickets::review_start_lines(state_dir, conn, ticket, repo)
            })
        }
        ("self-end", []) => prw_reviews::mine::end(
            ctx,
            state_dir,
            &pr.to_string(),
            (id, args.flag("--file")),
            prw_tickets::ask_architect,
        ),
        ("conflict-start", []) => prw_reviews::conflictpass::start(ctx, state_dir, (repo, pr), id),
        ("conflict-end", []) => {
            prw_reviews::conflictpass::end(ctx, state_dir, (repo, pr), (id, args.has("--none")))
        }
        ("checks-start", []) => prw_reviews::checkspass::start(ctx, state_dir, (repo, pr), id),
        ("checks-end", []) => {
            prw_reviews::checkspass::end(ctx, state_dir, (repo, pr), (id, args.has("--none")))
        }
        ("finish", []) => prw_reviews::finish(ctx, state_dir, repo, pr).map(|()| String::new()),
        _ => Err(usage(format!(
            "that is not how prw review {word} is written: {USAGE}"
        ))),
    }
}

fn end_pass(
    ctx: &mut Ctx,
    state_dir: &Path,
    args: &Args,
    (repo, pr): (&Repo, &PrKey),
    id: &str,
) -> Reply {
    let no_mark = args.has("--no-mark");
    let verdict = match (args.flag("--verdict"), no_mark) {
        (Some(verdict), _) => verdict,
        (None, true) => "none",
        (None, false) => {
            return Err(usage(
                "end-pass needs --verdict approve|request|comment|none, or --no-mark",
            ))
        }
    };
    let note = args
        .flag("--note")
        .map(|file| {
            std::fs::read_to_string(file)
                .map_err(|why| usage(format!("{file} cannot be read: {why}")))
        })
        .transpose()?;
    let head = args
        .flag("--head")
        .ok_or_else(|| usage("end-pass needs --head, the head you read"))?;
    prw_reviews::end_pass(
        ctx,
        state_dir,
        repo,
        pr,
        &Ask {
            session: id,
            head,
            verdict,
            note,
            no_mark,
        },
    )
}
