//! The words of what prw does to a PR's branch: `prw checkout`, `prw fixes-staged`, `prw reply`, `prw pr-edit`, `prw switch`. The
//! PR is parsed in prw-core; here they print the answer; what they do is in prw-push. A number that is none is said
//! where each word read it before: after the db opens, and for `pr-edit` after the session is known.
use std::path::Path;

use prw_core::action::Parsed;
use prw_core::github::Edit;
use prw_core::prkey::PrKey;
use prw_core::table::Registry;
use prw_core::wire::{self, refused, usage, Args, Reply};
use prw_core::{clock, keep, paths, settings, store};
use prw_pr::engine::Ctx;
use prw_push::predit::Ask;
use prw_push::{checkout, fixes, note};
use serde_json::json;

/// The switches a card keeps.
const SWITCHES: [&str; 5] = [
    "auto_push",
    "auto_fix",
    "auto_rebase",
    "auto_merge",
    "solve_conflicts",
];

fn open(state_dir: &Path) -> Result<store::Connection, wire::Failure> {
    store::open(&paths::db(state_dir)).map_err(usage)
}

fn ctx<'a>(state_dir: &Path, conn: &'a mut store::Connection, registry: &'a Registry) -> Ctx<'a> {
    Ctx {
        conn,
        reg: registry,
        now: clock::now(),
        auto_push: settings::auto_push(state_dir),
        auto_fix: settings::auto_fix(state_dir),
        auto_merge: settings::auto_merge(state_dir),
    }
}

pub fn checkout(state_dir: &Path, registry: &Registry, pr: Parsed<PrKey>) -> Reply {
    let mut conn = open(state_dir)?;
    let ctx = ctx(state_dir, &mut conn, registry);
    let folder = checkout::run(&ctx, state_dir, &pr?)?;
    Ok(format!("{}\n", folder.display()))
}

/// `prw checkout-keep` and `prw checkout-throw`: the unsaved changes of a PR's checkout that no session works in.
pub fn checkout_press(
    state_dir: &Path,
    registry: &Registry,
    pr: Parsed<PrKey>,
    how: checkout::Press,
) -> Reply {
    let mut conn = open(state_dir)?;
    let ctx = ctx(state_dir, &mut conn, registry);
    let folder = checkout::press(&ctx, state_dir, &pr?, how)?;
    Ok(format!("{}\n", folder.display()))
}

pub fn fixes_staged(
    state_dir: &Path,
    registry: &Registry,
    args: &Args,
    pr: Parsed<PrKey>,
) -> Reply {
    let note = args.flag("--note").map(note::read).transpose()?;
    let mut conn = open(state_dir)?;
    let mut ctx = ctx(state_dir, &mut conn, registry);
    let pr = pr?;
    let staged = fixes::run(
        &mut ctx,
        state_dir,
        &pr,
        (args.flag("--folder"), note.as_deref()),
        prw_reviews::private_review_on(state_dir, pr.repo()),
    )?;
    Ok(if args.json() {
        let mut body = staged.answer.json();
        body["outcome"] = json!(staged.outcome);
        wire::json(body)
    } else {
        let said = match (staged.outcome, &staged.held) {
            (_, Some(why)) => format!("fixes staged, the push waits: {why}"),
            ("staged", _) => {
                "fixes staged: the review reads them first, or Auto-push is off".to_string()
            }
            ("no_push", _) => {
                "your fix is no commit, nothing is pushed: the item is done and the replies you wrote are posted".to_string()
            }
            ("lease_lost", _) => {
                "fixes staged, someone pushed meanwhile: nothing pushed".to_string()
            }
            _ => "fixes staged and pushed".to_string(),
        };
        format!("{}: {said}\n", staged.answer.key)
    })
}

pub fn reply(
    state_dir: &Path,
    registry: &Registry,
    args: &Args,
    (pr, id): (Parsed<PrKey>, &str),
    text: &str,
) -> Reply {
    if ["--folder", "--diff", "--description"]
        .iter()
        .any(|flag| args.has(flag))
    {
        return Err(refused(prw_fix::items::GONE));
    }
    let mut conn = open(state_dir)?;
    let mut ctx = ctx(state_dir, &mut conn, registry);
    let on = pr?;
    // the ids of one answer, comma between: each gets it
    id.split(',')
        .map(|id| prw_fix::items::reply(&mut ctx, &on, (id, text)))
        .collect()
}

/// `prw pr-edit <repo#number> [--title <text>] [--body-file <file>] [--base <branch>]`: a session asks PR Watch to edit
/// its PR: one PR Watch started, or from a plain shell the session of yours that holds the PR.
pub fn pr_edit(state_dir: &Path, registry: &Registry, args: &Args, pr: Parsed<PrKey>) -> Reply {
    let session = std::env::var("PR_WATCH_BACKGROUND").ok();
    let pr = pr?;
    for flag in ["--title", "--body-file", "--base"] {
        if args.has(flag) && args.flag(flag).is_none() {
            return Err(usage(format!("{flag} needs a value")));
        }
    }
    let mut conn = open(state_dir)?;
    let mut ctx = ctx(state_dir, &mut conn, registry);
    Ask {
        ctx: &mut ctx,
        state_dir,
        pr: &pr,
        session: session.as_deref(),
    }
    .run(&Edit {
        title: args.flag("--title"),
        body_file: args.flag("--body-file"),
        base: args.flag("--base"),
    })
}

/// `prw reply <repo> <pr> <id> --drop`: the reply drafted for a teammate's comment is taken back.
pub fn reply_drop(
    state_dir: &Path,
    registry: &Registry,
    (pr, id): (Parsed<PrKey>, &str),
    text: &[&str],
) -> Reply {
    if !text.is_empty() {
        return Err(usage(
            "say --drop alone: it takes back the draft, it writes none",
        ));
    }
    let mut conn = open(state_dir)?;
    let mut ctx = ctx(state_dir, &mut conn, registry);
    prw_push::reply::discard(&mut ctx, &pr?, id)
}

pub fn switch(state_dir: &Path, key: &str, name: &str, value: &str) -> Reply {
    if !SWITCHES.contains(&name) {
        return Err(refused(format!(
            "{name} is not a switch: {}",
            SWITCHES.join(", ")
        )));
    }
    let on =
        match value {
            "on" => true,
            "off" => false,
            _ => return Err(usage(
                "usage: prw switch <repo#pr> auto_push|auto_fix|auto_rebase|auto_merge|solve_conflicts on|off",
            )),
        };
    key.parse::<PrKey>()?;
    keep::put_switch(&mut open(state_dir)?, key, name, on)?;
    Ok(format!("{key}: {name} {value}\n"))
}
