use std::path::Path;

use prw_core::config::Settings;
use prw_pr::engine::REBASED_SAME;
use prw_pr::missing::Missing;
use prw_pr::picture::Picture;
use prw_pr::rangediff::{Compared, Span};
use prw_store::checkouts::Checkouts;
use prw_store::keep::Keep;
use prw_store::store::Db;
use prw_types::failure::Failure;

use crate::trial::Trial;

const REBASED_CHANGED: &str = "rebased-changed";

pub(crate) struct Approved<'a> {
    pub trial: &'a Trial<'a>,
    pub conn: &'a Db,
}

impl Approved<'_> {
    pub(crate) fn compare(&self, settings: &Settings, picture: &Picture) -> Result<(), Failure> {
        let wanted = picture.mine
            && !(picture.merged || picture.closed)
            && picture.into_main()
            && picture.merge_facts.review_decision == "APPROVED";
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
        let has = |heads: &str, head: &str| heads.split_whitespace().any(|one| one == head);
        let approvals = Missing::approvals(picture);
        let heads: Vec<&str> = approvals
            .iter()
            .filter_map(|review| review.head.as_ref())
            .map(prw_types::CommitSha::as_str)
            .collect();
        if heads
            .iter()
            .any(|head| *head == picture.head_str() || has(&same, head))
        {
            return Ok(());
        }
        let trial = self.trial;
        let clone = Checkouts::new(trial.state_dir, trial.git, trial.branches).clone_dir(&repo);
        let mut kept = changed.clone();
        for old in heads {
            if has(&kept, old) {
                continue;
            }
            match self.same(&clone, repo.name.as_str(), picture, old) {
                Some(true) => {
                    return Keep::on(self.conn).note_put(
                        REBASED_SAME,
                        &place,
                        format!("{same} {old}").trim(),
                    );
                }
                Some(false) => kept = format!("{kept} {old}").trim().to_string(),
                None => {}
            }
        }
        if kept == changed {
            return Ok(());
        }
        Keep::on(self.conn).note_put(REBASED_CHANGED, &place, &kept)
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
        let (before, now) = (
            Span {
                base: old_base.as_str(),
                head: old.as_str(),
            },
            Span {
                base: new_base.as_str(),
                head: head.as_str(),
            },
        );
        Compared::compare(git, clone, before, now).same
    }
}

#[cfg(test)]
#[path = "tests/approved.rs"]
mod tests;
