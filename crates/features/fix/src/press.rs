use prw_action::action::{Button, FixButton, Tell, Told};
use prw_core::config::Settings;
use prw_core::filelock::FileLock;
use prw_core::sessions::Sessions;
use prw_sessions::sender::{Sender, Sent};
use prw_store::store::Db;
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;

use prw_core::githost::{Why, Wrote};
use prw_core::log::OrLog;
use prw_core::table::Who;
use prw_pr::engine::Ctx;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_push::checkout;
use prw_push::push::Outcome as PushOutcome;
use prw_sessions::owner::Owner;
use prw_sessions::record::Record;
use prw_store::checkouts::{FIX_STOPPED, REBASE_STOPPED, UNSAVED};
use prw_store::keep;

use crate::act::Act;
use crate::autofix::Wait;
use crate::comments::{Comments, Posting};
use crate::fixes::Fixes;
use crate::message::Open;
use crate::{tell, Error};
use prw_push::post::Delivery;

pub type Said = (bool, String);

const PUSH_SWITCH: &str = "auto_push";
const HELD: &str = "send-held";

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

pub struct Readying {
    repo: Repo,
    pr: PrKey,
    toast: String,
}

pub struct Press;

impl Press {
    fn pr_of(ctx: &Ctx, state_dir: &StateDir, pr: &PrKey) -> Result<(String, String), Error> {
        if pr
            .repo_name()
            .and_then(|name| Settings::of(state_dir).repo(&name))
            .is_none()
            || pr.number().get() == 0
        {
            return Err(Error::NoPr);
        }
        let (key, toast) = (pr.to_string(), pr.shown());
        let open = PullRequest::is_open_at(ctx, &key)
            && ctx.picture(&key).is_ok_and(|picture| picture.mine);
        if open {
            Ok((key, toast))
        } else {
            Err(Error::NotYours(toast))
        }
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
        let (key, toast) =
            Self::pr_of(ctx, state_dir, pr).map_err(|why| (false, why.to_string()))?;
        let Ok(picture) = ctx.picture(&key) else {
            return Err((false, format!("{toast}: its picture is not readable")));
        };
        let Ok(open) = Open::read(ctx, &key, &picture) else {
            return Err((false, format!("{toast}: its items are not readable")));
        };
        let open = if ids.is_empty() {
            open
        } else {
            open.only(ids, &picture)
        };
        if open.is_empty() {
            return Err((false, format!("{toast}: no open findings to send")));
        }
        let Some(session) = tell::Tell::holder(ctx.conn, &key) else {
            let on = picture
                .ticket
                .as_ref()
                .map_or(picture.branch.as_str(), prw_types::TicketKey::as_str);
            return Err((false, format!("{toast}: no session on {on} to tell")));
        };
        if tell::Tell::of(session.id.as_str(), &key).stopped(ctx.conn) {
            return Err((
                false,
                format!(
                    "{toast}: you stopped telling {}: Tell again first",
                    session.id
                ),
            ));
        }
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
                keep::Keep::on(ctx.conn)
                    .note_put(HELD, key, ids)
                    .or_log("held comment note");
                (false, line)
            }
            Dispatched::Typed => {
                keep::Keep::on(ctx.conn)
                    .note_del(HELD, key)
                    .or_log("held comment note");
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

    pub fn resend(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        sessions: &dyn Sessions,
    ) -> Result<(), prw_types::failure::Failure> {
        for (key, ids) in keep::Keep::on(ctx.conn).notes(HELD)? {
            if ctx.reg.is_running(&key) {
                continue;
            }
            keep::Keep::on(ctx.conn).note_del(HELD, &key)?;
            let Ok(pr) = key.parse::<PrKey>() else {
                continue;
            };
            let ids: Vec<&str> = ids.split(',').filter(|id| !id.is_empty()).collect();
            Self::send(ctx, state_dir, sessions, &pr, &ids);
        }
        Ok(())
    }

    pub fn card_switch(
        ctx: &Ctx,
        pr: &PrKey,
        name: &str,
        on: bool,
    ) -> Result<Option<FixButton<'static>>, prw_types::failure::Failure> {
        let key = pr.to_string();
        let card = PullRequest::read(ctx, &key)?.is_some() && ctx.picture(&key)?.mine;
        let pr = pr.clone();
        Ok(match name {
            prw_pr::autofix::SWITCH if card => Some(FixButton::AutoFix { pr, on }),
            PUSH_SWITCH if card => Some(FixButton::AutoPush { pr, on }),
            _ => None,
        })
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

    pub fn switch(ctx: &mut Ctx, state_dir: &StateDir, pr: &PrKey, on: bool) -> Said {
        let (key, toast) = match Self::pr_of(ctx, state_dir, pr) {
            Ok(found) => found,
            Err(why) => return (false, why.to_string()),
        };
        if !Settings::of(state_dir).auto_fix() {
            return (false, format!("{toast}: Auto-fix is off in Settings"));
        }
        if let Err(why) = keep::Keep::on(ctx.conn).put_switch(&key, prw_pr::autofix::SWITCH, on) {
            return (false, format!("{toast}: not kept: {}", why.line));
        }
        if on {
            (
                true,
                format!("{toast}: Auto-fix on: its open work goes to a session by itself"),
            )
        } else {
            (
                true,
                format!("{toast}: Auto-fix off: nothing goes to a session by itself"),
            )
        }
    }

    pub fn push_switch(ctx: &mut Ctx, state_dir: &StateDir, pr: &PrKey, on: bool) -> Said {
        let (key, toast) = match Self::pr_of(ctx, state_dir, pr) {
            Ok(found) => found,
            Err(why) => return (false, why.to_string()),
        };
        if !Settings::of(state_dir).auto_push() {
            return (false, format!("{toast}: Auto-push is off in Settings"));
        }
        if !Wait::on(ctx.conn, state_dir, &key).unwrap_or(false) {
            return (
                false,
                format!("{toast}: its Auto-fix is off: nothing is pushed by itself"),
            );
        }
        if let Err(why) = keep::Keep::on(ctx.conn).put_switch(&key, PUSH_SWITCH, on) {
            return (false, format!("{toast}: not kept: {}", why.line));
        }
        if on {
            (true, format!("{toast}: Auto-push on: PR Watch pushes at its next turn once every finding is settled and your session said its fixes are staged"))
        } else {
            (
                true,
                format!("{toast}: Auto-push off: the settled fixes stay staged for your push"),
            )
        }
    }

    fn unsaved_press(
        ctx: &mut Ctx,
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
        if let Err(why) = fixes.checkout().press(ctx, &pr_key, how) {
            return (false, format!("{toast}: {}", why.line));
        }
        let held = Owner::of(
            key,
            picture.ticket.as_ref(),
            &picture.branch,
            Some(fixes.git),
        )
        .held(ctx.conn, state_dir);
        let (checkout::Press::Keep, None) = (how, &held) else {
            let done = match how {
                checkout::Press::Keep => format!("{toast}: changes kept"),
                checkout::Press::Throw => {
                    format!(
                        "{toast}: unsaved changes thrown away, the checkout is at the PR's head"
                    )
                }
            };
            return Self::moved_on(ctx, fixes, key, picture, done, held.as_deref());
        };
        let Ok(open) = Open::read(ctx, key, picture) else {
            return (false, format!("{toast}: its items are not readable"));
        };
        match Act::start(ctx, fixes, key, picture, &open) {
            Ok(said) => (true, format!("{toast}: changes kept, {said}")),
            Err(why) => (false, format!("{toast}: changes kept, {why}")),
        }
    }

    fn moved_on(
        ctx: &mut Ctx,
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
        let Some(pr) = PullRequest::load(ctx, key)
            .ok()
            .filter(PullRequest::is_your_call)
        else {
            return (true, clean);
        };
        let rebase = match pr.kept().why.as_str() {
            why if !why.contains(UNSAVED) => return (true, clean),
            why if why.starts_with(FIX_STOPPED) => false,
            why if why.starts_with(REBASE_STOPPED) => true,
            _ => return (true, clean),
        };
        let why = "Unsaved changes thrown away";
        let sent = if rebase {
            pr.fall_behind(ctx, Who::You, why)
        } else {
            pr.fix_again(ctx, Who::You, why)
        };
        if let Err(why) = sent {
            return (false, format!("{clean}, but not sent on: {}", why.line));
        }
        if rebase {
            return (
                true,
                format!("{clean}; back in Behind main: the next check rebases it"),
            );
        }
        if held.is_some() {
            return (
                true,
                format!(
                    "{clean}; back in Fixing: its fix session starts once your session is gone"
                ),
            );
        }
        let Ok(open) = Open::read(ctx, key, picture) else {
            return (false, format!("{clean}; its items are not readable"));
        };
        match Act::start(ctx, fixes, key, picture, &open) {
            Ok(said) => (true, format!("{clean}; {said}")),
            Err(why) => (false, format!("{clean}; {why}")),
        }
    }

    pub fn tell_row(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        fixes: Result<Fixes<'_>, &str>,
        pr: &PrKey,
        how: Tell,
    ) -> Said {
        let (key, toast) = match Self::pr_of(ctx, state_dir, pr) {
            Ok(found) => found,
            Err(why) => return (false, why.to_string()),
        };
        let fixes = match fixes {
            Ok(fixes) => fixes,
            Err(why) => return (false, format!("{toast}: {why}")),
        };
        Self::told_row(ctx, fixes, &key, &toast, how)
    }

    fn told_row(ctx: &mut Ctx, fixes: Fixes, key: &str, toast: &str, how: Tell) -> Said {
        let Ok(picture) = ctx.picture(key) else {
            return (false, format!("{toast}: its picture is not readable"));
        };
        let told = match how {
            Tell::Keep => {
                return Self::unsaved_press(ctx, fixes, key, toast, &picture, checkout::Press::Keep)
            }
            Tell::Throw => {
                return Self::unsaved_press(
                    ctx,
                    fixes,
                    key,
                    toast,
                    &picture,
                    checkout::Press::Throw,
                )
            }
            Tell::Session(told) => told,
        };
        let Ok(open) = Open::read(ctx, key, &picture) else {
            return (false, format!("{toast}: its items are not readable"));
        };
        let (session, name, stop) = match told {
            Err(why) => return (false, why.line),
            Ok(Told::Start) if open.is_empty() => {
                return (false, format!("{toast}: nothing open for a fix session"))
            }
            Ok(Told::Start) => {
                return match Act::start(ctx, fixes, key, &picture, &open) {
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
        let telling = tell::Tell::of(session, key);
        if !telling.is_yours_to_change(ctx.conn) {
            return (false, format!("{toast}: {session} does not hold this PR"));
        }
        let name = if name.is_empty() { session } else { name };
        let done = if stop {
            telling.stop(ctx.conn)
        } else {
            telling.again(ctx.conn)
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

    pub fn push(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        fixes: Result<Fixes<'_>, &str>,
        pr: &PrKey,
    ) -> Said {
        let (key, toast) = match Self::pr_of(ctx, state_dir, pr) {
            Ok(found) => found,
            Err(why) => return (false, why.to_string()),
        };
        let _turn = match FileLock::wait(&state_dir.push_lock()) {
            Ok(turn) => turn,
            Err(why) => return (false, format!("{toast}: {why}")),
        };
        if keep::Keep::on(ctx.conn)
            .staged(&key)
            .ok()
            .flatten()
            .is_none()
        {
            return (false, format!("{toast}: nothing staged to push"));
        }
        let pulled = match PullRequest::load(ctx, &key) {
            Ok(pulled) => pulled,
            Err(why) => return (false, format!("{toast}: {}", why.line)),
        };
        let fixes = match fixes {
            Ok(fixes) => fixes,
            Err(why) => return (false, format!("{toast}: {why}")),
        };
        Self::pushed(ctx, fixes, &key, &toast, &pulled)
    }

    fn pushed(ctx: &mut Ctx, fixes: Fixes, key: &str, toast: &str, pulled: &PullRequest) -> Said {
        let state_dir = fixes.state_dir;
        let push = fixes.push();
        if pulled.state() == Pr::Staged || pulled.is_pushing() {
            match push.held(ctx, state_dir, key) {
                Ok(Some(why)) => return (false, format!("{toast}: push held: {why}")),
                Ok(None) => {}
                Err(why) => return (false, format!("{toast}: {}", why.line)),
            }
        }
        let answer = match pulled.push_now(ctx, "pushed from the card") {
            Ok(answer) => answer,
            Err(why) => return (false, format!("{toast}: {}", why.line)),
        };
        let Some(start) = answer.start else {
            return (false, format!("{toast}: no push job to run"));
        };
        match push.run(ctx, state_dir, key, &start.job) {
            Ok((PushOutcome::Pushed, _)) => (true, format!("{toast}: pushed")),
            Ok((PushOutcome::LeaseLost, _)) => (
                false,
                format!("{toast}: not pushed, the branch moved meanwhile"),
            ),
            Ok((PushOutcome::Refused(why), _)) => (false, format!("{toast}: push refused: {why}")),
            Err(why) => (false, format!("{toast}: {}", why.line)),
        }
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
        match fixes.writes.ready(&plan.repo, plan.pr.number()) {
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
