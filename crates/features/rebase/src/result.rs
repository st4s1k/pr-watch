use prw_core::config::Settings;
use prw_core::log::{self, OrLog};
use prw_core::sessions::Sessions;
use prw_pr::autofix::FixOwner;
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

use crate::guards::{Skip, BASE_GONE};
use crate::rules::rebase::RebaseRule;

const KEPT: &str = "rebase-result";
const HELD: &str = "rebase-held";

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

    fn started(ctx: &Ctx, head: &str, main: &str) -> Last {
        Last {
            head: head.into(),
            main: main.into(),
            at: clock::stamp(ctx.now),
            ..Last::default()
        }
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
                picture.head_str(),
                picture
                    .tip
                    .as_ref()
                    .map_or("", prw_types::CommitSha::as_str),
            )
        })?;
        last.state = "skipped".into();
        last.why = skip.why.into();
        last.text = format!("not rebased: {}", skip.text);
        last.detail.clone_from(&skip.detail);
        let key_s = picture.key.clone();
        let before = lane.read(|ctx| Self::read(ctx, &key_s))??;
        if before.is_some_and(|before| last.outcome() == before.outcome()) {
            return Ok(());
        }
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

    fn outcome(&self) -> [&str; 6] {
        [
            &self.state,
            &self.why,
            &self.text,
            &self.detail,
            &self.head,
            &self.main,
        ]
    }

    pub fn due(ctx: &Ctx, picture: &Picture) -> Result<bool, Failure> {
        let last = Self::read(ctx, &picture.key).map_err(|why| Failure {
            line: format!("{}: its last rebase could not be read: {why}", picture.key),
            ..why
        })?;
        Ok(last.is_none_or(|last| {
            last.why == BASE_GONE
                || RebaseRule::last_due(
                    &last.state,
                    &last.head,
                    &last.main,
                    picture.head_str(),
                    picture.tip.as_ref(),
                )
        }))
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
            Send(Box<Record>),
        }
        let key = picture.key.as_str();
        let Some(ref ticket) = picture.ticket else {
            Self::drop_held_in(lane, key.to_string());
            return;
        };
        let Ok(check) = lane.read(|ctx| {
            let found = match Record::of_ticket(ctx.conn, ticket) {
                Ok(found) => found.filter(|session| session.state != "ended"),
                Err(why) => {
                    return TellCheck::Unread(format!("the ticket's session was not read: {why}"))
                }
            };
            let Some(session) = found else {
                return TellCheck::Clear;
            };
            match Tell::of(session.id.as_str(), key).stopped(ctx.conn) {
                Ok(true) => return TellCheck::Clear,
                Ok(false) => {}
                Err(why) => {
                    return TellCheck::Unread(format!(
                        "the stop of its messages was not read: {why}"
                    ))
                }
            }
            match FixOwner::of(ctx.conn, Settings::of(state_dir).auto_fix()).on(key) {
                Ok(true) => TellCheck::Send(Box::new(session)),
                Ok(false) => TellCheck::Clear,
                Err(why) => TellCheck::Unread(format!("its Auto-fix switch was not read: {why}")),
            }
        }) else {
            return;
        };
        let key_s = key.to_string();
        let session = match check {
            TellCheck::Clear => {
                Self::drop_held_in(lane, key_s);
                return;
            }
            TellCheck::Unread(why) => {
                log::action(&format!(
                    "{key}: its rebase line stays for the next check because {why}"
                ));
                Self::hold_in(lane, key_s, line);
                return;
            }
            TellCheck::Send(session) => session,
        };
        match Sender::new(state_dir, sessions).send(&session, line) {
            Ok(Sent::Typed) => Self::drop_held_in(lane, key_s),
            Ok(Sent::NotNow(_)) => Self::hold_in(lane, key_s, line),
            Err(why) => log::action(&format!(
                "{key}: the session {} was not told of the rebase: {why}",
                session.id
            )),
        }
    }

    fn drop_held_in(lane: &impl CtxLane, key: String) {
        lane.write(move |ctx| {
            keep::Keep::on(ctx.conn)
                .note_del(HELD, &key)
                .or_log("held rebase note");
        })
        .or_log("held rebase note");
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
        let mut last = lane.read(|ctx| Last::started(ctx, head, self.onto))?;
        last.state = "rebased".into();
        last.text = self.text;
        last.new_head = self.new_head.into();
        last.base = self.base.into();
        last.patches = self.patches;
        let key_s = key.to_string();
        lane.write(move |ctx| Last::put(ctx, &key_s, &last))??;
        Last::tell_ticket_in(lane, state_dir, sessions, self.picture, &self.told);
        Ok(())
    }
}
