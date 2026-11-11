//! A PR's items as rows: a finding, a comment, a handed change, a failing check. Only the PR's owner moves an item
//! (its job's id); a rebase moves the PR, never an item. An item belongs to one PR.
use prw_core::door::{self, Call, Moved};
use prw_core::keep;
use prw_core::wire::{refused, usage, Failure};
use serde::Serialize;

use crate::engine::{Ctx, PR};
use crate::request::PullRequest;

pub const ITEM: &str = "item";
/// The note of where an item's fix was made: a worktree or a diff file (key: `<pr>/<item>`).
pub const FIXED_AT: &str = "fixat";
/// The note of what the card shows of a finding: its place, point, problem and fix (key: `<pr>/<item>`).
pub const DETAIL: &str = "finding";
/// The note of the one line a private review said of the PR (key: the PR).
pub const SUMMARY: &str = "reviewsummary";
/// The note of what was last said of an item: your session's words, or the review's verdict (key: `<pr>/<item>`).
pub const SAID: &str = "said";
/// The note of the ticket's criteria, one by one, a private review wrote (key: the PR).
pub const CRITERIA: &str = "criteria";

/// The word the card's mark box shows for an item in `state`; "" while it is still open.
pub fn mark_of(state: &str) -> &'static str {
    match state {
        "done" => "done",
        "not_relevant" => "not relevant",
        "left_as_is" => "left as is",
        "fixed_locally" | "staged" | "pushed" => "fixed locally",
        _ => "",
    }
}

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
    let kept = PullRequest::load(ctx, pr)?.into_kept();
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
    call.send(ctx.conn, ctx.reg, ctx.now)
}

/// The states of a finding that still wait for a fix: the review's, the fix session's and yours. Debating is the
/// review's (its answer to your session), so it holds the merge but not the fix session (`picture.debating`).
pub const OPEN_FINDING: [&str; 5] = ["open", "asked", "agreed", "fixed_locally", "your_call"];

/// How many findings of the PR (items of kind finding) still wait for a fix.
pub fn open_findings(ctx: &Ctx, pr: &str) -> Result<u32, Failure> {
    let mut open = 0u32;
    for row in list(ctx, pr)? {
        if row.kind == "finding"
            && OPEN_FINDING.contains(&row.state.as_str())
            && !ctx.existing(pr, &row.item)
        {
            open += 1;
        }
    }
    Ok(open)
}

impl Ctx<'_> {
    /// Whether the finding is on a line the PR did not change (Already there): it holds nothing.
    pub fn existing(&self, pr: &str, id: &str) -> bool {
        keep::note_get(self.conn, DETAIL, &format!("{pr}/{id}"))
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
            .is_some_and(|detail| detail["existing"] == true)
    }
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
            call.send(ctx.conn, ctx.reg, ctx.now)?;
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
