//! A PR's items as rows: a finding, a comment, a handed change, a failing check. Only the PR's owner moves an item
//! (its job's id); a rebase moves the PR, never an item. An item belongs to one PR.
use prw_core::door::{self, Call, Machine, Moved};
use prw_core::keep;
use prw_core::state::State;
use prw_core::store::Connection;
use prw_core::table::Who;
use prw_core::wire::{refused, usage, Failure};
use serde::Serialize;

use crate::engine::{Ctx, PR};
use crate::item::{Item, ItemEvent};
use crate::request::PullRequest;

pub const ITEM: &str = <Item as State>::TABLE;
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

/// One item of a PR. Only the PR's owner moves it: you, or the job that runs the PR.
pub struct PrItem<'a> {
    pr: &'a str,
    item: &'a str,
    kind: Option<&'a str>,
}

impl<'a> PrItem<'a> {
    pub fn of(pr: &'a str, item: &'a str) -> PrItem<'a> {
        PrItem {
            pr,
            item,
            kind: None,
        }
    }

    /// The kind a new item is found as: finding, comment, change or check.
    pub fn of_kind(mut self, kind: Option<&'a str>) -> PrItem<'a> {
        self.kind = kind;
        self
    }

    /// One move of the item. Your own needs no job; the app's and a session's need the PR's owner job in `job`.
    pub fn advance(
        &self,
        ctx: &mut Ctx,
        event: ItemEvent,
        who: Who,
        job: &str,
    ) -> Result<Moved, Failure> {
        self.refuse_another_owner(ctx, who == Who::You, job)?;
        self.ready(ctx, event == ItemEvent::Found)?
            .advance(event, who)
            .send(ctx.conn, ctx.reg, ctx.now)
    }

    /// The move as a `prw` word says it, in text: an event or a sender the table does not know is the door's to refuse.
    pub fn say(&self, ctx: &mut Ctx, event: &str, by: &str, job: &str) -> Result<Moved, Failure> {
        self.refuse_another_owner(ctx, by == "you", job)?;
        let machine = self.ready(ctx, event == "found")?;
        let call = Call {
            tbl: ITEM,
            key: machine.key(),
            event,
            by,
            version: None,
            why: None,
            job_kind: None,
        };
        call.send(ctx.conn, ctx.reg, ctx.now)
    }

    /// Refuses a move that is not yours when `job` does not run the PR, and an item that belongs to another PR.
    fn refuse_another_owner(&self, ctx: &Ctx, yours: bool, job: &str) -> Result<(), Failure> {
        let (pr, item) = (self.pr, self.item);
        let kept = PullRequest::load(ctx, pr)?.into_kept();
        if !yours && (job.is_empty() || kept.job != job) {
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
        Ok(())
    }

    /// The item as the door keeps it, with no look at who owns its PR: the app's own moves start here.
    pub fn machine(&self, conn: &Connection) -> Result<Machine<Item>, Failure> {
        Machine::read(conn, &key_of(self.pr, self.item))
    }

    /// The kept item a move may be sent to: `found`, a new one is kept as its kind first; else it must be there already.
    fn ready(&self, ctx: &mut Ctx, found: bool) -> Result<Machine<Item>, Failure> {
        let (pr, item) = (self.pr, self.item);
        if found {
            let kind = self.kind.ok_or_else(|| {
                usage("a new item needs --kind (finding, comment, change or check)")
            })?;
            keep::put_item(ctx.conn, pr, item, kind)?;
        }
        let machine = self.machine(ctx.conn)?;
        if !found && machine.row().is_none() {
            return Err(refused(format!("{pr} has no item {item}")));
        }
        Ok(machine)
    }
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
    // with no item table registered this refuses, as it did when the end of a state was read from the table
    ctx.reg.table(ITEM).ok_or_else(|| usage("no table item"))?;
    for (item, _) in keep::items_of(ctx.conn, pr)? {
        let machine = PrItem::of(pr, &item).machine(ctx.conn)?;
        if machine.state().is_some_and(|state| !state.has_ended()) {
            machine
                .advance(ItemEvent::PrEnded, Who::App)
                .why(&format!("{PR} {pr} ended"))
                .send(ctx.conn, ctx.reg, ctx.now)?;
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
