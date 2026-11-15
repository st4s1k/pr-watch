//! The fix session's words about a PR's items and comments: `open`, `ack` and `reply` (`prw settled` closes an item,
//! in settled.rs). Each word prints one line (`open`, one per open thing).
use prw_core::prkey::PrKey;

use prw_core::keep;
use prw_core::table::Who;
use prw_core::wire::{refused, Failure};
use prw_pr::engine::Ctx;
use prw_pr::item::ItemEvent;
use prw_pr::items::{ItemRow, PrItem};
use prw_pr::picture::Thread;
use prw_pr::request::PullRequest;

use crate::finding::Finding;
use crate::message::Open;

/// The states of an item the session can still answer.
pub(crate) const ANSWERABLE: [&str; 4] = ["open", "asked", "debating", "agreed"];
/// The note of when a word on a failing check was kept (key: `<pr>/<item>`).
pub(crate) const SAID_AT: &str = "saidat";
/// The states a finding can be closed from as not this PR's.
pub(crate) const CLOSABLE: [&str; 3] = ["open", "asked", "debating"];
/// How many characters of a drafted reply `prw open` shows.
const DRAFT_SHOWN: usize = 300;
/// What `prw reply` says to a session that still uses it on an item.
pub const GONE: &str = "use prw settled <id> <outcome>: fixed, no-code, no-change or not-mine";

/// The fix session's words about a PR's items.
pub struct Items;

impl Items {
    /// The row is in a state it can be closed from (`CLOSABLE`).
    pub(crate) fn closable(row: &ItemRow) -> bool {
        CLOSABLE.contains(&row.state.as_str())
    }

    pub(crate) fn item(ctx: &Ctx, key: &str, id: &str) -> Result<Option<ItemRow>, Failure> {
        Ok(ItemRow::list(ctx, key)?
            .into_iter()
            .find(|row| row.item == id))
    }

    /// A drafted reply as one line, cut at 300 characters.
    pub(crate) fn cut(text: &str) -> String {
        let one = text.split_whitespace().collect::<Vec<_>>().join(" ");
        match one.char_indices().nth(DRAFT_SHOWN) {
            Some((end, _)) => format!("{}…", &one[..end]),
            None => one,
        }
    }

    /// `prw open`: the open items of the PR and the comments of teammates that wait for an answer, one line each.
    pub fn open(ctx: &Ctx, key: &str) -> Result<String, Failure> {
        let kept = PullRequest::load(ctx, key)?.into_kept();
        let picture = ctx.picture(key)?;
        let mut lines = String::new();
        for row in ItemRow::list(ctx, key)? {
            if ANSWERABLE.contains(&row.state.as_str()) || row.state == "your_call" {
                lines.push_str(&format!("{} {} {}\n", row.item, row.kind, row.word));
                if let Some(text) =
                    Finding::text(ctx, key, &row.item).filter(|_| row.kind == "finding")
                {
                    lines.push_str(&format!("  {text}\n"));
                }
            }
        }
        for thread in &Open::unanswered(&picture.threads) {
            lines.push_str(&format!(
                "{} comment by {} at {} on {}:{}: {}\n",
                thread.id,
                Open::author(thread),
                thread.at,
                thread.path,
                thread.line,
                Open::fold(&thread.body)
            ));
            for later in Open::later(thread) {
                lines.push_str(&format!("  {later}\n"));
            }
            if let Some(draft) = keep::Replies::on(ctx.conn).draft(key, &thread.id)? {
                lines.push_str(&format!(
                    "  Your drafted reply: {}\n",
                    Self::cut(&draft.body)
                ));
            }
        }
        if lines.is_empty() {
            lines = format!("{key}: nothing open ({})\n", ctx.word(&kept.state));
        }
        Ok(lines)
    }

    /// `prw ack`: the session has read these (all that are open when none is named).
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
                .map_or_else(|| id.clone(), Thread::mark);
            keep::note_put(
                ctx.conn,
                Thread::READ,
                &format!("{key}/{mark}"),
                &ctx.now.to_string(),
            )?;
        }
        Ok(format!("{key}: read {}\n", asked.join(", ")))
    }

    /// An item fixed in the worktree: Open, Asked and Debating agree first.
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

    /// An item closed with no code in the commit (a description edit, a reply redrafted): Agreed, then Done by `edited`.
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

    /// `prw reply <id> <text>`: the draft for a teammate's comment, posted after the push. An item of the PR is closed by
    /// `prw settled`, never by a reply.
    pub fn reply(ctx: &mut Ctx, pr: &PrKey, (id, text): (&str, &str)) -> Result<String, Failure> {
        if Self::item(ctx, &pr.to_string(), id)?.is_some() {
            return Err(refused(GONE));
        }
        prw_push::reply::ReplyDraft::write(ctx, pr, id, text)
    }
}
