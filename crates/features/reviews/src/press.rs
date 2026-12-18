use prw_core::cli::provider::Provider;
use prw_core::config::Settings;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::log::OrLog;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::session::Kind;
use prw_core::sessions::Sessions;
use prw_core::table::Who;
use prw_pr::engine::Ctx;
use prw_pr::picture::Picture;
use prw_pr::request::PullRequest;
use prw_sessions::{end::End, record::Record};
use prw_store::keep;
use prw_store::pass::PassEvent;
use prw_types::clock;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::claim::Claim;
use crate::holds::Hold;
use crate::hung::Hung;
use crate::lockbody::StopCause;
use crate::mine::PrivateReview;
use crate::pass::ReviewPass;
use crate::prautoset::PrAutoSet;
use crate::queue::Entry;
use crate::rules::Rules;
use crate::rules::{self, QUEUES};
use crate::start::Start;
use crate::start::MINE;
use crate::stops::Stops;
use crate::time::Day;
use crate::view::View;
use crate::{pass, Error};

pub const REVIEW_STOPPED: &str = "review-stopped";

#[derive(Clone, Default, Deserialize, Serialize)]
struct StoppedNote {
    head: String,
    claude: String,
}

pub struct Said {
    pub ok: bool,
    pub message: String,
    pub extra: Value,
}

impl Said {
    pub(crate) fn new(ok: bool, message: impl Into<String>) -> Said {
        Said {
            ok,
            message: message.into(),
            extra: json!({}),
        }
    }

    pub(crate) fn no(message: impl Into<String>) -> Said {
        Self::new(false, message)
    }
}

struct Target {
    key: String,
    toast: String,
    picture: Picture,
}

pub struct Press<'a> {
    start: Start<'a>,
}

impl<'a> Press<'a> {
    pub fn of(
        state_dir: &'a StateDir,
        sessions: &'a dyn Sessions,
        programs: &'a dyn Programs,
        link: &'a dyn Provider,
        notifier: &'a dyn Notifier,
    ) -> Self {
        Self {
            start: Start::of(state_dir, sessions, programs, link, notifier),
        }
    }

    #[must_use]
    pub fn with_github(
        mut self,
        reads: &'a dyn GitHost,
        writes: &'a dyn GitHost,
        branches: &'a dyn GitHost,
        git: Option<&'a dyn Git>,
    ) -> Self {
        self.start = self.start.with_github(reads, writes, branches, git);
        self
    }

    #[must_use]
    pub fn with_account(mut self, account: Option<&'a dyn GitHost>) -> Self {
        self.start = self.start.with_account(account);
        self
    }

    pub fn quiet(ctx: &mut Ctx, state_dir: &StateDir, pr: &PrKey) -> Said {
        let (key, toast) = match Self::named(state_dir, pr) {
            Ok(named) => named,
            Err(said) => return said,
        };
        let moved = PullRequest::load(ctx, &key).and_then(|pr| pr.move_to_quiet(ctx));
        match moved {
            Ok(_) => Said::new(true, format!("{toast}: moved to Not reviewed")),
            Err(why) => Self::failed(&toast, why.line),
        }
    }

    pub(crate) fn named(state_dir: &StateDir, pr: &PrKey) -> Result<(String, String), Said> {
        if pr
            .repo_name()
            .and_then(|name| Settings::of(state_dir).repo(&name))
            .is_none()
            || pr.number().get() == 0
        {
            return Err(Said::no("which PR?"));
        }
        Ok((pr.to_string(), pr.shown()))
    }

    fn target(ctx: &Ctx, state_dir: &StateDir, pr: &PrKey) -> Result<Target, Said> {
        let (key, toast) = Self::named(state_dir, pr)?;
        let open = PullRequest::is_open_at(ctx, &key);
        let Some(picture) = ctx.picture(&key).ok().filter(|_| open) else {
            return Err(Said::no(format!("{toast} is not an open PR")));
        };
        if picture.flags.draft && !picture.mine {
            return Err(Said::no(format!(
                "{toast} is a draft: nothing to review yet"
            )));
        }
        Ok(Target {
            key,
            toast,
            picture,
        })
    }

    fn failed(toast: &str, why: impl std::fmt::Display) -> Said {
        let why = why.to_string();
        let mut said = Said::no(format!("{toast}: {why}"));
        said.extra = json!({"line": why});
        said
    }

    pub fn auto(&self, ctx: &mut Ctx, pr: &PrKey, on: bool) -> Said {
        let state_dir = self.start.state_dir;
        let at = match Self::target(ctx, state_dir, pr) {
            Ok(at) => at,
            Err(said) => return said,
        };
        let one = PrAutoSet {
            key: &at.key,
            author: &at.picture.author,
            mine: at.picture.mine,
        };
        if let Err(why) = one
            .set(ctx, state_dir, on)
            .and_then(|()| View::write(ctx, state_dir, &self.start.close()))
        {
            return Self::failed(&at.toast, why.line);
        }
        let words = if on {
            "Auto review on: a push or a reply starts its next review by itself"
        } else {
            "Auto review off: a new push waits for you"
        };
        Said::new(true, format!("{}: {words}", at.toast))
    }

    pub fn now_with(&self, ctx: &mut Ctx, pr: &PrKey, auto: bool) -> Said {
        if auto {
            let said = self.auto(ctx, pr, true);
            if !said.ok {
                return said;
            }
        }
        self.now(ctx, pr)
    }

    pub fn now(&self, ctx: &mut Ctx, pr: &PrKey) -> Said {
        let state_dir = self.start.state_dir;
        let on = match Self::target(ctx, state_dir, pr) {
            Ok(on) => on,
            Err(said) => return said,
        };
        let (key, toast) = (&on.key, &on.toast);
        let rules = Rules::read(state_dir);
        match ReviewPass::of(key).state(ctx) {
            Ok(Some(state)) if state == "running" => {
                return Self::failed(toast, "its review runs now")
            }
            Ok(Some(state)) if state == "ending" => {
                return Self::failed(toast, "its review is posting its end: Stop ends it")
            }
            Ok(Some(state)) if state == "paused" => {
                return Self::failed(toast, "its review is paused: Resume it")
            }
            Err(why) => return Self::failed(toast, why.line),
            _ => {}
        }
        if let Some(why) = rules.too_big(on.picture.size) {
            return Self::failed(toast, why);
        }
        match (rules.max_per_day, Day::started(ctx.conn, ctx.now)) {
            (Some(max), Ok(today)) if today >= max => {
                let until = clock::stamp(Day::midnight(ctx.now));
                return Self::failed(
                    toast,
                    format!("the limit of {max} a day is reached until {until}"),
                );
            }
            (_, Err(why)) => return Self::failed(toast, why.line),
            _ => {}
        }
        Stops::clear(ctx.conn, key).or_log("clear stops");
        if let Ok(pr) = PullRequest::load(ctx, key) {
            if pr.is_held() {
                if let Err(why) =
                    pr.release_held(ctx, Who::You, "Review now on a PR in Not reviewed")
                {
                    return Self::failed(toast, why.line);
                }
            }
        }
        let asked = (if on.picture.mine {
            PrivateReview::can_review(ctx, key)
        } else {
            Ok(())
        })
        .and_then(|()| Self::ask_for(ctx, key, on.picture.size))
        .and_then(|()| self.start.next(ctx));
        match asked {
            Ok(()) => self.front(ctx, key, toast),
            Err(why) => Self::failed(toast, why.line),
        }
    }

    fn ask_for(ctx: &mut Ctx, key: &str, lines: u32) -> Result<(), prw_types::failure::Failure> {
        let mut entry = if let (Some("queued"), Some(entry)) = (
            ReviewPass::of(key).state(ctx)?.as_deref(),
            Entry::get(ctx.conn, key)?,
        ) {
            entry
        } else {
            ReviewPass::of(key).queue(ctx)?;
            Entry {
                at: ctx.now,
                lines,
                ..Entry::default()
            }
        };
        entry.asked = Some(Entry::next_ask(ctx.conn)?);
        entry.placed = None;
        entry.put(ctx.conn, key)
    }

    fn front(&self, ctx: &mut Ctx, key: &str, toast: &str) -> Said {
        let state_dir = self.start.state_dir;
        let close = self.start.close();
        let at = |ctx: &Ctx| {
            ReviewPass::of(key)
                .state(ctx)
                .ok()
                .flatten()
                .unwrap_or_default()
        };
        let done = |ctx: &mut Ctx| {
            View::write(ctx, state_dir, &close).or_log("review view");
        };
        if at(ctx) == "running" {
            done(ctx);
            return Said::new(true, format!("{toast}: review started"));
        }
        let held = Hold::kept(ctx.conn, key).unwrap_or_default();
        if let Some(hold) = Hold::latest(&held) {
            done(ctx);
            return Said::new(true, format!("{toast}: queued, held by {}", hold.reason));
        }
        if let Ok(Some(session)) = close.holder(ctx, key) {
            done(ctx);
            return Said::new(
                true,
                format!("{toast}: queued, waits for {} to close", session.id),
            );
        }
        let queue = Start::queue_of(ctx, key);
        if close.free(ctx, queue).unwrap_or(0) > 0 {
            done(ctx);
            return Said::new(true, format!("{toast}: waits at the front"));
        }
        let asked = match self.question(ctx, key) {
            Ok(asked) => asked,
            Err(why) => {
                done(ctx);
                return Self::failed(toast, why.line);
            }
        };
        let how = Rules::when_busy(state_dir);
        let now = Rules::at_once(state_dir, queue) as u64;
        let answer = if how == "wait"
            || (how != "ask"
                && !asked[&how].is_null()
                && !(how == "add" && now >= rules::ALWAYS_PAST))
        {
            self.busy_answer(ctx, key, &how)
        } else {
            let mut busy = asked.clone();
            if how == "add" && !asked["add"].is_null() {
                busy["kept"] = json!("add");
            }
            done(ctx);
            return Said {
                ok: true,
                message: format!("{toast}: waits at the front, its queue's workers are busy"),
                extra: json!({"busy": busy}),
            };
        };
        done(ctx);
        match answer {
            Ok(line) => Said::new(true, format!("{toast}: {line}")),
            Err(why) => Self::failed(toast, why),
        }
    }

    fn busy_answer(&self, ctx: &mut Ctx, key: &str, how: &str) -> Result<String, Error> {
        let state_dir = self.start.state_dir;
        let queue = Start::queue_of(ctx, key);
        match how {
            "pause" => {
                let victim =
                    Self::last_by_itself(ctx, queue).ok_or("no review runs that can be paused")?;
                self.pause_it(ctx, &victim, Some(key))?;
            }
            "add" => {
                let now = Rules::at_once(state_dir, queue) as u64;
                if now >= rules::MOST {
                    return Err(Error::Refused(format!(
                        "{} workers is the most",
                        rules::MOST
                    )));
                }
                Self::set_at_once(state_dir, queue, now + 1)?;
            }
            "wait" => return Ok("waits at the front".into()),
            other => return Err(Error::Refused(format!("{other} is not a way"))),
        }
        self.start.next(ctx)?;
        Ok(
            if ReviewPass::of(key).state(ctx).ok().flatten().as_deref() == Some("running") {
                "review started".into()
            } else {
                "waits at the front".into()
            },
        )
    }

    pub(crate) fn last_by_itself(ctx: &Ctx, queue: &str) -> Option<String> {
        let mut running: Vec<(i64, bool, String)> = Start::running_in(ctx, queue)
            .ok()?
            .into_iter()
            .map(|key| {
                let since = prw_store::door::Kept::read(ctx.conn, pass::PASS, &key)
                    .ok()
                    .flatten()
                    .map_or(0, |kept| kept.since);
                (
                    since,
                    ReviewPass::of(&key).by_hand(ctx).unwrap_or(false),
                    key,
                )
            })
            .collect();
        running.sort();
        let itself = running.iter().rev().find(|(_, by_hand, _)| !by_hand);
        itself
            .or_else(|| running.first())
            .map(|(_, _, key)| key.clone())
    }

    fn pause_it(
        &self,
        ctx: &mut Ctx,
        key: &str,
        next: Option<&str>,
    ) -> Result<(), prw_types::failure::Failure> {
        let pass = ReviewPass::of(key);
        pass.advance(ctx, PassEvent::Pause, Who::You)?;
        pass.resume_next(ctx, next)?;
        Hold::put(
            ctx.conn,
            key,
            vec![Hold {
                reason: "pause".into(),
                since: ctx.now,
                until: None,
                limit: None,
            }],
        )?;
        self.start.escape(ctx, key);
        Ok(())
    }

    pub fn pause(&self, ctx: &mut Ctx, pr: &PrKey) -> Said {
        let state_dir = self.start.state_dir;
        let on = match Self::target(ctx, state_dir, pr) {
            Ok(on) => on,
            Err(said) => return said,
        };
        if ReviewPass::of(&on.key).state(ctx).ok().flatten().as_deref() != Some("running") {
            return Self::failed(&on.toast, "no review runs to pause");
        }
        if let Some(id) = ReviewPass::of(&on.key).session(ctx).ok().flatten() {
            if keep::Keep::on(ctx.conn).session_asks(&id).unwrap_or(false) {
                return Self::failed(&on.toast, "it waits at a question: answer it first");
            }
        }
        if let Err(why) = self.pause_it(ctx, &on.key, None) {
            return Self::failed(&on.toast, why.line);
        }
        self.next_and_write(ctx);
        Said::new(
            true,
            format!("{}: paused · goes on next, in its own session", on.toast),
        )
    }

    pub fn resume(&self, ctx: &mut Ctx, pr: &PrKey, force: bool) -> Said {
        let state_dir = self.start.state_dir;
        let close = self.start.close();
        let on = match Self::target(ctx, state_dir, pr) {
            Ok(on) => on,
            Err(said) => return said,
        };
        if ReviewPass::of(&on.key).state(ctx).ok().flatten().as_deref() == Some("paused") {
            let queue = Start::queue_of(ctx, &on.key);
            let free = close.free(ctx, queue).unwrap_or(0) > 0;
            let done = if free {
                self.start.resume(ctx, &on.key)
            } else {
                ReviewPass::of(&on.key).resume_next(ctx, Some(""))
            };
            View::write(ctx, state_dir, &close).or_log("review view");
            return match done {
                Ok(()) if free => Said::new(true, format!("{}: goes on", on.toast)),
                Ok(()) => Said::new(
                    true,
                    format!("{}: goes on first at the next free worker", on.toast),
                ),
                Err(why) => Self::failed(&on.toast, why.line),
            };
        }
        let Some(saved) = keep::Keep::on(ctx.conn)
            .note_get(REVIEW_STOPPED, &on.key)
            .ok()
            .flatten()
            .and_then(|raw| serde_json::from_str::<StoppedNote>(&raw).ok())
        else {
            return Self::failed(&on.toast, "no review is paused");
        };
        if !force {
            if let Some(sub) = Self::claim_or_lock_warning(ctx, &on) {
                let title = format!("Resume {}?", on.toast);
                return Said {
                    ok: false,
                    message: format!("{}: {sub}", on.toast),
                    extra: json!({"ask": {"title": title, "sub": sub, "yes": "Resume anyway"}}),
                };
            }
        }
        let raw_saved = serde_json::to_string(&saved).unwrap_or_default();
        if let Err(why) = Stops::clear(ctx.conn, &on.key).and_then(|()| {
            keep::Keep::on(ctx.conn)
                .note_del(REVIEW_STOPPED, &on.key)
                .and_then(|()| ReviewPass::of(&on.key).queue(ctx))
        }) {
            Self::keep_stopped(ctx, &on.key, &raw_saved);
            return Self::failed(&on.toast, why.line);
        }
        let same_head = on.picture.head_str() == saved.head && !saved.claude.is_empty();
        let queue = Start::queue_of(ctx, &on.key);
        let free = close.free(ctx, queue).unwrap_or(0) > 0;
        if !free {
            let entry = Entry {
                at: ctx.now,
                lines: on.picture.size,
                head: on.picture.head_str().to_string(),
                resume_head: if same_head {
                    saved.head.clone()
                } else {
                    String::new()
                },
                asked: Entry::next_ask(ctx.conn).ok(),
                ..Entry::default()
            };
            if let Err(why) = entry.put(ctx.conn, &on.key) {
                Self::rollback_resume(ctx, &on.key, &raw_saved);
                return Self::failed(&on.toast, why.line);
            }
            View::write(ctx, state_dir, &close).or_log("review view");
            return Said::new(
                true,
                format!("{}: queued to resume at the next free worker", on.toast),
            );
        }
        let started = if same_head {
            self.start.begin_resuming(ctx, &on.key)
        } else {
            self.start.begin(ctx, &on.key)
        };
        let said = match started {
            Ok(Some(_)) if same_head => Said::new(
                true,
                format!("{}: resumed in the same conversation", on.toast),
            ),
            Ok(Some(_)) => Said::new(
                true,
                format!("{}: head moved, started a new pass", on.toast),
            ),
            Ok(None) => {
                Self::rollback_resume(ctx, &on.key, &raw_saved);
                Self::failed(&on.toast, "not started")
            }
            Err(why) => {
                Self::rollback_resume(ctx, &on.key, &raw_saved);
                Self::failed(&on.toast, why.to_string())
            }
        };
        View::write(ctx, state_dir, &close).or_log("review view");
        said
    }

    fn rollback_resume(ctx: &mut Ctx, key: &str, raw_saved: &str) {
        if ReviewPass::of(key).state(ctx).ok().flatten().as_deref() == Some("queued") {
            ReviewPass::of(key)
                .advance(ctx, PassEvent::Drop, Who::App)
                .or_log("rollback review pass");
        }
        Self::keep_stopped(ctx, key, raw_saved);
    }

    fn keep_stopped(ctx: &Ctx, key: &str, raw_saved: &str) {
        keep::Keep::on(ctx.conn)
            .note_put(REVIEW_STOPPED, key, raw_saved)
            .or_log("review stopped note");
    }

    fn claim_or_lock_warning(ctx: &Ctx, on: &Target) -> Option<String> {
        if let Ok(Some(claim)) = Claim::held(ctx.conn, &on.key, ctx.now) {
            return Some(format!(
                "Session {} claimed this PR. Resume anyway?",
                claim.session
            ));
        }
        on.picture
            .reviews
            .iter()
            .rfind(|rev| !rev.mine && rev.state == "CHANGES_REQUESTED" && rev.lock.is_some())
            .map(|rev| format!("{} holds a review lock on GitHub. Resume anyway?", rev.by))
    }

    pub fn stop(&self, ctx: &mut Ctx, pr: &PrKey) -> Said {
        let state_dir = self.start.state_dir;
        let (key, toast) = match Self::named(state_dir, pr) {
            Ok(named) => named,
            Err(said) => return said,
        };
        let picture = ctx.picture(&key).ok();
        let mine = picture.as_ref().is_some_and(|one| one.mine);
        let head = picture.map(|one| one.head_str().to_string());
        let claude = ReviewPass::of(&key)
            .session(ctx)
            .ok()
            .flatten()
            .and_then(|id| id.parse().ok())
            .and_then(|sid| Record::get(ctx.conn, &sid).ok().flatten())
            .and_then(|session| session.conversation)
            .map(|conv| conv.to_string())
            .unwrap_or_default();
        let state = ReviewPass::of(&key)
            .state(ctx)
            .ok()
            .flatten()
            .unwrap_or_default();
        let short = crate::short::Kind::of(ctx.conn, &key).is_some();
        let ended = match state.as_str() {
            "queued" => ReviewPass::of(&key)
                .advance(ctx, PassEvent::Drop, Who::App)
                .and_then(|_| ReviewPass::of(&key).stopped_on(ctx)),
            "running" | "paused" | "ending" => {
                Hung::of(state_dir, self.start.sessions, self.start.programs)
                    .end_running(ctx, &key, PassEvent::Stop, Who::You, StopCause::StopPressed)
                    .map(|_| ())
            }
            _ => return Self::failed(&toast, "no review to stop"),
        };
        let cleaned = ended
            .and_then(|()| match head.as_deref().filter(|_| !short) {
                Some(head) => Stops::hold(ctx.conn, &key, head),
                None => Ok(()),
            })
            .and_then(|()| Entry::del(ctx.conn, &key))
            .and_then(|()| Hold::clear(ctx.conn, &key));
        if let Err(why) = cleaned {
            return Self::failed(&toast, why.line);
        }
        if !mine {
            if let Some(head) = head.filter(|head| !head.is_empty()) {
                let note = StoppedNote { head, claude };
                keep::Keep::on(ctx.conn)
                    .note_put(
                        REVIEW_STOPPED,
                        &key,
                        &serde_json::to_string(&note).unwrap_or_default(),
                    )
                    .or_log("review stopped note");
            }
        }
        self.next_and_write(ctx);
        Said::new(true, format!("{toast}: stopped"))
    }

    pub fn close(&self, ctx: &mut Ctx, pr: &PrKey) -> Said {
        let state_dir = self.start.state_dir;
        let (key, toast) = match Self::named(state_dir, pr) {
            Ok(named) => named,
            Err(said) => return said,
        };
        if matches!(
            ReviewPass::of(&key).state(ctx).ok().flatten().as_deref(),
            Some("running" | "paused" | "ending")
        ) {
            return Self::failed(&toast, "its review has not ended: Stop ends it");
        }
        let session = Record::of_pr(ctx.conn, &key)
            .ok()
            .flatten()
            .filter(|session| session.kind == Kind::Review);
        match session {
            Some(session) => {
                match End::of(state_dir, self.start.sessions, self.start.programs)
                    .close(ctx.conn, &session)
                {
                    Ok(()) => Said::new(true, format!("{toast}: its session is closed")),
                    Err(why) => Self::failed(&toast, why),
                }
            }
            None => Self::failed(&toast, "no session is open"),
        }
    }

    pub fn busy(&self, ctx: &mut Ctx, pr: &PrKey, how: &str, always: bool) -> Said {
        let state_dir = self.start.state_dir;
        let on = match Self::target(ctx, state_dir, pr) {
            Ok(on) => on,
            Err(said) => return said,
        };
        if !Rules::is_way(how) {
            return Self::failed(&on.toast, format!("{how} is not a way"));
        }
        if always {
            let saved = Settings::put(state_dir, &["auto_review", "when_busy"], json!(how));
            if let Err(why) = saved {
                return Self::failed(&on.toast, why);
            }
        }
        let line = self.busy_answer(ctx, &on.key, how);
        View::write(ctx, state_dir, &self.start.close()).or_log("review view");
        match line {
            Ok(line) => Said::new(true, format!("{}: {line}", on.toast)),
            Err(why) => Self::failed(&on.toast, why),
        }
    }

    pub fn order(&self, ctx: &mut Ctx, keys: &[&str], reset: bool, moved: Option<&str>) -> Said {
        let queued = ReviewPass::keys_in(ctx, "queued").unwrap_or_default();
        let wanted: Vec<&str> = keys
            .iter()
            .copied()
            .filter(|key| queued.iter().any(|queued| queued == key))
            .collect();
        if !reset && wanted.is_empty() {
            return Said::no(if keys.is_empty() {
                "which order?"
            } else {
                "Nothing of that is queued now."
            });
        }
        for key in &queued {
            let rank = wanted.iter().position(|name| *name == key.as_str());
            if let Ok(Some(mut entry)) = Entry::get(ctx.conn, key) {
                entry.placed = rank.and_then(|rank| u32::try_from(rank).ok());
                entry.put(ctx.conn, key).or_log("review queue order");
            }
        }
        View::write(ctx, self.start.state_dir, &self.start.close()).or_log("review view");
        if reset {
            return Said::new(true, "Queue back to the automatic order");
        }
        let named: Vec<String> = wanted.iter().map(|key| PrKey::shown_of(key)).collect();
        let mut answer = Said::new(
            true,
            format!("Queue reordered by you: {}", named.join(", ")),
        );
        let moved = moved
            .filter(|moved| wanted.contains(moved))
            .and_then(|moved| moved.parse::<PrKey>().ok());
        if let Some(pr) = moved {
            answer.extra = self.now(ctx, &pr).extra;
        }
        answer
    }

    pub fn listed(&self, ctx: &Ctx) -> Vec<String> {
        let queued = ReviewPass::keys_in(ctx, "queued").unwrap_or_default();
        let entries = Entry::all(ctx.conn)
            .unwrap_or_default()
            .into_iter()
            .filter(|(key, _)| queued.contains(key))
            .collect();
        Entry::in_order(entries, ctx.now, Rules::read(self.start.state_dir).max_wait)
    }

    fn set_at_once(state_dir: &StateDir, queue: &str, n: u64) -> Result<(), Error> {
        Ok(Settings::put(
            state_dir,
            &["auto_review", "at_once", queue],
            json!(n),
        )?)
    }

    pub fn at_once(&self, ctx: &mut Ctx, queue: &str, n: Option<u64>, ack: bool) -> Said {
        let Some(worker) = Rules::worker(queue) else {
            return Said::no(format!(
                "which queue? {}",
                QUEUES.map(|(name, _)| name).join(" or ")
            ));
        };
        let Some(n) = n.filter(|n| (1..=rules::MOST).contains(n)) else {
            return Said::no(format!("workers are 1 to {}", rules::MOST));
        };
        let state_dir = self.start.state_dir;
        let now = Rules::at_once(state_dir, queue) as u64;
        if n > now && !ack {
            let title = format!("Add another {worker} worker?");
            let sub = format!("{n} reviews would run at the same time, each using your usage.");
            let past = n > rules::ALWAYS_PAST;
            let costs = if past {
                json!([{"reviews": Rules::reviews_in(queue), "mb": null, "of": null}])
            } else {
                json!([])
            };
            return Said {
                ok: false,
                message: title.clone(),
                extra: json!({"ask": {
                    "title": title, "sub": sub, "text": sub,
                    "queue": queue, "n": n, "yes": "Add a worker",
                    "costs": costs, "least": rules::COST_LEAST, "always": past, "past": rules::ALWAYS_PAST,
                }}),
            };
        }
        if let Err(why) = Self::set_at_once(state_dir, queue, n) {
            return Said::no(why);
        }
        self.next_and_write(ctx);
        Said::new(true, format!("{worker} workers: {n}"))
    }

    fn next_and_write(&self, ctx: &mut Ctx) {
        let close = self.start.close();
        self.start
            .next(ctx)
            .and_then(|()| View::write(ctx, self.start.state_dir, &close))
            .or_log("next review pass");
    }

    fn question(&self, ctx: &Ctx, key: &str) -> Result<Value, Failure> {
        let state_dir = self.start.state_dir;
        let queue = Start::queue_of(ctx, key);
        let n = Rules::at_once(state_dir, queue);
        let pr_key: PrKey = key.parse()?;
        let (repo, number) = (pr_key.repo(), pr_key.number());
        let worker = Rules::worker(queue).unwrap_or("review");
        let title = if n > 1 {
            format!("All {n} {worker} workers are busy")
        } else {
            format!("The {worker} worker is busy")
        };
        let add = (n as u64) < rules::MOST;
        Ok(json!({
            "key": key, "queue": queue, "title": title, "sub": format!("Start {repo} #{number} now?"),
            "pause": Self::pause_answer(ctx, queue),
            "add": add.then(|| json!({
                "title": "Add another worker and start it",
                "text": format!("{} reviews at the same time: more of your usage at once.", n + 1),
            })),
            "wait": {"title": "Wait at the front", "text": "It starts when a worker is free."},
        }))
    }

    fn pause_answer(ctx: &Ctx, queue: &str) -> Value {
        let Some(victim) = Self::last_by_itself(ctx, queue) else {
            return Value::Null;
        };
        let Ok(pr_key) = victim.parse::<PrKey>() else {
            return Value::Null;
        };
        let (repo, number) = (pr_key.repo(), pr_key.number());
        let short = format!("{repo} #{number}");
        let since = prw_store::door::Kept::read(ctx.conn, pass::PASS, &victim)
            .ok()
            .flatten()
            .map_or(0, |kept| kept.since);
        let at = clock::local_minutes(since);
        let at = format!("{:02}:{:02}", at / 60, at % 60);
        let who = if ReviewPass::of(&victim).by_hand(ctx).unwrap_or(false) {
            format!("{short}, the one you asked for first, started at {at}")
        } else {
            format!("{short} started by itself at {at}")
        };
        let keeps = if Start::queue_of(ctx, &victim) == MINE {
            "Nothing of it is on GitHub."
        } else {
            "Its lock stays on GitHub."
        };
        json!({
            "repo": repo, "pr": number, "title": format!("Pause {short} and start it"),
            "text": format!("{who}. It keeps its work and goes on next, in its own session. {keeps}"),
        })
    }
}

#[cfg(test)]
#[path = "tests/press.rs"]
mod tests;
