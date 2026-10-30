//! A PR's items as rows: a finding, a comment, a handed change, a failing check. Only the PR's owner moves an item
//! (its job's id); a rebase moves the PR, never an item. An item belongs to one PR.
use prw_core::door::{self, Call, Moved};
use prw_core::keep;
use prw_core::wire::{refused, usage, Failure};
use serde::Serialize;

use crate::engine::{Ctx, PR};

pub const ITEM: &str = "item";

fn key_of(pr: &str, item: &str) -> String {
    format!("{pr}/{item}")
}

/// One move of an item. `by` is `you`, `app` or `session:<id>`; the others need the PR's owner job in `job`.
pub fn mov(
    ctx: &mut Ctx,
    pr: &str,
    item: &str,
    event: &str,
    by: &str,
    job: &str,
    kind: Option<&str>,
) -> Result<Moved, Failure> {
    let (kept, _) = ctx.row(pr)?;
    if by != "you" && (job.is_empty() || kept.job != job) {
        return Err(refused(format!(
            "{} does not own {pr}: {} is run by {}",
            if job.is_empty() { "no job" } else { job },
            ctx.word(&kept.state),
            if kept.job.is_empty() {
                "nobody"
            } else {
                &kept.job
            }
        )));
    }
    let owners = keep::item_owners(ctx.conn, item)?;
    if let Some(other) = owners.iter().find(|owner| owner.as_str() != pr) {
        return Err(refused(format!("{item} belongs to {other}, not {pr}")));
    }
    let key = key_of(pr, item);
    if event == "found" {
        let kind = kind
            .ok_or_else(|| usage("a new item needs --kind (finding, comment, change or check)"))?;
        keep::put_item(ctx.conn, pr, item, kind)?;
    } else if door::read(ctx.conn, ITEM, &key)?.is_none() {
        return Err(refused(format!("{pr} has no item {item}")));
    }
    let call = Call {
        tbl: ITEM,
        key: &key,
        event,
        by,
        version: None,
        why: None,
        job_kind: None,
    };
    door::move_key(ctx.conn, ctx.reg, &call, ctx.now)
}

/// The PR ended: its open items are done.
pub fn close(ctx: &mut Ctx, pr: &str) -> Result<(), Failure> {
    let table = ctx.reg.table(ITEM).ok_or_else(|| usage("no table item"))?;
    for (item, _) in keep::items_of(ctx.conn, pr)? {
        let key = key_of(pr, &item);
        let open = door::read(ctx.conn, ITEM, &key)?
            .and_then(|kept| table.state(&kept.state).map(|state| !state.end))
            .unwrap_or(false);
        if open {
            let call = Call {
                tbl: ITEM,
                key: &key,
                event: "pr_ended",
                by: "app",
                version: None,
                why: Some(&format!("{PR} {pr} ended")),
                job_kind: None,
            };
            door::move_key(ctx.conn, ctx.reg, &call, ctx.now)?;
        }
    }
    Ok(())
}

#[derive(Serialize)]
pub struct ItemRow {
    pub item: String,
    pub kind: String,
    pub state: String,
    pub word: String,
    pub version: i64,
    pub since: i64,
    pub parked: bool,
    pub why: String,
}

/// The items of a PR, in the order they were found.
pub fn list(ctx: &Ctx, pr: &str) -> Result<Vec<ItemRow>, Failure> {
    let table = ctx.reg.table(ITEM).ok_or_else(|| usage("no table item"))?;
    let mut rows = Vec::new();
    for (item, kind) in keep::items_of(ctx.conn, pr)? {
        let Some(kept) = door::read(ctx.conn, ITEM, &key_of(pr, &item))? else {
            continue;
        };
        rows.push(ItemRow {
            word: table
                .state(&kept.state)
                .map_or(kept.state.clone(), |s| s.word.into()),
            item,
            kind,
            state: kept.state,
            version: kept.version,
            since: kept.since,
            parked: kept.parked,
            why: if kept.parked { kept.why } else { String::new() },
        });
    }
    Ok(rows)
}
