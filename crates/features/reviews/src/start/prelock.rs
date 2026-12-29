use prw_core::config::Settings;
use prw_core::log::{self, OrLog};
use prw_core::session::Kind;
use prw_pr::engine::Ctx;
use prw_pr::lane::CtxLane;
use prw_pr::picture::Picture;
use prw_sessions::lane::OfCtx;
use prw_sessions::options::{Job, Pass};
use prw_sessions::record::Record;
use prw_store::keep;
use prw_types::failure::{refused, Failure};
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;

use super::Start;
use crate::claim::Claim;
use crate::closes::Close;
use crate::Error;

pub(super) const UNSTARTED: &str = "review-unstarted";

pub(super) enum PreLock {
    None,
    Blocked,
    Locked {
        repo: Repo,
        session_id: String,
        info: String,
    },
}

pub(super) struct StartLock<'a> {
    start: &'a Start<'a>,
}

impl<'a> StartLock<'a> {
    pub(super) fn of(start: &'a Start<'a>) -> Self {
        Self { start }
    }

    pub(super) fn locks_its_pr(picture: &Picture, short: Option<&crate::short::Kind>) -> bool {
        !picture.mine && short.is_none()
    }

    pub(super) fn pre_lock_in(
        &self,
        lane: &impl CtxLane,
        pr_key: &PrKey,
        pass: Pass,
        resuming: bool,
        by_hand: bool,
    ) -> Result<PreLock, Error> {
        let Some(host) = self.start.parts.host else {
            return Ok(PreLock::None);
        };
        let key = pr_key.to_string();
        if lane.read(|ctx| Self::unstarted_at_head(ctx, &key))?? {
            return Ok(PreLock::None);
        }
        let repo = pr_key.repo();
        let Some(repo_cfg) = pr_key.repo_name().and_then(|name| {
            Settings::of(self.start.parts.state_dir)
                .repo_with_login(&name, self.start.parts.account())
        }) else {
            return Ok(PreLock::None);
        };
        prw_sessions::end::End::of(
            self.start.parts.state_dir,
            self.start.parts.sessions,
            self.start.parts.programs,
        )
        .reap_in(&OfCtx(lane))
        .map_err(refused)?;
        let holding = lane.read(|ctx| Close::holding(ctx, &key))??;
        for older in holding {
            if !self
                .start
                .close()
                .replace_in(lane, &key, older.id.as_str())?
            {
                prw_core::log::action(&format!(
                    "{key}: the review did not start: {} holds {key}",
                    older.id
                ));
                return Ok(PreLock::Blocked);
            }
        }
        let number = pr_key.number().to_string();
        let base_id = Job {
            kind: Kind::Review,
            repo,
            pr: &number,
            ticket: "",
            folder: None,
            input: "",
            short: false,
            pass,
            model: None,
        }
        .name();
        let session_id = lane.read(|ctx| {
            Record::next_id(ctx.conn, &base_id, &key, Kind::Review, resuming).map_err(refused)
        })??;
        let next = session_id.clone();
        lane.write(move |ctx| -> Result<(), Failure> {
            let older = Claim::held(ctx.conn, &key, ctx.now)?.filter(|one| one.session != next);
            if let Some(older) = older {
                older.release_if_ended(ctx, &key)?;
            }
            Ok(())
        })??;
        let close = self.start.close();
        let info = self.start.parts.session_words(host, &close).start_pass_in(
            lane,
            &repo_cfg,
            pr_key,
            &session_id,
            by_hand,
        )?;
        Ok(PreLock::Locked {
            repo: repo_cfg,
            session_id,
            info,
        })
    }

    pub(super) fn undo_pre_lock_in(
        &self,
        lane: &impl CtxLane,
        pr: &PrKey,
        pre_locked: Option<&(Repo, String)>,
        head: &str,
    ) {
        let Some((repo, session)) = pre_locked else {
            return;
        };
        if self.cancel_pre_lock_in(lane, repo, pr, session) {
            Self::note_unstarted_in(lane, &pr.to_string(), head);
        }
    }

    pub(super) fn cancel_pre_lock_in(
        &self,
        lane: &impl CtxLane,
        repo: &Repo,
        pr: &PrKey,
        session: &str,
    ) -> bool {
        let Some(host) = self.start.parts.host else {
            return false;
        };
        let key = pr.to_string();
        match lane.read(|ctx| Close::holding(ctx, &key)).flatten() {
            Ok(holding) if holding.iter().any(|held| held.id.as_str() == session) => return false,
            Ok(_) => {}
            Err(why) => {
                log::action(&format!(
                    "{key}: the pre-start lock stays: its sessions could not be read: {why}"
                ));
                return false;
            }
        }
        let close = self.start.close();
        self.start
            .parts
            .session_words(host, &close)
            .cancel_start_in(lane, repo, pr, session);
        true
    }

    fn unstarted_at_head(ctx: &Ctx, key: &str) -> Result<bool, Failure> {
        let Some(head) = keep::Keep::on(ctx.conn).note_get(UNSTARTED, key)? else {
            return Ok(false);
        };
        Ok(head == ctx.picture(key)?.head_str())
    }

    fn note_unstarted_in(lane: &impl CtxLane, key: &str, head: &str) {
        let (key_s, head_s) = (key.to_string(), head.to_string());
        lane.write(move |ctx| {
            keep::Keep::on(ctx.conn)
                .note_put(UNSTARTED, &key_s, &head_s)
                .or_log("review unstarted note");
        })
        .or_log("review unstarted note");
    }
}
