//! A change the ticket's session hands the PR's fix session (`prw change`), and the fix session's word that it is made
//! (`prw change-done`). The change is an item of the PR; the merge waits for it.
use std::path::Path;

use prw_core::door::{self, Call};
use prw_core::keep;
use prw_core::table::Who;
use prw_core::wire::{refused, Failure};
use prw_pr::engine::Ctx;
use prw_pr::flow::takes;
use prw_pr::items::{self, ITEM};
use prw_push::key_of;

use crate::{fix_job, items as fixes, place, tell};

/// `prw change <what>`: the next `h<n>` of the PR, open, told to the session that holds the PR.
pub fn change(
    ctx: &mut Ctx,
    state_dir: &Path,
    (repo, number): (&str, u64),
    what: &str,
) -> Result<String, Failure> {
    let key = key_of(repo, number);
    let (kept, state) = ctx.row(&key)?;
    if matches!(state, prw_pr::pr::Pr::Merged | prw_pr::pr::Pr::Closed) {
        return Err(refused(format!(
            "{key} is {}: nothing to change",
            ctx.word(&kept.state)
        )));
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
    door::move_key(ctx.conn, ctx.reg, &call, ctx.now)?;
    keep::note_put(ctx.conn, "change", &format!("{key}/{id}"), what)?;
    let picture = ctx.picture(&key)?;
    if let Some(to) = takes(state, &picture) {
        ctx.advance(&key, &kept, to, Who::App, "a change was handed")?;
    }
    if let Some(session) = tell::holder(ctx.conn, &key) {
        let text = format!("PR Watch: {key}: a change is handed to you, {id}: {what}. Make it, stage it, then run prw change-done.");
        let _ = tell::send(state_dir, &session, &text);
    }
    Ok(format!("{key}: {id} handed to the fix session\n"))
}

/// `prw change-done <id> <what you did> [--folder <path>]`: the change is made and staged in the worktree.
pub fn done(
    ctx: &mut Ctx,
    (repo, number): (&str, u64),
    id: &str,
    did: &str,
    folder: Option<&str>,
) -> Result<String, Failure> {
    let key = key_of(repo, number);
    let job = fix_job(ctx, &key)?;
    let is_change = items::list(ctx, &key)?
        .iter()
        .any(|row| row.item == id && row.kind == "change");
    if !is_change {
        return Err(refused(format!("{key} has no change {id}")));
    }
    crate::staged(&place(folder)?)?;
    fixes::fixed(ctx, &key, id, &job)?;
    keep::note_put(ctx.conn, "said", &format!("{key}/{id}"), did)?;
    Ok(format!("{key}: {id} done, fixed locally\n"))
}
