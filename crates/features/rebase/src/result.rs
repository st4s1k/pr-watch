use prw_core::config::Settings;
use prw_core::log::{self, OrLog};
use prw_core::sessions::Sessions;
use prw_pr::engine::Ctx;
use prw_pr::lane::{CtxLane, DirectCtx};
use prw_pr::picture::Picture;
use prw_sessions::sender::{Sender, Sent};
use prw_sessions::{record::Record, tell::Tell};
use prw_store::keep;
use prw_types::clock;
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;
use serde::{Deserialize, Serialize};

use crate::guards::Skip;

const KEPT: &str = "rebase-result";
const HELD: &str = "rebase-held";
const PUSHES: usize = 5;

#[derive(Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Last {
    pub state: String,
    pub why: String,
    pub text: String,
    pub detail: String,
    pub at: String,
    pub head: String,
    pub main: String,
    pub new_head: String,
    pub base: String,
    pub patches: Option<bool>,
    pub pushes: Vec<[String; 3]>,
}

pub struct Rebased<'a> {
    pub picture: &'a Picture,
    pub base: &'a str,
    pub onto: &'a str,
    pub new_head: &'a str,
    pub text: String,
    pub patches: Option<bool>,
    pub told: String,
}

impl Last {
    pub fn read(ctx: &Ctx, key: &str) -> Result<Option<Last>, Failure> {
        let kept = keep::Keep::on(ctx.conn).note_get(KEPT, key)?;
        Ok(kept.and_then(|kept| serde_json::from_str(&kept).ok()))
    }

    fn put(ctx: &mut Ctx, key: &str, last: &Last) -> Result<(), Failure> {
        let kept = serde_json::to_string(last).unwrap_or_default();
        keep::Keep::on(ctx.conn).note_put(KEPT, key, &kept)
    }

    fn started(ctx: &Ctx, key: &str, head: &str, main: &str) -> Result<Last, Failure> {
        Ok(Last {
            head: head.into(),
            main: main.into(),
            at: clock::stamp(ctx.now),
            pushes: Self::read(ctx, key)?
                .map(|last| last.pushes)
                .unwrap_or_default(),
            ..Last::default()
        })
    }

    pub fn skipped_in(
        lane: &impl CtxLane,
        state_dir: &StateDir,
        sessions: &dyn Sessions,
        picture: &Picture,
        skip: &Skip,
    ) -> Result<(), Failure> {
        let mut last = lane.read(|ctx| {
            Self::started(
                ctx,
                &picture.key,
                picture.head_str(),
                picture
                    .tip
                    .as_ref()
                    .map_or("", prw_types::CommitSha::as_str),
            )
        })??;
        last.state = "skipped".into();
        last.why = skip.why.into();
        last.text = format!("not rebased: {}", skip.text);
        last.detail.clone_from(&skip.detail);
        let key_s = picture.key.clone();
        lane.write(move |ctx| Self::put(ctx, &key_s, &last))??;
        let again = if skip.why == "lease" && Settings::of(state_dir).auto_rebase() {
            "PR Watch tries again at its next check"
        } else {
            "yours to do"
        };
        let line = format!(
            "PR Watch did not rebase {}: {}, {again}",
            picture.key, skip.text
        );
        Self::tell_ticket_in(lane, state_dir, sessions, picture, &line);
        Ok(())
    }

    pub fn due(ctx: &Ctx, picture: &Picture) -> bool {
        let last = match Self::read(ctx, &picture.key) {
            Ok(Some(last)) => last,
            Ok(None) => return true,
            Err(why) => {
                log::action(&format!(
                    "{}: not rebased at this check because its last rebase could not be read: {why}",
                    picture.key
                ));
                return false;
            }
        };
        crate::rules::rebase::RebaseRule::last_due(
            &last.state,
            &last.head,
            &last.main,
            picture.head_str(),
            picture.tip.as_ref(),
        )
    }

    pub fn resend(ctx: &mut Ctx, state_dir: &StateDir, sessions: &dyn Sessions) {
        for (key, line) in keep::Keep::on(ctx.conn).notes(HELD).unwrap_or_default() {
            match ctx.picture(&key) {
                Ok(picture) => {
                    Self::tell_ticket_in(&DirectCtx::on(ctx), state_dir, sessions, &picture, &line);
                }
                Err(why) => log::action(&format!(
                    "{key}: its held rebase line stays for the next check because the PR was not read: {why}"
                )),
            }
        }
    }

    pub(crate) fn tell_ticket_in(
        lane: &impl CtxLane,
        state_dir: &StateDir,
        sessions: &dyn Sessions,
        picture: &Picture,
        line: &str,
    ) {
        enum TellCheck {
            Clear,
            Unread(String),
            Off,
            Send(Box<Record>),
        }
        let key = picture.key.as_str();
        let Some(ref ticket) = picture.ticket else {
            return;
        };
        let Ok(check) = lane.read(|ctx| {
            let found = match Record::of_ticket(ctx.conn, ticket) {
                Ok(found) => found,
                Err(why) => return TellCheck::Unread(why.to_string()),
            };
            let Some(session) = found.filter(|session| {
                session.state != "ended" && !Tell::of(session.id.as_str(), key).stopped(ctx.conn)
            }) else {
                return TellCheck::Clear;
            };
            if !keep::Keep::on(ctx.conn)
                .switch(key, "auto_fix")
                .ok()
                .flatten()
                .unwrap_or(true)
            {
                return TellCheck::Off;
            }
            TellCheck::Send(Box::new(session))
        }) else {
            return;
        };
        let key_s = key.to_string();
        let session = match check {
            TellCheck::Clear => {
                lane.write(move |ctx| {
                    keep::Keep::on(ctx.conn)
                        .note_del(HELD, &key_s)
                        .or_log("held rebase note");
                })
                .or_log("held rebase note");
                return;
            }
            TellCheck::Unread(why) => {
                log::action(&format!(
                    "{key}: its rebase line stays for the next check because the ticket's session was not read: {why}"
                ));
                Self::hold_in(lane, key_s, line);
                return;
            }
            TellCheck::Off => return,
            TellCheck::Send(session) => session,
        };
        match Sender::new(state_dir, sessions).send(&session, line) {
            Ok(Sent::Typed) => lane
                .write(move |ctx| {
                    keep::Keep::on(ctx.conn)
                        .note_del(HELD, &key_s)
                        .or_log("held rebase note");
                })
                .or_log("held rebase note"),
            Ok(Sent::NotNow(_)) => Self::hold_in(lane, key_s, line),
            Err(why) => log::action(&format!(
                "{key}: the session {} was not told of the rebase: {why}",
                session.id
            )),
        }
    }

    fn hold_in(lane: &impl CtxLane, key: String, line: &str) {
        let line = line.to_string();
        lane.write(move |ctx| {
            keep::Keep::on(ctx.conn)
                .note_put(HELD, &key, &line)
                .or_log("held rebase note");
        })
        .or_log("held rebase note");
    }
}

impl Rebased<'_> {
    pub fn keep_in(
        self,
        lane: &impl CtxLane,
        state_dir: &StateDir,
        sessions: &dyn Sessions,
    ) -> Result<(), Failure> {
        let (key, head) = (self.picture.key.as_str(), self.picture.head_str());
        let mut last = lane.read(|ctx| Last::started(ctx, key, head, self.onto))??;
        last.state = "rebased".into();
        last.text = self.text;
        last.new_head = self.new_head.into();
        last.base = self.base.into();
        last.patches = self.patches;
        last.pushes
            .push([head.into(), self.new_head.into(), self.onto.into()]);
        let from = last.pushes.len().saturating_sub(PUSHES);
        last.pushes.drain(..from);
        let key_s = key.to_string();
        lane.write(move |ctx| Last::put(ctx, &key_s, &last))??;
        Last::tell_ticket_in(lane, state_dir, sessions, self.picture, &self.told);
        Ok(())
    }
}
