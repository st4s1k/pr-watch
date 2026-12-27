use prw_store::keep::Keep;
use prw_store::store::{Db, Tx};
use prw_types::clock;
use prw_types::failure::{refused, Failure};
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use serde::{Deserialize, Serialize};

use crate::atomicfile::{AtomicFile, LockScope};
use crate::learned::{LearnedOp, LearnedRevision, LearnedRules, ALL_SCOPE, REV_NOTE};
use crate::learnedguard::LearnedGuard;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PendingApply {
    pub repo: String,
    pub pr: String,
    pub ops: Vec<LearnedOp>,
    pub resolved: bool,
    pub accepted: bool,
}

pub(crate) struct LearnedPending;

impl LearnedPending {
    pub(crate) fn stage(
        conn: &Db,
        state_dir: &StateDir,
        pr: &PrKey,
        ops: &[LearnedOp],
        now: i64,
    ) -> Result<Option<LearnedRevision>, Failure> {
        LearnedRules::locked_ops(conn, state_dir, pr, ops, now, Self::stage_tx)
    }

    fn stage_tx(
        tx: &Tx<'_>,
        repo: &str,
        pr_text: &str,
        stamp: &str,
        ops: &[LearnedOp],
        now: i64,
    ) -> Result<Option<LearnedRevision>, Failure> {
        let (before_repo, before_all, batch) =
            LearnedRules::evaluate_tx(tx, repo, pr_text, stamp, ops)?;
        if batch.after_repo == before_repo
            && batch.after_all == before_all
            && !batch.repeat
            && batch.pending_promote.is_none()
        {
            return Ok(None);
        }
        if batch.after_repo == before_repo && batch.after_all == before_all {
            return LearnedRules::apply_ops_tx(tx, repo, pr_text, stamp, ops, now);
        }
        let summary = if batch.actions.is_empty() {
            format!("{repo}: pending learned rule update")
        } else {
            format!("{repo}: pending approval: {}", batch.actions.join(", "))
        };
        let rev = LearnedRevision {
            rev_id: LearnedRules::next_rev_id(now),
            at: stamp.to_string(),
            repo: repo.to_string(),
            pr: pr_text.to_string(),
            summary,
            detail: batch.details.join("\n"),
            before_repo: before_repo.clone(),
            after_repo: before_repo,
            before_all: before_all.clone(),
            after_all: before_all,
            undone: false,
            repeat: batch.repeat,
            pending_promote: None,
            pending_apply: Some(PendingApply {
                repo: repo.to_string(),
                pr: pr_text.to_string(),
                ops: ops.to_vec(),
                resolved: false,
                accepted: false,
            }),
        };
        LearnedRules::write_rev_tx(tx, &rev)?;
        Ok(Some(rev))
    }

    pub(crate) fn resolve(
        conn: &Db,
        state_dir: &StateDir,
        rev_id: &str,
        accept: bool,
        now: i64,
    ) -> Result<Option<LearnedRevision>, Failure> {
        let stamp = clock::stamp(now);
        AtomicFile::lock_and_run(
            state_dir,
            LockScope::Learned,
            |why| refused(format!("learned rules lock failed: {why}")),
            || {
                let applied = conn.write::<_, Failure>(|tx| {
                    let raw = Keep::on(tx)
                        .note_get(REV_NOTE, rev_id)?
                        .ok_or_else(|| refused(format!("Unknown learned revision: {rev_id}")))?;
                    let mut target: LearnedRevision = serde_json::from_str(&raw)
                        .map_err(|why| refused(format!("learned revision unreadable: {why}")))?;
                    if target.undone {
                        return Err(refused(format!("Revision {rev_id} was already undone")));
                    }
                    let pending = target
                        .pending_apply
                        .as_mut()
                        .ok_or_else(|| refused("Nothing pending approval on this item"))?;
                    if pending.resolved {
                        return Err(refused("This learned rule update was already decided"));
                    }
                    let repo = pending.repo.clone();
                    let pr_text = pending.pr.clone();
                    let ops = pending.ops.clone();
                    pending.resolved = true;
                    pending.accepted = accept;
                    LearnedRules::write_rev_tx(tx, &target)?;
                    if !accept {
                        return Ok(None);
                    }
                    let current_repo = LearnedRules::read_rx(tx, &repo)?;
                    let current_all = LearnedRules::read_rx(tx, ALL_SCOPE)?;
                    let safe_ops: Vec<LearnedOp> = ops
                        .into_iter()
                        .filter(|op| LearnedGuard::check(op, &current_repo, &current_all))
                        .collect();
                    if safe_ops.is_empty() {
                        return Ok(None);
                    }
                    LearnedRules::apply_ops_tx(tx, &repo, &pr_text, &stamp, &safe_ops, now)
                })?;
                if let Some(rev) = &applied {
                    LearnedRules::render_files_unlocked(
                        state_dir,
                        &rev.repo,
                        &rev.after_repo,
                        &rev.after_all,
                    )?;
                }
                Ok(applied)
            },
        )
    }
}
