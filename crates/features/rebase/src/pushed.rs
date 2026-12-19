use prw_core::config::Settings;
use prw_core::log;
use prw_pr::engine::{Ctx, REBASED_SAME};
use prw_pr::lane::{CtxLane, DirectCtx};
use prw_pr::rangediff::Span;
use prw_pr::readat::ReadAt;
use prw_push::carry::Carry;
use prw_store::keep;
use prw_store::shell::{Shell, ShellError};
use prw_types::failure::Failure;
use prw_types::footer::Footer;
use prw_types::prkey::PrKey;

use crate::note::Why;
use crate::rebase::Rebase;
use crate::result::Rebased;
use crate::rules::pushed::{PushedRule, PushedSnap};

pub struct Pushed<'a> {
    pub why: Why,
    pub base: (&'a str, &'a str),
    pub since: Option<&'a str>,
}

impl Pushed<'_> {
    fn same_as_before(
        lane: &impl CtxLane,
        key: &str,
        head: Option<prw_types::CommitSha>,
        new_head: &str,
        same: Option<bool>,
    ) -> Result<(), Failure> {
        let key_s = key.to_string();
        let old_s = head.as_ref().map(ToString::to_string).unwrap_or_default();
        let before_same = lane.read(|ctx| {
            keep::Keep::on(ctx.conn).note_get(REBASED_SAME, &format!("{key_s}/{old_s}"))
        })??;
        let Some(read) = ReadAt::of(
            head,
            0,
            PushedSnap {
                key: key_s,
                before_same,
                new_head: new_head.to_string(),
                same,
            },
        ) else {
            return Ok(());
        };
        let decision = PushedRule::same_as_before_decision(&read);
        if decision.changes.is_empty() {
            return Ok(());
        }
        lane.write(move |ctx| {
            Shell {
                reg: ctx.reg,
                now: ctx.now,
            }
            .apply_changes(ctx.conn, &decision.changes)
            .map(|_| ())
            .map_err(ShellError::into_failure)
        })?
    }

    pub fn after(&self, ctx: &mut Ctx, rebase: &Rebase) -> Result<(), Failure> {
        self.after_in(&DirectCtx::on(ctx), rebase)
    }

    pub fn after_in(&self, lane: &impl CtxLane, rebase: &Rebase) -> Result<(), Failure> {
        let Rebase {
            rebases,
            repo,
            folder,
            picture,
            ..
        } = *rebase;
        let (state_dir, git) = (rebases.state_dir, rebases.git);
        let key = picture.key.as_str();
        let sha = |name: &str| {
            git.resolve(folder, name)
                .map(|sha| sha.to_string())
                .unwrap_or_default()
        };
        let (onto, now) = (sha(self.base.1), sha("HEAD"));
        let old_base = self.since.map_or_else(
            || {
                git.merge_base(folder, picture.head_str(), &onto)
                    .map(|sha| sha.to_string())
                    .unwrap_or_default()
            },
            String::from,
        );
        let carry = Carry {
            git,
            folder,
            key,
            base: self.base.0,
            old: Span {
                base: &old_base,
                head: picture.head_str(),
            },
            new: Span {
                base: &onto,
                head: &now,
            },
        };
        let compared = carry.compared();
        if compared.same == Some(true) {
            Self::same_as_before(lane, key, picture.head.clone(), &now, compared.same)?;
            carry.review_in(lane, &compared)?;
        }
        let words = self.why.words(self.base.0, &onto, picture.head_str(), &now);
        let patches = self.why.patches(&compared);
        let rebased = Rebased {
            picture,
            base: self.base.0,
            onto: &onto,
            new_head: &now,
            text: words.clone(),
            patches: compared.same,
            told: self
                .why
                .session_line(key, self.base.0, &onto, &now, &compared),
        };
        rebased.keep_in(lane, state_dir, rebase.rebases.sessions)?;
        let check = Settings::of(state_dir).rebase_check(&repo.name);
        let body = Why::text(&words, &patches, &check);
        let pr_key: PrKey = key.parse()?;
        let number = pr_key.number();
        let posted = rebases
            .host
            .comment_once(repo, number, &Footer::Short.add(&body))
            .landed();
        if let Err(failed) = posted {
            log::action(&format!("{key}: no comment after the push: {failed}"));
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/pushed.rs"]
mod tests;
