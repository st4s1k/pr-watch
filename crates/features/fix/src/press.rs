use std::collections::BTreeSet;

use prw_action::action::{Button, FixButton, Tell, Told};
use prw_core::config::Settings;
use prw_core::filelock::FileLock;
use prw_core::sessions::Sessions;
use prw_sessions::sender::{Sender, Sent};
use prw_store::store::Db;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;

use prw_core::githost::{Why, Wrote};
use prw_core::log::{self, OrLog};
use prw_pr::engine::Ctx;
use prw_pr::lane::CtxLane;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_push::checkout;
use prw_sessions::owner::Owner;
use prw_sessions::record::Record;
use prw_store::check::LOOKS_AGAIN;
use prw_store::keep;

use crate::act::Act;
use crate::autofix::Wait;
use crate::comments::{Comments, Posting};
use crate::fixes::Fixes;
use crate::message::Open;
use crate::rules::press::{
    CardSwitchSnap, PressRule, PushSwitchSnap, Refused, SendOpenSnap, SendPlanSnap, SendRefusal,
    SentOnSnap, SwitchKind, UnsavedPressAction,
};
use crate::{tell, Error};
use prw_push::post::Delivery;
use prw_store::shell::{Shell, ShellError};

pub type Said = (bool, String);

pub(crate) const PUSH_SWITCH: &str = "auto_push";
const HELD: &str = "send-held";
const SENDING: &str = "send-held-sending";
const SENDING_LASTS: i64 = 300;

pub struct Sending {
    key: String,
    toast: String,
    session: Record,
    text: String,
    ids: String,
    heard: String,
}

pub enum Dispatched {
    Held(String),
    Typed,
    Failed(String),
}

struct Telling {
    session: String,
    name: String,
    key: String,
    toast: String,
    stop: bool,
}

pub struct Readying {
    repo: Repo,
    pr: PrKey,
    toast: String,
}

pub struct Press;

impl Press {
    fn pr_of(ctx: &Ctx, state_dir: &StateDir, pr: &PrKey) -> Result<(String, String), Error> {
        let has_repo = pr
            .repo_name()
            .and_then(|name| Settings::of(state_dir).repo(&name))
            .is_some();
        let (key, toast) = (pr.to_string(), pr.shown());
        let is_open = PullRequest::is_open_at(ctx, &key);
        let mine = is_open && ctx.picture(&key).is_ok_and(|picture| picture.mine);
        let checked = PressRule::check_pr(has_repo, pr.number().get(), key, toast, is_open, mine)?;
        Ok((checked.key, checked.toast))
    }

    pub fn send(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        sessions: &dyn Sessions,
        pr: &PrKey,
        ids: &[&str],
    ) -> Said {
        let plan = match Self::send_plan(ctx, state_dir, pr, ids) {
            Ok(plan) => plan,
            Err(said) => return said,
        };
        let dispatched = Self::send_call(state_dir, sessions, &plan);
        Self::send_keep(ctx, &plan, dispatched)
    }

    pub fn send_plan(
        ctx: &Ctx,
        state_dir: &StateDir,
        pr: &PrKey,
        ids: &[&str],
    ) -> Result<Sending, Said> {
        Self::plan(ctx, state_dir, pr, ids).map_err(|refused| refused.said)
    }

    fn plan(ctx: &Ctx, state_dir: &StateDir, pr: &PrKey, ids: &[&str]) -> Result<Sending, Refused> {
        let (key, toast) = Self::pr_of(ctx, state_dir, pr)
            .map_err(|why| Refused::of(Self::pr_refusal(ctx, pr), why.to_string()))?;
        let picture = ctx.picture(&key).ok();
        let open = picture.as_ref().and_then(|pic| {
            Open::read(ctx, &key, pic).ok().map(|open| {
                if ids.is_empty() {
                    open
                } else {
                    open.only(ids, pic)
                }
            })
        });
        let holder = tell::Tell::holder(ctx.conn, &key);
        let waiting_on = picture
            .as_ref()
            .map(|p| {
                p.ticket
                    .as_ref()
                    .map_or(p.branch.as_str(), prw_types::TicketKey::as_str)
                    .to_string()
            })
            .unwrap_or_default();
        let telling_stopped = holder
            .as_ref()
            .is_some_and(|session| tell::Tell::of(session.id.as_str(), &key).stopped(ctx.conn));
        PressRule::decide_send_gate(&SendPlanSnap {
            toast: toast.clone(),
            open: SendOpenSnap {
                picture_readable: picture.is_some(),
                items_readable: open.is_some(),
                empty: open.as_ref().is_none_or(Open::is_empty),
            },
            holder_id: holder.as_ref().map(|session| session.id.to_string()),
            waiting_on,
            telling_stopped,
        })?;
        let (Some(picture), Some(open), Some(session)) = (picture, open, holder) else {
            return Err(Refused::of(
                SendRefusal::Unreadable,
                format!("{toast}: cannot send right now"),
            ));
        };
        let folder = Some(&session.folder).filter(|f| !f.is_empty());
        let text = open.work(ctx, &key, &picture, folder.map(String::as_str));
        Ok(Sending {
            key,
            toast,
            session,
            text,
            ids: open.ids(),
            heard: open.heard(),
        })
    }

    fn pr_refusal(ctx: &Ctx, pr: &PrKey) -> SendRefusal {
        let key = pr.to_string();
        match PullRequest::read(ctx, &key) {
            Ok(Some(pulled)) if pulled.is_open() && ctx.picture(&key).is_err() => {
                SendRefusal::Unreadable
            }
            Ok(_) => SendRefusal::PrGone,
            Err(_) => SendRefusal::Unreadable,
        }
    }

    pub fn send_call(state_dir: &StateDir, sessions: &dyn Sessions, plan: &Sending) -> Dispatched {
        let (toast, session) = (&plan.toast, &plan.session);
        match Sender::new(state_dir, sessions).send(session, &plan.text) {
            Ok(Sent::NotNow(wait)) => Dispatched::Held(format!(
                "{toast}: {} {wait}; it is sent {}",
                session.id,
                wait.until()
            )),
            Ok(Sent::Typed) => Dispatched::Typed,
            Err(why) => {
                Dispatched::Failed(format!("{toast}: {} did not take it: {why}", session.id))
            }
        }
    }

    pub fn send_keep(ctx: &mut Ctx, plan: &Sending, dispatched: Dispatched) -> Said {
        let Sending {
            key,
            toast,
            session,
            ids,
            heard,
            ..
        } = plan;
        match dispatched {
            Dispatched::Held(line) => {
                Self::hold(ctx.conn, key, ids).or_log("held comment note");
                (false, line)
            }
            Dispatched::Typed => {
                Self::unhold(ctx.conn, key, ids).or_log("held comment note");
                tell::Tell::of(session.id.as_str(), key)
                    .heard(ctx.conn, heard, ctx.now)
                    .or_log("heard comment");
                (
                    true,
                    format!(
                        "{toast}: {} to your session {}",
                        ids.replace(',', ", "),
                        session.id
                    ),
                )
            }
            Dispatched::Failed(line) => (false, line),
        }
    }

    pub(crate) fn hold(conn: &Db, key: &str, ids: &str) -> Result<(), Failure> {
        let notes = keep::Keep::on(conn);
        let kept = notes.note_get(HELD, key)?.unwrap_or_default();
        let all: BTreeSet<&str> = Self::ids_in(&kept).chain(Self::ids_in(ids)).collect();
        notes.note_put(HELD, key, &all.into_iter().collect::<Vec<_>>().join(","))
    }

    pub(crate) fn unhold(conn: &Db, key: &str, ids: &str) -> Result<(), Failure> {
        let notes = keep::Keep::on(conn);
        let Some(kept) = notes.note_get(HELD, key)? else {
            return Ok(());
        };
        let left: Vec<&str> = Self::ids_in(&kept)
            .filter(|id| !Self::ids_in(ids).any(|told| told == *id))
            .collect();
        if left.is_empty() {
            notes.note_del(HELD, key)
        } else {
            notes.note_put(HELD, key, &left.join(","))
        }
    }

    fn ids_in(ids: &str) -> impl Iterator<Item = &str> {
        ids.split(',').filter(|id| !id.is_empty())
    }

    pub fn resend(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        sessions: &dyn Sessions,
    ) -> Result<(), prw_types::failure::Failure> {
        for (key, _) in keep::Keep::on(ctx.conn).notes(HELD)? {
            if ctx.reg.is_running(&key)
                || !keep::Keep::on(ctx.conn).note_lease(SENDING, &key, ctx.now, SENDING_LASTS)?
            {
                continue;
            }
            let tried = Self::resend_one(ctx, state_dir, sessions, &key);
            keep::Keep::on(ctx.conn).note_del(SENDING, &key)?;
            tried?;
        }
        Ok(())
    }

    fn resend_one(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        sessions: &dyn Sessions,
        key: &str,
    ) -> Result<(), Failure> {
        let Some(held) = keep::Keep::on(ctx.conn).note_get(HELD, key)? else {
            return Ok(());
        };
        let Ok(pr) = key.parse::<PrKey>() else {
            return keep::Keep::on(ctx.conn).note_del(HELD, key);
        };
        let ids: Vec<&str> = Self::ids_in(&held).collect();
        let plan = match Self::plan(ctx, state_dir, &pr, &ids) {
            Ok(plan) => plan,
            Err(refused) => return Self::held_refused(ctx, key, refused),
        };
        let dispatched = Self::send_call(state_dir, sessions, &plan);
        if let Dispatched::Failed(line) = &dispatched {
            log::action(&format!(
                "send to my session: kept for the next check: {line}"
            ));
        }
        if Self::send_keep(ctx, &plan, dispatched).0 {
            Self::unhold(ctx.conn, key, &held)?;
        }
        Ok(())
    }

    fn held_refused(ctx: &Ctx, key: &str, refused: Refused) -> Result<(), Failure> {
        let (_, line) = refused.said;
        if refused.kind.passes() {
            log::action(&format!(
                "send to my session: kept for the next check: {line}"
            ));
            return Ok(());
        }
        keep::Keep::on(ctx.conn).note_del(HELD, key)?;
        log::action(&format!(
            "send to my session: dropped, nothing left to send: {line}"
        ));
        Ok(())
    }

    pub fn card_switch(
        ctx: &Ctx,
        pr: &PrKey,
        name: &str,
        on: bool,
    ) -> Result<Option<FixButton<'static>>, prw_types::failure::Failure> {
        let key = pr.to_string();
        let exists_and_mine = PullRequest::read(ctx, &key)?.is_some() && ctx.picture(&key)?.mine;
        Ok(PressRule::decide_card_switch(CardSwitchSnap {
            exists_and_mine,
            pr: pr.clone(),
            switch: SwitchKind::parse(name),
            on,
        }))
    }

    pub fn flips(conn: &Db, button: &Button) -> bool {
        let Button::Fix(button) = button else {
            return false;
        };
        let (pr, on, name) = match button {
            FixButton::AutoFix { pr, on } => (pr, *on, prw_pr::autofix::SWITCH),
            FixButton::AutoPush { pr, on } => (pr, *on, PUSH_SWITCH),
            FixButton::Send { .. }
            | FixButton::Tell { .. }
            | FixButton::Push(_)
            | FixButton::MarkReady(_) => return false,
        };
        let kept = keep::Keep::on(conn).switch(&pr.to_string(), name);
        kept.ok().flatten().unwrap_or(false) != on
    }

    fn keep_switch(
        ctx: &mut Ctx,
        key: &str,
        name: &'static str,
        on: bool,
        toast: &str,
        decided: Result<String, Said>,
    ) -> Said {
        let line = match decided {
            Ok(line) => line,
            Err(said) => return said,
        };
        if let Err(why) = keep::Keep::on(ctx.conn).put_switch(key, name, on) {
            return (false, format!("{toast}: not kept: {}", why.line));
        }
        (true, line)
    }

    pub fn switch(ctx: &mut Ctx, state_dir: &StateDir, pr: &PrKey, on: bool) -> Said {
        let (key, toast) = match Self::pr_of(ctx, state_dir, pr) {
            Ok(found) => found,
            Err(why) => return (false, why.to_string()),
        };
        let decided = PressRule::decide_switch(Settings::of(state_dir).auto_fix(), on, &toast);
        Self::keep_switch(ctx, &key, prw_pr::autofix::SWITCH, on, &toast, decided)
    }

    pub fn push_switch(ctx: &mut Ctx, state_dir: &StateDir, pr: &PrKey, on: bool) -> Said {
        let (key, toast) = match Self::pr_of(ctx, state_dir, pr) {
            Ok(found) => found,
            Err(why) => return (false, why.to_string()),
        };
        let auto_fix_on = match Wait::on(ctx.conn, state_dir, &key) {
            Ok(on) => on,
            Err(why) => {
                let line = format!("{toast}: its Auto-fix could not be read: {}", why.line);
                return (false, line);
            }
        };
        let snap = PushSwitchSnap {
            auto_push_enabled: Settings::of(state_dir).auto_push(),
            auto_fix_on,
            on,
            toast: toast.clone(),
        };
        let decided = PressRule::decide_push_switch(&snap);
        Self::keep_switch(ctx, &key, PUSH_SWITCH, on, &toast, decided)
    }

    fn unsaved_press_in(
        lane: &impl CtxLane,
        fixes: Fixes,
        key: &str,
        toast: &str,
        picture: &Picture,
        how: checkout::Press,
    ) -> Said {
        let Ok(pr_key) = key.parse::<PrKey>() else {
            return (false, format!("{toast}: which PR?"));
        };
        let state_dir = fixes.state_dir;
        let held = lane.read(|ctx| {
            fixes.checkout().press(ctx, &pr_key, how)?;
            Owner::of(
                key,
                picture.ticket.as_ref(),
                &picture.branch,
                Some(fixes.git),
            )
            .held(ctx.conn, state_dir)
        });
        let held = match held {
            Ok(Ok(held)) => held,
            Ok(Err(why)) | Err(why) => return (false, format!("{toast}: {}", why.line)),
        };
        match PressRule::decide_unsaved_press(how, held.as_deref(), toast) {
            UnsavedPressAction::FinishKeep { done, held }
            | UnsavedPressAction::FinishThrow { done, held } => {
                return Self::moved_on_in(lane, fixes, key, picture, done, held.as_deref());
            }
            UnsavedPressAction::StartSession => {}
        }
        let Ok(Ok(open)) = lane.read(|ctx| Open::read(ctx, key, picture)) else {
            return (false, format!("{toast}: its items are not readable"));
        };
        match Act::start_in(lane, fixes, key, picture, &open) {
            Ok(said) => (true, format!("{toast}: changes kept, {said}")),
            Err(why) => (false, format!("{toast}: changes kept, {why}")),
        }
    }

    fn sent_on(ctx: &mut Ctx, key: &str) -> Option<Result<bool, Failure>> {
        let pr = PullRequest::load(ctx, key)
            .ok()
            .filter(PullRequest::is_your_call)?;
        let snap = SentOnSnap {
            key: key.to_string(),
            pr_state: pr.state(),
            pr_version: pr.version(),
            pr_why: pr.into_kept().why,
        };
        let table = match ctx.table() {
            Ok(table) => table,
            Err(why) => return Some(Err(why)),
        };
        let (decision, rebase) = PressRule::decide_sent_on(&snap, table)?;
        let res = Shell {
            reg: ctx.reg,
            now: ctx.now,
        }
        .apply_changes(ctx.conn, &decision.changes)
        .map_err(ShellError::into_failure);
        Some(res.map(|_| rebase))
    }

    fn moved_on_in(
        lane: &impl CtxLane,
        fixes: Fixes,
        key: &str,
        picture: &Picture,
        done: String,
        held: Option<&str>,
    ) -> Said {
        let clean = match held {
            Some(line) => format!("{done}; {line}"),
            None => done,
        };
        let own = key.to_string();
        let rebase = match lane.write(move |ctx| Self::sent_on(ctx, &own)) {
            Ok(None) => return (true, clean),
            Ok(Some(Ok(rebase))) => rebase,
            Ok(Some(Err(why))) | Err(why) => {
                return (false, format!("{clean}, but not sent on: {}", why.line))
            }
        };
        if rebase {
            return (true, format!("{clean}; back in Behind main: {LOOKS_AGAIN}"));
        }
        if held.is_some() {
            return (
                true,
                format!(
                    "{clean}; back in Fixing: its fix session starts once your session is gone"
                ),
            );
        }
        let Ok(Ok(open)) = lane.read(|ctx| Open::read(ctx, key, picture)) else {
            return (false, format!("{clean}; its items are not readable"));
        };
        match Act::start_in(lane, fixes, key, picture, &open) {
            Ok(said) => (true, format!("{clean}; {said}")),
            Err(why) => (false, format!("{clean}; {why}")),
        }
    }

    fn pr_in(
        lane: &impl CtxLane,
        state_dir: &StateDir,
        pr: &PrKey,
    ) -> Result<(String, String), Said> {
        match lane.read(|ctx| Self::pr_of(ctx, state_dir, pr)) {
            Ok(Ok(found)) => Ok(found),
            Ok(Err(why)) => Err((false, why.to_string())),
            Err(why) => Err((false, why.line)),
        }
    }

    pub fn tell_row_in(
        lane: &impl CtxLane,
        state_dir: &StateDir,
        fixes: Result<Fixes<'_>, &str>,
        pr: &PrKey,
        how: Tell,
    ) -> Said {
        let (key, toast) = match Self::pr_in(lane, state_dir, pr) {
            Ok(found) => found,
            Err(said) => return said,
        };
        match fixes {
            Ok(fixes) => Self::told_row_in(lane, fixes, &key, &toast, how),
            Err(why) => (false, format!("{toast}: {why}")),
        }
    }

    fn told_row_in(lane: &impl CtxLane, fixes: Fixes, key: &str, toast: &str, how: Tell) -> Said {
        let Ok(Ok(picture)) = lane.read(|ctx| ctx.picture(key)) else {
            return (false, format!("{toast}: its picture is not readable"));
        };
        let told = match how {
            Tell::Keep => {
                return Self::unsaved_press_in(
                    lane,
                    fixes,
                    key,
                    toast,
                    &picture,
                    checkout::Press::Keep,
                )
            }
            Tell::Throw => {
                return Self::unsaved_press_in(
                    lane,
                    fixes,
                    key,
                    toast,
                    &picture,
                    checkout::Press::Throw,
                )
            }
            Tell::Session(told) => told,
        };
        let Ok(Ok(open)) = lane.read(|ctx| Open::read(ctx, key, &picture)) else {
            return (false, format!("{toast}: its items are not readable"));
        };
        let (session, name, stop) = match told {
            Err(why) => return (false, why.line),
            Ok(Told::Start) if open.is_empty() => {
                return (false, format!("{toast}: nothing open for a fix session"))
            }
            Ok(Told::Start) => {
                return match Act::start_in(lane, fixes, key, &picture, &open) {
                    Ok(said) => (true, format!("{toast}: {said}")),
                    Err(why) => (false, format!("{toast}: {why}")),
                }
            }
            Ok(Told::Stop { session, name }) => (session, name, true),
            Ok(Told::Again { session, name }) => (session, name, false),
        };
        if session.is_empty() {
            return (false, format!("{toast}: which session?"));
        }
        let name = if name.is_empty() { session } else { name };
        let telling = Telling {
            session: session.to_string(),
            name: name.to_string(),
            key: key.to_string(),
            toast: toast.to_string(),
            stop,
        };
        lane.write(move |ctx| Self::tell_kept(telling, ctx.conn))
            .unwrap_or_else(|why| (false, format!("{toast}: not kept: {}", why.line)))
    }

    fn tell_kept(telling: Telling, conn: &mut Db) -> Said {
        let Telling {
            session,
            name,
            key,
            toast,
            stop,
        } = telling;
        let telling = tell::Tell::of(&session, &key);
        if !telling.is_yours_to_change(conn) {
            return (false, format!("{toast}: {session} does not hold this PR"));
        }
        let done = if stop {
            telling.stop(conn)
        } else {
            telling.again(conn)
        };
        match done {
            Ok(()) if stop => (
                true,
                format!("{toast}: stopped telling {name}: nothing more about this PR goes to it"),
            ),
            Ok(()) => (
                true,
                format!("{toast}: telling {name} again: the open findings go first"),
            ),
            Err(why) => (false, format!("{toast}: not kept: {}", why.line)),
        }
    }

    fn said(result: Result<String, prw_types::failure::Failure>) -> Said {
        match result {
            Ok(line) => (true, line.trim().to_string()),
            Err(why) => (false, why.line),
        }
    }

    pub fn mark(ctx: &mut Ctx, state_dir: &StateDir, pr: &PrKey, id: &str, mark: &str) -> Said {
        if let Err(why) = Self::pr_of(ctx, state_dir, pr) {
            return (false, why.to_string());
        }
        Self::said(Comments::mark(ctx, pr, id, mark))
    }

    pub fn post_open(ctx: &Ctx, state_dir: &StateDir, pr: &PrKey) -> Result<Repo, Said> {
        Self::pr_of(ctx, state_dir, pr).map_err(|why| (false, why.to_string()))?;
        Comments::watched(state_dir, pr).map_err(|why| (false, why.line))
    }

    pub fn post_claim(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        watched: Repo,
        pr: &PrKey,
        id: &str,
    ) -> Result<Posting, Said> {
        Self::pr_of(ctx, state_dir, pr).map_err(|why| (false, why.to_string()))?;
        match Comments::post_claim(ctx, watched, pr, id) {
            Ok(Ok(posting)) => Ok(posting),
            Ok(Err(sent)) => Err(Self::said(Comments::post_said(&pr.to_string(), id, sent))),
            Err(why) => Err((false, why.line)),
        }
    }

    pub fn post_settle(
        ctx: &mut Ctx,
        pr: &PrKey,
        id: &str,
        posting: &Posting,
        delivered: Result<Delivery, prw_push::Error>,
    ) -> Said {
        Self::said(Comments::post_settle(ctx, pr, id, posting, delivered))
    }

    pub fn push_in(
        lane: &impl CtxLane,
        state_dir: &StateDir,
        fixes: Result<Fixes<'_>, &str>,
        pr: &PrKey,
    ) -> Said {
        let (key, toast) = match Self::pr_in(lane, state_dir, pr) {
            Ok(found) => found,
            Err(said) => return said,
        };
        let _turn = match FileLock::wait(&state_dir.push_lock()) {
            Ok(turn) => turn,
            Err(why) => return (false, format!("{toast}: {why}")),
        };
        let pulled = lane.read(|ctx| {
            let staged = keep::Keep::on(ctx.conn).staged(&key).ok().flatten();
            staged.map(|_| PullRequest::load(ctx, &key))
        });
        let pulled = match pulled {
            Ok(None) => return (false, format!("{toast}: nothing staged to push")),
            Ok(Some(Ok(pulled))) => pulled,
            Ok(Some(Err(why))) | Err(why) => return (false, format!("{toast}: {}", why.line)),
        };
        let fixes = match fixes {
            Ok(fixes) => fixes,
            Err(why) => return (false, format!("{toast}: {why}")),
        };
        let push = fixes.push();
        if pulled.state() == Pr::Staged || pulled.is_pushing() {
            match push.held_in(lane, state_dir, &key) {
                Ok(Some(why)) => return (false, format!("{toast}: push held: {why}")),
                Ok(None) => {}
                Err(why) => return (false, format!("{toast}: {}", why.line)),
            }
        }
        let expected = pulled.version();
        let key_s = key.clone();
        let prepared = lane.write(move |ctx| {
            PullRequest::assert_version(ctx, &key_s, expected)?;
            let pr = PullRequest::load(ctx, &key_s)?;
            let answer = pr.push_now(ctx, "pushed from the card")?;
            let version = PullRequest::load(ctx, &key_s)?.version();
            Ok::<_, Failure>((answer, version))
        });
        let (answer, new_version) = match prepared {
            Ok(Ok(found)) => found,
            Ok(Err(why)) | Err(why) => return (false, format!("{toast}: {}", why.line)),
        };
        let Some(start) = answer.start else {
            return (false, format!("{toast}: no push job to run"));
        };
        let result = push
            .run_in(lane, state_dir, &key, &start.job, Some(new_version))
            .map(|(outcome, _)| outcome);
        PressRule::decide_push_button_outcome(result, &toast)
    }

    pub fn mark_ready(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        fixes: Result<Fixes<'_>, &str>,
        pr: &PrKey,
    ) -> Said {
        let plan = match Self::ready_plan(ctx, state_dir, pr) {
            Ok(plan) => plan,
            Err(said) => return said,
        };
        let fixes = match fixes {
            Ok(fixes) => fixes,
            Err(why) => return (false, format!("{}: {why}", plan.toast)),
        };
        let wrote = Self::ready_call(&fixes, &plan);
        Self::ready_keep(ctx, &plan, wrote)
    }

    pub fn ready_plan(ctx: &Ctx, state_dir: &StateDir, pr: &PrKey) -> Result<Readying, Said> {
        let (_, toast) = Self::pr_of(ctx, state_dir, pr).map_err(|why| (false, why.to_string()))?;
        let Some(repo) = pr
            .repo_name()
            .and_then(|name| Settings::of(state_dir).repo(&name))
        else {
            return Err((false, Error::NoPr.to_string()));
        };
        Ok(Readying {
            repo,
            pr: pr.clone(),
            toast,
        })
    }

    pub fn ready_call(fixes: &Fixes, plan: &Readying) -> Result<(), Why> {
        match fixes.host.ready(&plan.repo, plan.pr.number()) {
            Wrote::Done(_) | Wrote::Already => Ok(()),
            Wrote::Refused(why) | Wrote::Unreached(why) | Wrote::Unsure(why) => Err(why),
        }
    }

    pub fn ready_keep(ctx: &mut Ctx, plan: &Readying, wrote: Result<(), Why>) -> Said {
        let (key, toast) = (plan.pr.to_string(), &plan.toast);
        if let Err(why) = wrote {
            return (false, format!("{toast}: {why}"));
        }
        if let Err(why) = Picture::clear_draft(ctx, &key) {
            return (false, format!("{toast}: {}", why.line));
        }
        if let Ok(pulled) = PullRequest::load(ctx, &key) {
            if let Err(why) = pulled.mark_ready(ctx, "marked ready on GitHub") {
                return (false, format!("{toast}: {}", why.line));
            }
        }
        (true, format!("{toast}: marked ready on GitHub"))
    }

    pub(crate) fn ready(ctx: &mut Ctx, fixes: Fixes, repo: &Repo, pr: &PrKey, toast: &str) -> Said {
        let plan = Readying {
            repo: repo.clone(),
            pr: pr.clone(),
            toast: toast.to_string(),
        };
        let wrote = Self::ready_call(&fixes, &plan);
        Self::ready_keep(ctx, &plan, wrote)
    }
}

#[cfg(test)]
#[path = "tests/press.rs"]
mod tests;
