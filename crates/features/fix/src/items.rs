use prw_types::prkey::PrKey;
use std::fmt::Write as _;

use prw_core::table::Who;
use prw_pr::engine::Ctx;
use prw_pr::item::ItemEvent;
use prw_pr::items::{ItemRow, PrItem};
use prw_pr::picture::Thread;
use prw_pr::request::PullRequest;
use prw_push::reply::LocalPath;
use prw_push::reword::Reword;
use prw_store::keep;
use prw_types::failure::{refused, Failure};

use crate::finding::Finding;
use crate::message::Open;
use crate::promise::Promise;

pub(crate) const ANSWERABLE: [&str; 4] = ["open", "asked", "debating", "agreed"];
pub(crate) const SAID_AT: &str = "saidat";
pub(crate) const CLOSABLE: [&str; 3] = ["open", "asked", "debating"];
const DRAFT_SHOWN: usize = 300;
pub const GONE: &str =
    "use ticket-workflow settled <id> <outcome>: fixed, no-code, no-change or not-mine";

pub struct Items;

impl Items {
    pub(crate) fn closable(row: &ItemRow) -> bool {
        CLOSABLE.contains(&row.state.as_str())
    }

    pub(crate) fn item(ctx: &Ctx, key: &str, id: &str) -> Result<Option<ItemRow>, Failure> {
        Ok(ItemRow::list(ctx, key)?
            .into_iter()
            .find(|row| row.item == id))
    }

    pub(crate) fn cut(text: &str) -> String {
        let one = text.split_whitespace().collect::<Vec<_>>().join(" ");
        match one.char_indices().nth(DRAFT_SHOWN) {
            Some((end, _)) => format!("{}…", &one[..end]),
            None => one,
        }
    }

    pub fn open(ctx: &Ctx, key: &str) -> Result<String, Failure> {
        let kept = PullRequest::load(ctx, key)?.into_kept();
        let picture = ctx.picture(key)?;
        let mut lines = String::new();
        for row in ItemRow::list(ctx, key)? {
            if ANSWERABLE.contains(&row.state.as_str()) || row.state == "your_call" {
                let _ = writeln!(lines, "{} {} {}", row.item, row.kind, row.word);
                if let Some(text) =
                    Finding::text(ctx, key, &row.item).filter(|_| row.kind == "finding")
                {
                    let _ = writeln!(lines, "  {text}");
                }
            }
        }
        for thread in &Open::unanswered(&picture.threads) {
            let _ = writeln!(
                lines,
                "{} comment by {} at {} on {}:{}: {}",
                thread.id,
                Open::author(thread),
                thread.at,
                thread.path,
                thread.line,
                Open::fold(&thread.body)
            );
            for later in Open::later(thread) {
                let _ = writeln!(lines, "  {later}");
            }
            if let Some(draft) = keep::Replies::on(ctx.conn).draft(key, &thread.id)? {
                let _ = writeln!(lines, "  Your drafted reply: {}", Self::cut(&draft.body));
            }
        }
        if lines.is_empty() {
            lines = format!("{key}: nothing open ({})\n", ctx.word(&kept.state));
        }
        Ok(lines)
    }

    pub fn ack(ctx: &mut Ctx, key: &str, ids: &[&str]) -> Result<String, Failure> {
        PullRequest::load(ctx, key)?;
        let picture = ctx.picture(key)?;
        let rows = ItemRow::list(ctx, key)?;
        let asked: Vec<String> = if ids.is_empty() {
            rows.iter()
                .filter(|row| ANSWERABLE.contains(&row.state.as_str()))
                .map(|row| row.item.clone())
                .chain(picture.threads.iter().map(|thread| thread.id.clone()))
                .collect()
        } else {
            ids.iter().map(ToString::to_string).collect()
        };
        for id in &asked {
            let known = rows.iter().any(|row| &row.item == id)
                || picture.threads.iter().any(|thread| thread.named(id));
            if !known {
                return Err(refused(format!("{key} has no open {id}")));
            }
        }
        for id in &asked {
            let mark = picture
                .threads
                .iter()
                .find(|thread| thread.named(id))
                .map_or_else(|| PrItem::of(key, id).mark(ctx.conn), Thread::mark);
            keep::Keep::on(ctx.conn).note_put(
                Thread::READ,
                &format!("{key}/{mark}"),
                &ctx.now.to_string(),
            )?;
        }
        Ok(format!("{key}: read {}\n", asked.join(", ")))
    }

    pub(crate) fn fixed(ctx: &mut Ctx, key: &str, id: &str, job: &str) -> Result<(), Failure> {
        let row =
            Self::item(ctx, key, id)?.ok_or_else(|| refused(format!("{key} has no item {id}")))?;
        if !ANSWERABLE.contains(&row.state.as_str()) && row.state != "fixed_locally" {
            return Err(refused(format!("{id} is {}: nothing to fix", row.word)));
        }
        if Self::closable(&row) {
            PrItem::of(key, id).advance(ctx, ItemEvent::Agree, Who::Session(job), job)?;
        }
        if row.state != "fixed_locally" {
            PrItem::of(key, id).advance(ctx, ItemEvent::Fixed, Who::Session(job), job)?;
        }
        Ok(())
    }

    pub(crate) fn edited(ctx: &mut Ctx, key: &str, id: &str, job: &str) -> Result<(), Failure> {
        let row =
            Self::item(ctx, key, id)?.ok_or_else(|| refused(format!("{key} has no item {id}")))?;
        if !ANSWERABLE.contains(&row.state.as_str()) {
            return Err(refused(format!("{id} is {}: nothing to fix", row.word)));
        }
        if Self::closable(&row) {
            PrItem::of(key, id).advance(ctx, ItemEvent::Agree, Who::Session(job), job)?;
        }
        PrItem::of(key, id).advance(ctx, ItemEvent::Edited, Who::Session(job), job)?;
        Ok(())
    }

    pub fn reply(ctx: &mut Ctx, pr: &PrKey, id: &str, text: &str) -> Result<String, Failure> {
        if Self::item(ctx, &pr.to_string(), id)?.is_some() {
            return Err(refused(GONE));
        }
        let reworded = Reword(&pr.to_string()).kept(ctx)?.is_some();
        LocalPath::refuse(Some(text))?;
        Promise::kept_to(Some(text), || Ok(reworded))?;
        prw_push::reply::ReplyDraft::write(ctx, pr, id, text)
    }
}
