use std::path::Path;

use prw_core::config::Settings;
use prw_pr::engine::REBASED_SAME;
use prw_pr::picture::Picture;
use prw_pr::rangediff::Compared;
use prw_store::checkouts::Checkouts;
use prw_store::decision::Change;
use prw_store::keep::Keep;
use prw_store::store::Db;
use prw_types::failure::Failure;

use crate::rules::trial::{ApprovedCompareSnap, ApprovedRule, REBASED_CHANGED};
use crate::trial::Trial;

pub(crate) struct Approved<'a> {
    pub trial: &'a Trial<'a>,
    pub conn: &'a Db,
}

impl Approved<'_> {
    pub(crate) fn compare(&self, settings: &Settings, picture: &Picture) -> Result<(), Failure> {
        let wanted = ApprovedRule::should_compare(picture);
        let Some((_, repo)) = Trial::owner_of(settings, picture).filter(|_| wanted) else {
            return Ok(());
        };
        let place = format!("{}/{}", picture.key, picture.head_str());
        let noted = |kind: &str| -> Result<String, Failure> {
            Ok(Keep::on(self.conn)
                .note_get(kind, &place)?
                .unwrap_or_default())
        };
        let (same, changed) = (noted(REBASED_SAME)?, noted(REBASED_CHANGED)?);
        let snap = ApprovedCompareSnap {
            head_str: picture.head_str().into(),
            same_heads: same.clone(),
            changed_heads: changed.clone(),
            candidate_heads: ApprovedRule::approval_heads(picture),
        };
        let unchecked = ApprovedRule::next_unchecked(&snap);
        if unchecked.is_empty() {
            return Ok(());
        }
        let trial = self.trial;
        let clone = Checkouts::new(trial.state_dir, trial.git, trial.branches).clone_dir(&repo);
        let results: Vec<(String, Option<bool>)> = unchecked
            .into_iter()
            .map(|old| {
                let outcome = self.same(&clone, repo.name.as_str(), picture, old);
                (old.to_string(), outcome)
            })
            .collect();
        let decision = ApprovedRule::decide_approved_note(
            &picture.key,
            picture.head_str(),
            &same,
            &changed,
            &results,
        );
        for change in decision.changes {
            if let Change::NoteText { kind, key, value } = change {
                Keep::on(self.conn).note_put(kind, &key, &value)?;
            }
        }
        Ok(())
    }

    fn same(&self, clone: &Path, repo: &str, picture: &Picture, old: &str) -> Option<bool> {
        let git = self.trial.git;
        let head = picture.head.as_ref()?;
        let old = old.parse::<prw_types::CommitSha>().ok()?;
        if !git.has_commit(clone, &old) {
            git.fetch(clone, &[old.to_string()]).ok()?;
        }
        if !git.has_commit(clone, head) {
            return None;
        }
        if git.is_ancestor(clone, old.as_str(), head.as_str()) {
            return Some(false);
        }
        let main = match self.trial.main_shas.get(repo) {
            Some(sha) if git.has_commit(clone, sha) => sha.to_string(),
            Some(_) => return None,
            None => format!("refs/remotes/origin/{}", picture.base),
        };
        let old_base = git.merge_base(clone, old.as_str(), &main).ok()?;
        let new_base = git.merge_base(clone, head.as_str(), &main).ok()?;
        let spans = ApprovedRule::span_pair(
            old_base.as_str(),
            old.as_str(),
            new_base.as_str(),
            head.as_str(),
        );
        Compared::compare(git, clone, spans.before, spans.now).same
    }
}

#[cfg(test)]
#[path = "tests/approved.rs"]
mod tests;
