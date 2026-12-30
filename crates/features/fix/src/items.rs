use prw_types::prkey::PrKey;

use prw_core::state::State;
use prw_pr::engine::Ctx;
use prw_pr::item::Item;
use prw_pr::items::{ItemRow, PrItem};
use prw_pr::request::PullRequest;
use prw_push::reply::LocalPath;
use prw_push::reword::Reword;
use prw_store::keep;
use prw_store::shell::{Shell, ShellError};
use prw_types::failure::Failure;

use crate::finding::Finding;
use crate::message::Open;
use crate::rules::items::{AckCandidate, AckSnap, ItemsRule, ReplyCheckSnap};
use crate::rules::settled::SettledRule;

pub(crate) const SAID_AT: &str = "saidat";
pub const GONE: &str =
    "use ticket-workflow settled <id> <outcome>: fixed, no-code, no-change or not-mine";

pub struct Items;

impl Items {
    pub(crate) fn closable(row: &ItemRow) -> bool {
        SettledRule::is_closable(Item::parse(&row.state))
    }

    pub(crate) fn item(ctx: &Ctx, key: &str, id: &str) -> Result<Option<ItemRow>, Failure> {
        Ok(ItemRow::list(ctx, key)?
            .into_iter()
            .find(|row| row.item == id))
    }

    pub(crate) fn cut(text: &str) -> String {
        ItemsRule::cut(text)
    }

    pub fn open(ctx: &Ctx, key: &str) -> Result<String, Failure> {
        let kept = PullRequest::load(ctx, key)?.into_kept();
        let picture = ctx.picture(key)?;
        let mut lines = Vec::new();
        for row in ItemRow::list(ctx, key)? {
            let state = Item::parse(&row.state);
            if SettledRule::is_answerable(state) || state == Some(Item::YourCall) {
                lines.push(format!("{} {} {}\n", row.item, row.kind, row.word));
                if let Some(text) =
                    Finding::text(ctx, key, &row.item).filter(|_| row.kind == "finding")
                {
                    lines.push(format!("  {text}\n"));
                }
            }
        }
        for thread in &Open::unanswered(&picture.threads) {
            lines.push(format!(
                "{} comment by {} at {} on {}:{}: {}\n",
                thread.id,
                Open::author(thread),
                thread.at,
                thread.path,
                thread.line,
                Open::fold(&thread.body)
            ));
            for later in Open::later(thread) {
                lines.push(format!("  {later}\n"));
            }
            if let Some(draft) = keep::Replies::on(ctx.conn).draft(key, &thread.id)? {
                lines.push(format!(
                    "  Your drafted reply: {}\n",
                    Self::cut(&draft.body)
                ));
            }
        }
        if lines.is_empty() {
            return Ok(format!("{key}: nothing open ({})\n", ctx.word(&kept.state)));
        }
        Ok(lines.concat())
    }

    pub fn ack(ctx: &mut Ctx, key: &str, ids: &[&str]) -> Result<String, Failure> {
        PullRequest::load(ctx, key)?;
        let picture = ctx.picture(key)?;
        let rows = ItemRow::list(ctx, key)?;
        let mut candidates: Vec<AckCandidate> = rows
            .iter()
            .map(|row| AckCandidate {
                id: row.item.clone(),
                mark: PrItem::of(key, &row.item).mark(ctx.conn),
                comment_ids: Vec::new(),
                is_answerable_item: SettledRule::is_answerable(Item::parse(&row.state)),
            })
            .collect();
        for thread in &picture.threads {
            candidates.push(AckCandidate {
                id: thread.id.clone(),
                mark: thread.mark(),
                comment_ids: thread.comments.iter().map(|c| c.id).collect(),
                is_answerable_item: true,
            });
        }
        let requested: Vec<String> = ids.iter().map(ToString::to_string).collect();
        let (decision, out) = ItemsRule::decide_ack(&AckSnap {
            key: key.to_string(),
            requested,
            candidates,
            now: ctx.now,
        })?;
        Shell {
            reg: ctx.reg,
            now: ctx.now,
        }
        .apply_changes(ctx.conn, &decision.changes)
        .map_err(ShellError::into_failure)?;
        Ok(out)
    }

    pub fn reply(ctx: &mut Ctx, pr: &PrKey, id: &str, text: &str) -> Result<String, Failure> {
        let is_item = Self::item(ctx, &pr.to_string(), id)?.is_some();
        let local_path_error = LocalPath::refuse(Some(text)).err().map(|e| e.line);
        let reworded = Reword(&pr.to_string()).kept(ctx)?.is_some();
        ItemsRule::validate_reply(
            &ReplyCheckSnap {
                is_item,
                local_path_error,
                reworded,
            },
            Some(text),
        )?;
        prw_push::reply::ReplyDraft::write(ctx, pr, id, text)
    }
}
