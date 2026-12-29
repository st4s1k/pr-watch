use prw_core::log::{self, OrLog};
use prw_core::table::Who;
use prw_pr::engine::Ctx;
use prw_pr::lane::CtxLane;
#[cfg(test)]
use prw_pr::lane::DirectCtx;
use prw_sessions::record::Record;
use prw_sessions::sender::{Sender, Sent};
use prw_store::keep;
use prw_store::pass::PassEvent;
use prw_types::failure::{usage, Failure};
use prw_types::SessionId;

use super::Start;
use crate::holds::Hold;
use crate::pass::ReviewPass;

pub(super) const CONTINUE_HELD: &str = "continue-held";
const GO_ON: &str = "continue";

pub(super) struct StartResume<'a> {
    start: &'a Start<'a>,
}

impl<'a> StartResume<'a> {
    pub(super) fn of(start: &'a Start<'a>) -> Self {
        Self { start }
    }

    pub(super) fn resume_in(
        &self,
        lane: &impl CtxLane,
        key: &str,
        version: Option<i64>,
    ) -> Result<(), Failure> {
        let key_s = key.to_string();
        let host = lane.write(move |ctx| {
            let pass = ReviewPass::of(&key_s);
            if let Some(expected) = version {
                pass.assert_version(ctx, expected)?;
            }
            pass.advance(ctx, PassEvent::Resume, Who::App)?;
            Hold::clear(ctx.conn, &key_s)?;
            pass.resume_next(ctx, None)?;
            Ok::<_, Failure>(Self::host_of(ctx, &key_s))
        })??;
        self.go_on_host_in(lane, key, host);
        Ok(())
    }

    fn host_of(ctx: &Ctx, key: &str) -> Result<Option<SessionId>, Failure> {
        let Some(sid) = ReviewPass::of(key)
            .session(ctx)?
            .and_then(|id| id.parse().ok())
        else {
            return Ok(None);
        };
        let session = Record::get(ctx.conn, &sid).map_err(usage)?;
        Ok(session.and_then(|session| session.host))
    }

    fn running_host_of(ctx: &Ctx, key: &str) -> Result<Option<SessionId>, Failure> {
        if ReviewPass::of(key).state(ctx)?.as_deref() != Some("running") {
            return Ok(None);
        }
        Self::host_of(ctx, key)
    }

    fn unread_host(key: &str, why: &Failure) {
        log::action(&format!(
            "{key}: its \"{GO_ON}\" stays for the next check because its review session was not read: {}",
            why.line
        ));
    }

    #[cfg(test)]
    pub(super) fn go_on(&self, ctx: &mut Ctx, key: &str) {
        let host = Self::host_of(ctx, key);
        self.go_on_host_in(&DirectCtx::on(ctx), key, host);
    }

    fn go_on_host_in(
        &self,
        lane: &impl CtxLane,
        key: &str,
        host: Result<Option<SessionId>, Failure>,
    ) {
        let host = match host {
            Ok(Some(host)) => host,
            Ok(None) => return,
            Err(why) => {
                Self::unread_host(key, &why);
                return Self::hold_go_on_in(lane, key);
            }
        };
        match Sender::new(self.start.parts.state_dir, self.start.parts.sessions)
            .to_host(&host, GO_ON)
        {
            Ok(Sent::NotNow(_)) => Self::hold_go_on_in(lane, key),
            sent => sent.or_log("tell review session"),
        }
    }

    fn hold_go_on_in(lane: &impl CtxLane, key: &str) {
        let key_s = key.to_string();
        lane.write(move |ctx| {
            keep::Keep::on(ctx.conn)
                .note_put(CONTINUE_HELD, &key_s, GO_ON)
                .or_log("held continue note");
        })
        .or_log("held continue note");
    }

    pub(super) fn escape_in(&self, lane: &impl CtxLane, key: &str) {
        let key_s = key.to_string();
        let host = lane
            .write(move |ctx| {
                keep::Keep::on(ctx.conn)
                    .note_del(CONTINUE_HELD, &key_s)
                    .or_log("held continue note");
                Self::host_of(ctx, &key_s)
            })
            .flatten();
        match host {
            Ok(Some(host)) => self
                .start
                .parts
                .sessions
                .press(&host, b"\x1b")
                .or_log("escape review session"),
            Ok(None) => {}
            Err(why) => log::action(&format!(
                "{key}: no Escape pressed because its review session was not read: {}",
                why.line
            )),
        }
    }

    pub(super) fn send_held_in(&self, lane: &impl CtxLane) {
        let Ok(items) = lane.read(|ctx| {
            keep::Keep::on(ctx.conn)
                .notes(CONTINUE_HELD)
                .unwrap_or_default()
                .into_iter()
                .map(|(key, _)| {
                    let host = Self::running_host_of(ctx, &key);
                    (key, host)
                })
                .collect::<Vec<_>>()
        }) else {
            return;
        };
        let mut drop_keys = Vec::new();
        let sender = Sender::new(self.start.parts.state_dir, self.start.parts.sessions);
        for (key, host) in items {
            let host = match host {
                Ok(Some(host)) => host,
                Ok(None) => {
                    drop_keys.push(key);
                    continue;
                }
                Err(why) => {
                    Self::unread_host(&key, &why);
                    continue;
                }
            };
            if matches!(sender.to_host(&host, GO_ON), Ok(Sent::Typed)) {
                drop_keys.push(key);
            }
        }
        if !drop_keys.is_empty() {
            lane.write(move |ctx| {
                for key in drop_keys {
                    keep::Keep::on(ctx.conn)
                        .note_del(CONTINUE_HELD, &key)
                        .or_log("held continue note");
                }
            })
            .or_log("held continue note");
        }
    }
}
