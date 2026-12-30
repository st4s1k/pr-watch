use prw_core::log::{self, OrLog};
use prw_core::session::Kind;
use prw_core::table::Who;
use prw_pr::engine::Ctx;
use prw_pr::lane::{CtxLane, DirectCtx};
use prw_sessions::{end::End, lane::OfCtx, record::Record};
use prw_store::keep;
use prw_store::pass::PassEvent;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;

use crate::holds::Hold;
use crate::hung::Hung;
use crate::lockbody::StopCause;
use crate::pass::ReviewPass;
use crate::queue::Entry;
use crate::rules::press::PressRule;
use crate::short;
use crate::stops::Stops;

use super::{NamedPr, Press, Said, StoppedNote, REVIEW_STOPPED};

struct StopInfo {
    mine: bool,
    head: Option<String>,
    claude: String,
    short: bool,
}

impl StopInfo {
    fn read(ctx: &Ctx, key: &str) -> StopInfo {
        let (mine, head) = match ctx.picture(key) {
            Ok(picture) => (picture.mine, Some(picture.head_str().to_string())),
            Err(_) => Self::queued_as(ctx, key),
        };
        let claude = ReviewPass::of(key)
            .session(ctx)
            .ok()
            .flatten()
            .and_then(|id| id.parse().ok())
            .and_then(|sid| Record::get(ctx.conn, &sid).ok().flatten())
            .and_then(|session| session.conversation)
            .map(|conv| conv.to_string())
            .unwrap_or_default();
        StopInfo {
            mine,
            head,
            claude,
            short: short::Kind::of(ctx.conn, key).is_some(),
        }
    }

    fn queued_as(ctx: &Ctx, key: &str) -> (bool, Option<String>) {
        match Entry::get(ctx.conn, key) {
            Ok(Some(entry)) => (entry.mine, Some(entry.head)),
            Ok(None) => (false, None),
            Err(why) => {
                log::action(&format!(
                    "{key}: your Stop holds no head, because its place in the queue could not be read: {}",
                    why.line
                ));
                (false, None)
            }
        }
    }
}

pub(super) struct PressStop<'a> {
    press: &'a Press<'a>,
}

impl<'a> PressStop<'a> {
    pub(super) fn of(press: &'a Press<'a>) -> Self {
        Self { press }
    }

    pub(super) fn stop(&self, ctx: &mut Ctx, pr: &PrKey) -> Said {
        self.stop_in(&DirectCtx::on(ctx), pr)
    }

    pub(super) fn stop_in(&self, lane: &impl CtxLane, pr: &PrKey) -> Said {
        let state_dir = self.press.start.parts.state_dir;
        let NamedPr { key, toast } = match Press::named(state_dir, pr) {
            Ok(named) => named,
            Err(said) => return said,
        };
        let read = lane.read(|ctx| {
            let pass = ReviewPass::of(&key);
            let state = pass.state(ctx).ok().flatten().unwrap_or_default();
            let version = pass.version(ctx).unwrap_or(0);
            (state, version, StopInfo::read(ctx, &key))
        });
        let (state, version, info) = match read {
            Ok(read) => read,
            Err(why) => return Press::failed(&toast, why.line),
        };
        let ended = match PressRule::decide_stop(&state, &toast) {
            Ok(true) => Self::stop_queued_in(lane, &key, version, info),
            Ok(false) => {
                let res = Hung::of(
                    state_dir,
                    self.press.start.parts.sessions,
                    self.press.start.parts.programs,
                )
                .end_running_in(
                    lane,
                    &key,
                    PassEvent::Stop,
                    Who::You,
                    StopCause::StopPressed,
                    Some(version),
                );
                match res {
                    Ok(_) => Self::stop_finish_in(lane, &key, info),
                    Err(why) => Err(why),
                }
            }
            Err(said) => return said,
        };
        if let Err(why) = ended {
            return Press::failed(&toast, why.line);
        }
        self.press.next_and_write_in(lane);
        Said::new(true, format!("{toast}: stopped"))
    }

    fn stop_queued_in(
        lane: &impl CtxLane,
        key: &str,
        version: i64,
        info: StopInfo,
    ) -> Result<(), Failure> {
        let key_s = key.to_string();
        lane.write(move |ctx| -> Result<(), Failure> {
            let pass = ReviewPass::of(&key_s);
            pass.assert_version(ctx, version)?;
            pass.advance(ctx, PassEvent::Drop, Who::App)?;
            pass.stopped_on(ctx)?;
            Self::stop_write_cleanup(ctx, &key_s, info)
        })?
    }

    fn stop_finish_in(lane: &impl CtxLane, key: &str, info: StopInfo) -> Result<(), Failure> {
        let key_s = key.to_string();
        lane.write(move |ctx| Self::stop_write_cleanup(ctx, &key_s, info))?
    }

    fn stop_write_cleanup(ctx: &mut Ctx, key: &str, info: StopInfo) -> Result<(), Failure> {
        if let Some(head) = info.head.as_deref().filter(|_| !info.short) {
            Stops::hold(ctx.conn, key, head)?;
        }
        Entry::del(ctx.conn, key)?;
        Hold::clear(ctx.conn, key)?;
        if !info.mine {
            if let Some(head) = info.head.filter(|head| !head.is_empty()) {
                let note = StoppedNote {
                    head,
                    claude: info.claude,
                };
                keep::Keep::on(ctx.conn)
                    .note_put(
                        REVIEW_STOPPED,
                        key,
                        &serde_json::to_string(&note).unwrap_or_default(),
                    )
                    .or_log("review stopped note");
            }
        }
        Ok(())
    }

    pub(super) fn close_in(&self, lane: &impl CtxLane, pr: &PrKey) -> Said {
        let state_dir = self.press.start.parts.state_dir;
        let NamedPr { key, toast } = match Press::named(state_dir, pr) {
            Ok(named) => named,
            Err(said) => return said,
        };
        let session = lane.read(|ctx| -> Result<Option<Record>, Said> {
            if matches!(
                ReviewPass::of(&key).state(ctx).ok().flatten().as_deref(),
                Some("running" | "paused" | "ending")
            ) {
                return Err(Press::failed(
                    &toast,
                    "its review has not ended: Stop ends it",
                ));
            }
            Ok(Record::of_pr(ctx.conn, &key)
                .ok()
                .flatten()
                .filter(|session| session.kind == Kind::Review))
        });
        let session = match session {
            Ok(Ok(session)) => session,
            Ok(Err(said)) => return said,
            Err(why) => return Press::failed(&toast, why.line),
        };
        match session {
            Some(session) => {
                match End::of(
                    state_dir,
                    self.press.start.parts.sessions,
                    self.press.start.parts.programs,
                )
                .close_in(&OfCtx(lane), &session)
                {
                    Ok(_) => Said::new(true, format!("{toast}: its session is closed")),
                    Err(why) => Press::failed(&toast, why),
                }
            }
            None => Press::failed(&toast, "no session is open"),
        }
    }
}
