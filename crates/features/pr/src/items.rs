use std::collections::HashSet;

use prw_core::state::State;
use prw_core::table::Who;
use prw_store::door::{self, Call, Machine, Moved};
use prw_store::keep;
use prw_store::shell::{Shell, ShellError};
use prw_store::store::Db;
use prw_types::failure::{refused, usage, Failure};
use serde::Serialize;

use crate::engine::Ctx;
use crate::item::{Item, ItemEvent};
use crate::look::Reads;
use crate::request::PullRequest;
use crate::rules::items::{CloseItemSnap, ItemsRule, OwnerSnap};

pub const ITEM: &str = <Item as State>::TABLE;
pub const FIXED_AT: &str = "fixat";
pub const DETAIL: &str = "finding";
pub const SUMMARY: &str = "reviewsummary";
pub const SAID: &str = "said";
pub const CRITERIA: &str = "criteria";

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

pub fn split_key(key: &str) -> Option<(&str, &str)> {
    key.rsplit_once('/')
}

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

    #[must_use]
    pub fn of_kind(mut self, kind: Option<&'a str>) -> PrItem<'a> {
        self.kind = kind;
        self
    }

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

    fn refuse_another_owner(&self, ctx: &Ctx, yours: bool, job: &str) -> Result<(), Failure> {
        let kept = PullRequest::load(ctx, self.pr)?.into_kept();
        let owners = keep::Keep::on(ctx.conn).item_owners(self.item)?;
        let state_word = ctx.word(&kept.state);
        ItemsRule::refuse_another_owner(&OwnerSnap {
            pr: self.pr,
            item: self.item,
            state_word: &state_word,
            kept_job: &kept.job,
            yours,
            job,
            item_owners: &owners,
        })
    }

    pub fn close_all(ctx: &mut Ctx, pr: &str) -> Result<(), Failure> {
        ctx.reg.table(ITEM).ok_or_else(|| usage("no table item"))?;
        let mut items = Vec::new();
        for (item, _) in keep::Keep::on(ctx.conn).items_of(pr)? {
            let machine = PrItem::of(pr, &item).machine(ctx.conn)?;
            if let Some(state) = machine.state() {
                items.push(CloseItemSnap {
                    key: key_of(pr, &item),
                    state,
                    version: machine.version(),
                });
            }
        }
        let decision = ItemsRule::decide_close_all(&items, pr);
        Shell {
            reg: ctx.reg,
            now: ctx.now,
        }
        .commit(ctx.conn, &decision.changes)
        .map_err(ShellError::into_failure)?;
        Ok(())
    }

    pub fn machine(&self, conn: &Db) -> Result<Machine<Item>, Failure> {
        Machine::read(conn, &key_of(self.pr, self.item))
    }

    pub fn said(&self, conn: &Db) -> Result<Option<String>, Failure> {
        keep::Keep::on(conn).note_get(SAID, &key_of(self.pr, self.item))
    }

    pub fn set_said(&self, conn: &Db, text: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(SAID, &key_of(self.pr, self.item), text)
    }

    pub fn clear_said(&self, conn: &Db) -> Result<(), Failure> {
        keep::Keep::on(conn).note_del(SAID, &key_of(self.pr, self.item))
    }

    pub fn detail(&self, conn: &Db) -> Result<Option<String>, Failure> {
        keep::Keep::on(conn).note_get(DETAIL, &key_of(self.pr, self.item))
    }

    pub fn set_detail(&self, conn: &Db, detail: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(DETAIL, &key_of(self.pr, self.item), detail)
    }

    pub fn mark(&self, conn: &Db) -> String {
        let openings =
            door::MoveRow::entries(conn, ITEM, &key_of(self.pr, self.item), "open").unwrap_or(0);
        if openings <= 1 {
            self.item.to_string()
        } else {
            format!("{}@{openings}", self.item)
        }
    }

    fn ready(&self, ctx: &mut Ctx, found: bool) -> Result<Machine<Item>, Failure> {
        let (pr, item) = (self.pr, self.item);
        if found {
            let kind = self.kind.ok_or_else(|| {
                usage("a new item needs --kind (finding, comment, change or check)")
            })?;
            keep::Keep::on(ctx.conn).put_item(pr, item, kind)?;
        }
        let machine = self.machine(ctx.conn)?;
        if !found && machine.row().is_none() {
            return Err(refused(format!("{pr} has no item {item}")));
        }
        Ok(machine)
    }
}

pub const OPEN_FINDING: [&str; 5] = ["open", "asked", "agreed", "fixed_locally", "your_call"];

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

impl ItemRow {
    pub fn list(at: &impl Reads, pr: &str) -> Result<Vec<ItemRow>, Failure> {
        let table = at
            .registry()
            .table(ITEM)
            .ok_or_else(|| usage("no table item"))?;
        let mut rows = Vec::new();
        for (item, kind) in keep::Keep::on(at.db()).items_of(pr)? {
            let Some(kept) = door::Kept::read(at.db(), ITEM, &key_of(pr, &item))? else {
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

    pub fn open_findings(at: &impl Reads, pr: &str) -> Result<Vec<ItemRow>, Failure> {
        let rows = ItemRow::found(at, pr)?;
        let existing = Self::existing_set(at, pr, &rows);
        Ok(ItemsRule::filter_rows(rows, &existing, false))
    }

    pub fn already_there(at: &impl Reads, pr: &str) -> Result<Vec<ItemRow>, Failure> {
        let rows = ItemRow::found(at, pr)?;
        let existing = Self::existing_set(at, pr, &rows);
        Ok(ItemsRule::filter_rows(rows, &existing, true))
    }

    fn existing_set(at: &impl Reads, pr: &str, rows: &[ItemRow]) -> HashSet<String> {
        rows.iter()
            .filter(|row| at.existing(pr, &row.item))
            .map(|row| row.item.clone())
            .collect()
    }

    fn found(at: &impl Reads, pr: &str) -> Result<Vec<ItemRow>, Failure> {
        let mut rows = ItemRow::list(at, pr)?;
        rows.retain(|row| row.kind == "finding" && OPEN_FINDING.contains(&row.state.as_str()));
        Ok(rows)
    }
}

#[cfg(test)]
#[path = "tests/items.rs"]
mod tests;
