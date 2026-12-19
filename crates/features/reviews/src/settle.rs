use prw_core::log;
use prw_pr::engine::Ctx;
use prw_pr::items::{ItemRow, PrItem};
use prw_pr::request::PullRequest;
use prw_store::keep;
use prw_store::shell::{Shell, ShellError};
use prw_types::failure::Failure;

use crate::rules::settle::{SettleRule, VerdictSnap};

const HEARD: &str = "heard";
const SIDES: [&str; 2] = ["review", "session"];

pub struct Settle;

impl Settle {
    fn heard(ctx: &Ctx, at: &str, side: &str) -> Result<Vec<String>, Failure> {
        Ok(keep::Keep::on(ctx.conn)
            .note_get(HEARD, &format!("{at}/{side}"))?
            .unwrap_or_default()
            .lines()
            .map(String::from)
            .collect())
    }

    pub fn verdict(
        ctx: &mut Ctx,
        key: &str,
        session: &str,
        id: &str,
        word: &str,
        texts: &[&str],
    ) -> Result<String, Failure> {
        let row = ItemRow::list(ctx, key)?
            .into_iter()
            .find(|row| row.item == id && row.kind == "finding");
        let (row_found, row_version, row_state, row_word) = match &row {
            Some(row) => (true, row.version, row.state.clone(), row.word.clone()),
            None => (false, 0, String::new(), String::new()),
        };
        let row_said = if row_state == "your_call" {
            PrItem::of(key, id).said(ctx.conn)?.unwrap_or_default()
        } else {
            String::new()
        };
        let pr = PullRequest::load(ctx, key)?;
        let state_word = ctx.word(&pr.kept().state);
        let kept_job = pr.into_kept().job;
        let item_owners = keep::Keep::on(ctx.conn).item_owners(id)?;
        let at = format!("{key}/{id}");
        let heard_before = [
            Self::heard(ctx, &at, SIDES[0])?,
            Self::heard(ctx, &at, SIDES[1])?,
        ];
        let outcome = SettleRule::decide_verdict(
            &VerdictSnap {
                key: key.into(),
                id: id.into(),
                row_found,
                row_version,
                row_state,
                row_word,
                row_said,
                state_word,
                kept_job,
                session: session.into(),
                item_owners,
                heard_before,
            },
            word,
            texts,
        )?;
        Shell {
            reg: ctx.reg,
            now: ctx.now,
        }
        .apply_changes(ctx.conn, &outcome.decision.changes)
        .map_err(ShellError::into_failure)?;
        if outcome.ended_wrong {
            crate::wrongs::Wrongs(ctx).ended(key, id, word);
        }
        log::action(&format!("{key}: the review settled {id}: {}", outcome.said));
        Ok(format!("{key}: {id}: {}\n", outcome.said))
    }
}
