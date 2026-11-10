//! A change the ticket's session hands the PR's fix session (`prw change`), and the fix session's word that it is made
//! (`prw change-done`). The change is an item of the PR; the merge waits for it.
use prw_core::prkey::PrKey;
use std::path::Path;

use prw_core::door::Call;
use prw_core::table::Who;
use prw_core::wire::{refused, Failure};
use prw_core::{checkouts, clock, keep, lent};
use prw_pr::engine::Ctx;
use prw_pr::items::{self, DETAIL, ITEM, OPEN_FINDING};
use prw_pr::moves::{self, WHAT};
use prw_pr::request::PullRequest;
use serde_json::json;

use crate::{fix_job, items as fixes, place, tell};

/// The note of the finding a change is the fix of (key: `<pr>/<h-id>`).
const RIDES: &str = "rides";

/// `prw change <what> [--why <link or a few words>] [--finding <id>]`: the next `h<n>` of the PR, open, told to the session that holds the PR.
/// `--finding` names an open finding the change is the fix of; it is done when the change is.
pub fn change(
    ctx: &mut Ctx,
    state_dir: &Path,
    (repo, number): (&str, u64),
    (what, why, finding): (&str, Option<&str>, Option<&str>),
) -> Result<String, Failure> {
    let key = PrKey::new(repo, number).to_string();
    let pr = PullRequest::load(ctx, &key)?;
    if !pr.is_open() {
        return Err(refused(format!(
            "{key} is {}: nothing to change",
            ctx.word(&pr.kept().state)
        )));
    }
    if let Some(finding) = finding {
        let open: Vec<String> = items::list(ctx, &key)?
            .into_iter()
            .filter(|row| row.kind == "finding" && OPEN_FINDING.contains(&row.state.as_str()))
            .map(|row| row.item)
            .collect();
        if !open.contains(&finding.to_string()) {
            return Err(refused(format!(
                "{repo} #{number}: no open finding {finding}; its open findings: {}",
                if open.is_empty() {
                    "none".into()
                } else {
                    open.join(", ")
                }
            )));
        }
    }
    let id = format!(
        "h{}",
        keep::items_of(ctx.conn, &key)?
            .iter()
            .filter(|(_, kind)| kind == "change")
            .count()
            + 1
    );
    keep::put_item(ctx.conn, &key, &id, "change")?;
    let call = Call {
        tbl: ITEM,
        key: &format!("{key}/{id}"),
        event: "found",
        by: Who::App.word(),
        version: None,
        why: Some(what),
        job_kind: None,
    };
    call.send(ctx.conn, ctx.reg, ctx.now)?;
    keep::note_put(ctx.conn, WHAT, &format!("{key}/{id}"), what)?;
    let by = std::env::var("PR_WATCH_BACKGROUND").unwrap_or_else(|_| "a terminal".into());
    let why = why.map(|why| why.split_whitespace().collect::<Vec<_>>().join(" "));
    let detail = json!({"what": what, "why": why, "by": by, "at": clock::stamp(ctx.now), "finding": finding});
    keep::note_put(
        ctx.conn,
        DETAIL,
        &format!("{key}/{id}"),
        &detail.to_string(),
    )?;
    if let Some(finding) = finding {
        keep::note_put(ctx.conn, RIDES, &format!("{key}/{id}"), finding)?;
    }
    moves::replace_older(ctx, &key, &id)?;
    lend(ctx, state_dir, (repo, number))?;
    let picture = ctx.picture(&key)?;
    if let Some(to) = pr.takes(&picture) {
        pr.advance(ctx, to, Who::App, "a change was handed")?;
    }
    if let Some(session) = tell::holder(ctx.conn, &key) {
        let with = finding.map_or(String::new(), |finding| format!(" with {finding}"));
        let why = why.as_deref().filter(|why| !why.is_empty());
        let why = why.map_or(String::new(), |why| format!(" ({why})"));
        let text = format!("PR Watch: {key}: a change is handed to you, {id}{with}{why}: {what}. Make it, stage it, then run prw change-done.");
        let _ = tell::send(state_dir, &session, &text);
    }
    let with = finding.map_or(String::new(), |finding| format!(" · with {finding}"));
    Ok(format!("{key}: {id} handed to the fix session{with}\n"))
}

/// What the open changes of the PR lend its sessions (`prw_core::lent`): a rebase or a cherry-pick they name, in the PR's
/// worktree. A done or replaced change lends nothing.
fn lend(ctx: &Ctx, state_dir: &Path, (repo, number): (&str, u64)) -> Result<(), Failure> {
    let key = PrKey::new(repo, number).to_string();
    let mut commands: Vec<Vec<String>> = Vec::new();
    for row in items::list(ctx, &key)?
        .iter()
        .filter(|row| row.kind == "change" && row.state == "open")
    {
        let what =
            keep::note_get(ctx.conn, WHAT, &format!("{key}/{}", row.item))?.unwrap_or_default();
        for words in lent::wanted(&what) {
            if !commands.contains(&words) {
                commands.push(words);
            }
        }
    }
    lent::set(
        state_dir,
        &key,
        &checkouts::worktree(state_dir, repo, number),
        &commands,
    )
    .map_err(|why| {
        refused(format!(
            "{key}: the lending of the commands could not be saved ({why})"
        ))
    })
}

/// `prw change-done <id> <what you did> [--folder <path> | --no-code]`: the change is made and staged in the worktree;
/// `--no-code` is for a change that stages nothing (a reply redrafted with `prw comment`).
pub fn done(
    ctx: &mut Ctx,
    state_dir: &Path,
    (repo, number): (&str, u64),
    (id, did): (&str, &str),
    (folder, no_code): (Option<&str>, bool),
) -> Result<String, Failure> {
    let key = PrKey::new(repo, number).to_string();
    let job = fix_job(ctx, &key)?;
    let is_change = items::list(ctx, &key)?
        .iter()
        .any(|row| row.item == id && row.kind == "change");
    if !is_change {
        return Err(refused(format!("{key} has no change {id}")));
    }
    if !no_code {
        crate::staged(&place(folder)?)?;
    }
    // a change with no code is Agreed then Done (`edited`); one with code is fixed locally, and waits for the push
    let close = |ctx: &mut Ctx, item: &str| {
        if no_code {
            fixes::edited(ctx, &key, item, &job)
        } else {
            fixes::fixed(ctx, &key, item, &job)
        }
    };
    close(ctx, id)?;
    if let Some(finding) = keep::note_get(ctx.conn, RIDES, &format!("{key}/{id}"))? {
        let waits = items::list(ctx, &key)?
            .iter()
            .any(|row| row.item == finding && fixes::ANSWERABLE.contains(&row.state.as_str()));
        if waits {
            close(ctx, &finding)?;
        }
    }
    keep::note_put(ctx.conn, "said", &format!("{key}/{id}"), did)?;
    lend(ctx, state_dir, (repo, number))?;
    let end = if no_code {
        "done"
    } else {
        "done, fixed locally"
    };
    Ok(format!("{key}: {id} {end}\n"))
}
