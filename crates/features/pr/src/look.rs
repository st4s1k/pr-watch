use prw_core::config::Settings;
use prw_core::state::State;
use prw_store::check::{AutoBranch, AutoWork};
use prw_store::pass::Pass;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_store::{door, keep};
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;

use crate::call;
use crate::cutread::CutHold;
use crate::debate::Debate;
use crate::engine::{
    main_key, PrGate, PrivateHead, MAIN_RED, PASS_ENDED, PASS_MARK, PR, RERUN, STAGED_UNREAD,
};
use crate::fact::{Fact, BEFORE_FACT, CALLED_FOR};
use crate::items::{ItemRow, DETAIL};
use crate::jobs::Job;
use crate::picture::{Mark, Picture, StagedFlags};
use crate::pictureshelf::{BuiltKey, BuiltPicture, PictureShelf};
use crate::pr::Pr;
use crate::refusal::Refusal;
use crate::waits::Held;
use std::rc::Rc;

const FIRST_CHECK_SECS: i64 = 30 * 60;

pub trait Reads {
    fn db(&self) -> &Db;
    fn registry(&self) -> &Registry;

    fn existing(&self, pr: &str, id: &str) -> bool {
        keep::Keep::on(self.db())
            .note_get(DETAIL, &format!("{pr}/{id}"))
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
            .is_some_and(|detail| detail["existing"] == true)
    }
}

#[derive(Clone)]
pub struct Look<'a> {
    pub conn: &'a Db,
    pub state_dir: &'a StateDir,
    pub reg: &'a Registry,
    pub now: i64,
    pub settings: Settings,
    pub auto_work: AutoWork,
    pub auto_branch: AutoBranch,
    pub pictures: PictureShelf,
}

impl Reads for Look<'_> {
    fn db(&self) -> &Db {
        self.conn
    }

    fn registry(&self) -> &Registry {
        self.reg
    }
}

impl<'a> Look<'a> {
    pub fn new(
        conn: &'a Db,
        reg: &'a Registry,
        state_dir: &'a StateDir,
        settings: &Settings,
        now: i64,
    ) -> Look<'a> {
        Look {
            conn,
            state_dir,
            reg,
            now,
            settings: settings.clone(),
            auto_work: AutoWork::of(settings),
            auto_branch: AutoBranch::of(settings),
            pictures: PictureShelf::new(),
        }
    }

    #[must_use]
    pub fn with_pictures(mut self, pictures: PictureShelf) -> Self {
        self.pictures = pictures;
        self
    }

    pub fn picture(&self, key: &str) -> Result<Picture, Failure> {
        self.shared_picture(key).map(|shared| (*shared).clone())
    }

    pub fn shared_picture(&self, key: &str) -> Result<Rc<Picture>, Failure> {
        self.conn.read(|_| self.built(key, false))
    }

    pub fn fresh_picture(&self, key: &str) -> Result<Picture, Failure> {
        self.conn
            .read(|_| self.built(key, true))
            .map(|shared| (*shared).clone())
    }

    pub(crate) fn waiting_first_check(picture: &Picture, now: i64) -> bool {
        let end = picture.merge_facts.head_at + FIRST_CHECK_SECS;
        picture.mine && picture.checks.total == 0 && now < end
    }

    fn built(&self, key: &str, fresh: bool) -> Result<Rc<Picture>, Failure> {
        let built_key = BuiltKey {
            stamp: self.conn.write_stamp(key).map_err(Failure::from)?,
            working: self.settings.working_at(self.now),
            auto_work: self.auto_work,
            auto_branch: self.auto_branch,
            review_max_lines: self.settings.review_max_lines(),
        };
        if !fresh {
            if let Some(found) = self.pictures.get_built(key, built_key, self.now) {
                return Ok(found);
            }
        }
        let picture = Rc::new(self.build(key, fresh)?);
        let waiting_first_check = Self::waiting_first_check(&picture, self.now);
        self.pictures.keep_built(
            key,
            BuiltPicture {
                picture: Rc::clone(&picture),
                key: built_key,
                waiting_first_check,
            },
        );
        Ok(picture)
    }

    fn build(&self, key: &str, fresh: bool) -> Result<Picture, Failure> {
        self.pictures.record_build();
        let stored = if fresh {
            self.pictures.fresh(self.conn, key)?
        } else {
            self.pictures.get(self.conn, key)?
        };
        let mut picture = match stored {
            Some(facts) => (*facts).clone(),
            None => Picture {
                key: key.into(),
                mine: true,
                ..Picture::default()
            },
        };
        picture.settle_closed(self.conn);
        picture.talk.change_asked = keep::Keep::on(self.conn).change_open(key)?;
        picture.handed = u32::try_from(
            ItemRow::list(self, key)?
                .iter()
                .filter(|row| row.kind == "change" && row.state == "open")
                .count(),
        )
        .unwrap_or(u32::MAX);
        picture.findings = picture
            .findings
            .max(u32::try_from(ItemRow::open_findings(self, key)?.len()).unwrap_or(u32::MAX));
        let debating = Debate::of(key).debating(self.conn)?;
        picture.debating = u32::try_from(debating.len()).unwrap_or(u32::MAX);
        picture.talk.debate_unread = debating.iter().any(|one| one.unread_since.is_some());
        picture.private_head = PrivateHead::get(self.conn, key)?.and_then(|sha| sha.parse().ok());
        picture.read_app_draft(self.conn);
        let settings = &self.settings;
        picture.pass.active = Pass::is_active(self.conn, key)?;
        let own = keep::Keep::on(self.conn).switch(key, keep::AUTO_REVIEW)?;
        let auto = own.unwrap_or_else(|| settings.private_review_starts())
            && settings
                .review_max_lines()
                .is_none_or(|max| picture.size <= max);
        picture.pass.coming = picture.pass.active || (picture.mine && auto);
        picture.ended_head = keep::Keep::on(self.conn)
            .note_get(PASS_ENDED, key)?
            .and_then(|sha| sha.parse().ok());
        picture.marked = keep::Keep::on(self.conn)
            .note_get(PASS_MARK, key)?
            .and_then(|kept| serde_json::from_str::<Mark>(&kept).ok())
            .filter(|mark| mark.head == picture.head)
            .unwrap_or_default();
        picture.staged.fixes = Picture::fix_staged(self.conn, key)?;
        picture.staged.unread = picture.staged.fixes
            && keep::Keep::on(self.conn)
                .note_get(STAGED_UNREAD, key)?
                .is_some();
        picture.staged.hold_push = StagedFlags::held(
            self.auto_work.push,
            keep::Keep::on(self.conn)
                .switch(key, "auto_push")?
                .unwrap_or(false),
        );
        self.merge_facts(&mut picture)?;
        Ok(picture)
    }

    fn merge_facts(&self, picture: &mut Picture) -> Result<(), Failure> {
        let key = picture.key.as_str();
        picture.check_flags.rerun_due = picture.checks.failing > 0
            && !picture.your_draft()
            && keep::Keep::on(self.conn).note_get(RERUN, key)?.as_deref()
                != Some(picture.head_str());
        picture.merge_flags.retry =
            Refusal::of(self.conn, key)?.is_none_or(|refusal| !refusal.yours(picture.head_str()));
        picture.check_flags.main_red = keep::Keep::on(self.conn)
            .note_get(MAIN_RED, &main_key(key, &picture.base))?
            .is_some();
        picture.held = Held::of(self.conn, picture)?.map(|held| held.text);
        picture.same_heads = Picture::same_heads_of(self.conn, key, picture.head_str())?;
        picture.first_check_until = self.first_check_until(picture)?;
        let kept = door::Kept::read(self.conn, PR, key)?;
        picture.check_flags.called = kept.as_ref().is_some_and(|kept| {
            Pr::parse(&kept.state) == Some(Pr::YourCall)
                && Job::of_call(&kept.why) == Some(Job::Check)
        });
        if let Some(kept) = kept {
            picture.cut_hold = CutHold::of(self.conn, key, &kept)?;
            picture.last_fact = Fact::noted(self.conn, BEFORE_FACT, key, kept.since)?;
            let unnoted = call::for_open_work(&kept.why).then_some(Fact::Findings);
            picture.called_for = Fact::noted(self.conn, CALLED_FOR, key, kept.since)?.or(unnoted);
            if Pr::parse(&kept.state) == Some(Pr::WaitingForGate) {
                picture.gate_resume =
                    PrGate::read(self.conn, key)?.and_then(|gate| gate.resume_state());
            }
        }
        picture.merge_flags.hold = !(self.auto_branch.merge
            && keep::Keep::on(self.conn)
                .switch(key, "auto_merge")?
                .unwrap_or(true));
        let card_rebase = keep::Keep::on(self.conn)
            .switch(key, "auto_rebase")?
            .unwrap_or(true);
        let stays = door::MoveRow::last(self.conn, PR, key)?.is_some_and(|row| {
            matches!(
                Pr::parse(&row.from),
                Some(Pr::BehindMain | Pr::ConflictsWithMain | Pr::Reworking)
            )
        });
        picture.merge_flags.rebase_lifts =
            self.auto_branch.rebase && card_rebase && self.settings.working_at(self.now) && !stays;
        Ok(())
    }

    fn first_check_until(&self, picture: &Picture) -> Result<Option<i64>, Failure> {
        if !Self::waiting_first_check(picture, self.now) {
            return Ok(None);
        }
        let end = picture.merge_facts.head_at + FIRST_CHECK_SECS;
        let has_checks = keep::Keep::on(self.conn)
            .picture_keys(PR)?
            .iter()
            .filter(|key| **key != picture.key && PrKey::same_repo(&picture.key, key))
            .filter_map(|key| Picture::kept_on(self.conn, &self.pictures, key))
            .any(|other| other.checks.total > 0);
        Ok(has_checks.then_some(end))
    }
}

#[cfg(test)]
#[path = "tests/look.rs"]
mod tests;
