//! The card's presses on a PR of yours, as the page sends them: Send to my session, the Auto-fix and Auto-push switches
//! and Tell. Each takes its PR and its own fields typed (prw-core's `Button`).
//! Each answers `(ok, message)` in the toast's words.
use prw_core::action::{Tell, Told};
use prw_core::config::Settings;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;

use prw_core::checkouts::{FIX_STOPPED, REBASE_STOPPED, UNSAVED};
use prw_core::github::{Github, Wrote};
use prw_core::keep;
use prw_core::table::Who;
use prw_pr::engine::Ctx;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_push::checkout::{self, Checkout};
use prw_push::push::{Outcome as PushOutcome, Push};
use prw_sessions::owner::Owner;

use crate::act::Act;
use crate::autofix::Wait;
use crate::comments::Comments;
use crate::message::Open;
use crate::{tell, Error};

pub type Said = (bool, String);

/// The card's own Auto-push switch (`auto_push`).
const PUSH_SWITCH: &str = "auto_push";

/// The card's presses on a PR of yours.
pub struct Press;

impl Press {
    /// The press's PR: a watched repo's open PR of yours. (key, how the toast names it)
    fn pr_of(ctx: &Ctx, state_dir: &StateDir, pr: &PrKey) -> Result<(String, String), Error> {
        if Settings::of(state_dir).repo(pr.repo()).is_none() || pr.number() == 0 {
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

    /// Send to my session: the open work (or the `ids` named) goes to your session, with Auto-fix on or off.
    pub fn send(ctx: &mut Ctx, state_dir: &StateDir, pr: &PrKey, ids: &[&str]) -> Said {
        let (key, toast) = match Self::pr_of(ctx, state_dir, pr) {
            Ok(found) => found,
            Err(why) => return (false, why.to_string()),
        };
        let Ok(picture) = ctx.picture(&key) else {
            return (false, format!("{toast}: its picture is not readable"));
        };
        let Ok(open) = Open::read(ctx, &key, &picture) else {
            return (false, format!("{toast}: its items are not readable"));
        };
        let open = if ids.is_empty() {
            open
        } else {
            open.only(ids, &picture)
        };
        if open.is_empty() {
            return (false, format!("{toast}: no open findings to send"));
        }
        let Some(session) = tell::Tell::holder(ctx.conn, &key) else {
            let on = if picture.ticket.is_empty() {
                &picture.branch
            } else {
                &picture.ticket
            };
            return (false, format!("{toast}: no Claude session on {on} to tell"));
        };
        if tell::Tell::of(&session.id, &key).stopped(ctx.conn) {
            return (
                false,
                format!(
                    "{toast}: you stopped telling {}: Tell again first",
                    session.id
                ),
            );
        }
        let text = open.work(
            ctx,
            &key,
            &picture,
            Some(&session.folder)
                .filter(|f| !f.is_empty())
                .map(String::as_str),
        );
        let ids = open.ids();
        match tell::Tell::send(state_dir, &session, &text) {
            Ok(()) => {
                let _ = tell::Tell::of(&session.id, &key).heard(ctx.conn, &open.heard(), ctx.now);
                (
                    true,
                    format!(
                        "{toast}: {} to your session {}",
                        ids.replace(',', ", "),
                        session.id
                    ),
                )
            }
            Err(why) => (
                false,
                format!("{toast}: {} did not take it: {why}", session.id),
            ),
        }
    }

    /// The PR's own Auto-fix switch (`on`): off, nothing more goes by itself.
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

    /// The PR's own Auto-push switch (`on`), beside its Auto-fix: it needs both that and the global Auto-push.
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

    /// Keep or Throw away the unsaved changes of the PR's checkout. Keep then starts the fix session in that folder; a
    /// clash starts none. While your session holds the PR's ticket neither starts one: the next check does, once the hold
    /// is gone.
    fn unsaved_press(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        key: &str,
        toast: &str,
        picture: &Picture,
        how: checkout::Press,
    ) -> Said {
        let Ok(pr_key) = key.parse::<PrKey>() else {
            return (false, format!("{toast}: which PR?"));
        };
        if let Err(why) = Checkout::press(ctx, state_dir, &pr_key, how) {
            return (false, format!("{toast}: {}", why.line));
        }
        let held = Owner::of(key, &picture.ticket, &picture.branch).held(ctx.conn, state_dir);
        let (checkout::Press::Keep, None) = (how, &held) else {
            let done = match how {
                checkout::Press::Keep => format!("{toast}: changes kept"),
                checkout::Press::Throw => {
                    format!(
                        "{toast}: unsaved changes thrown away, the checkout is at the PR's head"
                    )
                }
            };
            return Self::moved_on(ctx, state_dir, key, picture, done, held);
        };
        let Ok(open) = Open::read(ctx, key, picture) else {
            return (false, format!("{toast}: its items are not readable"));
        };
        match Act::start(ctx, state_dir, key, picture, &open) {
            Ok(said) => (true, format!("{toast}: changes kept, {said}")),
            Err(why) => (false, format!("{toast}: changes kept, {why}")),
        }
    }

    /// Throw away done (and Keep, under a hold): a PR in Your call because of these unsaved changes goes on as Keep would
    /// send it, on the clean copy: after a failed fix start the fix session starts at the head (not while `held`: the next
    /// check starts it once the hold is gone), after a blocked rebase the PR is Behind main so the next check rebases it. A
    /// PR in any other state or for another reason only has its copy cleaned. `done` says what was done to the copy.
    fn moved_on(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        key: &str,
        picture: &Picture,
        done: String,
        held: Option<String>,
    ) -> Said {
        let clean = match &held {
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
        match Act::start(ctx, state_dir, key, picture, &open) {
            Ok(said) => (true, format!("{clean}; {said}")),
            Err(why) => (false, format!("{clean}; {why}")),
        }
    }

    pub fn tell_row(ctx: &mut Ctx, state_dir: &StateDir, pr: &PrKey, how: Tell) -> Said {
        let (key, toast) = match Self::pr_of(ctx, state_dir, pr) {
            Ok(found) => found,
            Err(why) => return (false, why.to_string()),
        };
        let Ok(picture) = ctx.picture(&key) else {
            return (false, format!("{toast}: its picture is not readable"));
        };
        let told = match how {
            Tell::Keep => {
                return Self::unsaved_press(
                    ctx,
                    state_dir,
                    &key,
                    &toast,
                    &picture,
                    checkout::Press::Keep,
                )
            }
            Tell::Throw => {
                return Self::unsaved_press(
                    ctx,
                    state_dir,
                    &key,
                    &toast,
                    &picture,
                    checkout::Press::Throw,
                )
            }
            Tell::Session(told) => told,
        };
        let Ok(open) = Open::read(ctx, &key, &picture) else {
            return (false, format!("{toast}: its items are not readable"));
        };
        let (session, name, stop) = match told {
            Err(why) => return (false, why.line),
            Ok(Told::Start) if open.is_empty() => {
                return (false, format!("{toast}: nothing open for a fix session"))
            }
            Ok(Told::Start) => {
                return match Act::start(ctx, state_dir, &key, &picture, &open) {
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
        let telling = tell::Tell::of(session, &key);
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

    fn said(result: Result<String, prw_core::wire::Failure>) -> Said {
        match result {
            Ok(line) => (true, line.trim().to_string()),
            Err(why) => (false, why.line),
        }
    }

    /// A teammate's comment Mark: a word of yours on it, here only.
    pub fn mark(ctx: &mut Ctx, state_dir: &StateDir, pr: &PrKey, id: &str, mark: &str) -> Said {
        if let Err(why) = Self::pr_of(ctx, state_dir, pr) {
            return (false, why.to_string());
        }
        Self::said(Comments::mark(ctx, pr, id, mark))
    }

    /// A teammate's comment Post: the draft of its reply goes up now, once.
    pub fn post(ctx: &mut Ctx, state_dir: &StateDir, pr: &PrKey, id: &str) -> Said {
        if let Err(why) = Self::pr_of(ctx, state_dir, pr) {
            return (false, why.to_string());
        }
        Self::said(Comments::post(ctx, state_dir, pr, id))
    }

    /// Push staged fixes on GitHub now: checks `Push::held` before moving the PR to Pushing, then runs `Push::run`.
    pub fn push(ctx: &mut Ctx, state_dir: &StateDir, pr: &PrKey) -> Said {
        let (key, toast) = match Self::pr_of(ctx, state_dir, pr) {
            Ok(found) => found,
            Err(why) => return (false, why.to_string()),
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
        if pulled.state() == Pr::Staged || pulled.is_pushing() {
            match Push::held(ctx, state_dir, &key) {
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
        match Push::run(ctx, state_dir, &key, &start.job) {
            Ok((PushOutcome::Pushed, _)) => (true, format!("{toast}: pushed")),
            Ok((PushOutcome::LeaseLost, _)) => (
                false,
                format!("{toast}: not pushed, the branch moved meanwhile"),
            ),
            Ok((PushOutcome::Refused(why), _)) => (false, format!("{toast}: push refused: {why}")),
            Err(why) => (false, format!("{toast}: {}", why.line)),
        }
    }

    /// Mark a draft PR ready for review on GitHub, clear `draft` in the picture, and move out of Draft.
    pub fn mark_ready(ctx: &mut Ctx, state_dir: &StateDir, pr: &PrKey) -> Said {
        let (key, toast) = match Self::pr_of(ctx, state_dir, pr) {
            Ok(found) => found,
            Err(why) => return (false, why.to_string()),
        };
        let Some(repo) = Settings::of(state_dir).repo(pr.repo()) else {
            return (false, Error::NoPr.to_string());
        };
        let github = match Github::find() {
            Ok(github) => github,
            Err(why) => return (false, format!("{toast}: {why}")),
        };
        match github.pr(&repo, pr.number()).ready() {
            Wrote::Done(_) | Wrote::Already => {}
            Wrote::Refused(why) | Wrote::Unreached(why) | Wrote::Unsure(why) => {
                return (false, format!("{toast}: {why}"));
            }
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
}
