//! The words of what prw does to a PR's branch: `prw checkout`, `prw fixes-staged`, `prw reply`, `prw pr-edit`, `prw switch`. They
//! parse the call and print the answer; what they do is in prw-push.
use std::path::Path;

use prw_core::github::Edit;
use prw_core::prkey::PrKey;
use prw_core::table::Registry;
use prw_core::wire::{self, refused, usage, Args, Reply};
use prw_core::{clock, keep, paths, settings, store};
use prw_fix::items::Fix;
use prw_pr::engine::Ctx;
use prw_push::predit::{Ask, Edited};
use prw_push::{checkout, fixes, note, number};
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

pub fn checkout(state_dir: &Path, registry: &Registry, repo: &str, pr: &str) -> Reply {
    let mut conn = open(state_dir)?;
    let ctx = ctx(state_dir, &mut conn, registry);
    let folder = checkout::run(&ctx, state_dir, &PrKey::new(repo, number(pr)?))?;
    Ok(format!("{}\n", folder.display()))
}

/// `prw checkout-keep` and `prw checkout-throw`: the unsaved changes of a PR's checkout that no session works in.
pub fn checkout_press(
    state_dir: &Path,
    registry: &Registry,
    (repo, pr): (&str, &str),
    how: checkout::Press,
) -> Reply {
    let mut conn = open(state_dir)?;
    let ctx = ctx(state_dir, &mut conn, registry);
    let folder = checkout::press(&ctx, state_dir, &PrKey::new(repo, number(pr)?), how)?;
    Ok(format!("{}\n", folder.display()))
}

pub fn fixes_staged(
    state_dir: &Path,
    registry: &Registry,
    args: &Args,
    repo: &str,
    pr: &str,
) -> Reply {
    let note = args.flag("--note").map(note::read).transpose()?;
    let mut conn = open(state_dir)?;
    let mut ctx = ctx(state_dir, &mut conn, registry);
    let staged = fixes::run(
        &mut ctx,
        state_dir,
        &PrKey::new(repo, number(pr)?),
        (args.flag("--folder"), note.as_deref()),
        prw_reviews::private_review_on(state_dir, repo),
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
    (repo, pr, id): (&str, &str, &str),
    text: &str,
) -> Reply {
    let fix = match (args.flag("--folder"), args.flag("--diff")) {
        (None, None) if args.has("--description") => Some(Fix::Description),
        (_, _) if args.has("--description") => return Err(usage(
            "a finding about the description is made true by `prw pr-edit`: say --description alone",
        )),
        (Some(_), Some(_)) => {
            return Err(usage(
                "say where the fix is with --folder or --diff, not both",
            ))
        }
        (Some(folder), None) => Some(Fix::Folder(folder)),
        (None, Some(file)) => Some(Fix::Diff(file)),
        (None, None) => None,
    };
    let mut conn = open(state_dir)?;
    let mut ctx = ctx(state_dir, &mut conn, registry);
    let on = PrKey::new(repo, number(pr)?);
    if fix.is_some_and(|fix| matches!(fix, Fix::Description))
        && !Edited(&on.to_string()).is_kept(ctx.conn)
    {
        return Err(refused(
            "the description is not edited yet: run `prw pr-edit <repo#number> --body-file <file>` (or `--title`), then say --description",
        ));
    }
    // the ids of one answer, comma between: each gets it
    let said: Reply = id
        .split(',')
        .map(|id| prw_fix::items::reply(&mut ctx, &on, (id, text), fix))
        .collect();
    if said.is_ok() && matches!(fix, Some(Fix::Description)) {
        Edited(&on.to_string()).used(ctx.conn);
    }
    said
}

/// `prw pr-edit <repo#number> [--title <text>] [--body-file <file>] [--base <branch>]`: a session asks PR Watch to edit
/// its PR.
pub fn pr_edit(state_dir: &Path, registry: &Registry, args: &Args, key: &str) -> Reply {
    let session = std::env::var("PR_WATCH_BACKGROUND")
        .map_err(|_| refused("prw pr-edit is for a session PR Watch started"))?;
    let pr: PrKey = key.parse()?;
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
        session: &session,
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
    (repo, pr, id): (&str, &str, &str),
    text: &[&str],
) -> Reply {
    if !text.is_empty() {
        return Err(usage(
            "say --drop alone: it takes back the draft, it writes none",
        ));
    }
    let mut conn = open(state_dir)?;
    let mut ctx = ctx(state_dir, &mut conn, registry);
    prw_push::reply::discard(&mut ctx, &PrKey::new(repo, number(pr)?), id)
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
