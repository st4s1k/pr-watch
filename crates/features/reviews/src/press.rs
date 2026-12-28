use prw_core::config::Settings;
use prw_core::log::{self, OrLog};
use prw_core::session::Kind;
use prw_core::table::Who;
use prw_pr::engine::Ctx;
use prw_pr::lane::{CtxLane, DirectCtx};
use prw_pr::picture::Picture;
use prw_pr::request::PullRequest;
use prw_sessions::{end::End, lane::OfCtx, record::Record};
use prw_store::keep;
use prw_store::pass::PassEvent;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use prw_types::AskFor;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::act::Act;
use crate::claim::Claim;
use crate::goeson::GoesOn;
use crate::holds::{Hold, Reason};
use crate::hung::Hung;
use crate::lockbody::StopCause;
use crate::mine::PrivateReview;
use crate::parts::ReviewParts;
use crate::pass::ReviewPass;
use crate::prautoset::PrAutoSet;
use crate::queue::{Entry, Reads};
use crate::reviewrules::Rules;
use crate::reviewrules::{self, QUEUES};
use crate::rules::press::{BusyFrontChoice, PressRule, TargetSnap};
use crate::start::Start;
use crate::start::MINE;
use crate::startfault::StartFault;
use crate::stops::Stops;
use crate::time::Day;
use crate::view::View;
use crate::{pass, short, Error};

pub const REVIEW_STOPPED: &str = "review-stopped";

#[derive(Clone, Default, Deserialize, Serialize)]
struct StoppedNote {
    head: String,
    claude: String,
}

#[derive(Debug)]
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

pub(crate) struct NamedPr {
    pub(crate) key: String,
    pub(crate) toast: String,
}

struct Target {
    key: String,
    toast: String,
    picture: Picture,
}

enum Resumable {
    Paused(NamedPr),
    Stopped(Box<Target>, StoppedNote),
}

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

pub struct Press<'a> {
    start: Start<'a>,
}

impl<'a> Press<'a> {
    pub fn of(parts: ReviewParts<'a>) -> Self {
        Self {
            start: Start::of(parts),
        }
    }

    pub fn quiet(ctx: &mut Ctx, state_dir: &StateDir, pr: &PrKey) -> Said {
        let NamedPr { key, toast } = match Self::named(state_dir, pr) {
            Ok(named) => named,
            Err(said) => return said,
        };
        let moved = PullRequest::load(ctx, &key).and_then(|pr| pr.move_to_quiet(ctx));
        match moved {
            Ok(_) => Said::new(true, format!("{toast}: moved to Not reviewed")),
            Err(why) => Self::failed(&toast, why.line),
        }
    }

    pub(crate) fn named(state_dir: &StateDir, pr: &PrKey) -> Result<NamedPr, Said> {
        let ok = pr
            .repo_name()
            .and_then(|name| Settings::of(state_dir).repo(&name))
            .is_some()
            && pr.number().get() > 0;
        PressRule::decide_target(
            &TargetSnap {
                repo_and_number_ok: ok,
                open: true,
                draft: false,
            },
            true,
            "",
        )?;
        Ok(NamedPr {
            key: pr.to_string(),
            toast: pr.shown(),
        })
    }

    fn not_known_closed(ctx: &Ctx, state_dir: &StateDir, pr: &PrKey) -> Result<NamedPr, Said> {
        let on = Self::named(state_dir, pr)?;
        let open = PullRequest::read(ctx, &on.key)
            .map_or(true, |row| row.is_some_and(|row| row.is_open()));
        let (draft, mine) = ctx.picture(&on.key).map_or((false, false), |picture| {
            (picture.flags.draft, picture.mine)
        });
        PressRule::decide_target(
            &TargetSnap {
                repo_and_number_ok: true,
                open,
                draft,
            },
            mine,
            &on.toast,
        )?;
        Ok(on)
    }

    fn target(ctx: &Ctx, state_dir: &StateDir, pr: &PrKey) -> Result<Target, Said> {
        let NamedPr { key, toast } = Self::not_known_closed(ctx, state_dir, pr)?;
        let read = PullRequest::read(ctx, &key).and_then(|_| ctx.picture(&key));
        match read {
            Ok(picture) => Ok(Target {
                key,
                toast,
                picture,
            }),
            Err(why) => Err(Self::failed(&toast, why.line)),
        }
    }

    fn failed(toast: &str, why: impl std::fmt::Display) -> Said {
        let why = why.to_string();
        let mut said = Said::no(format!("{toast}: {why}"));
        said.extra = json!({"line": why});
        said
    }

    pub fn auto_in(&self, lane: &impl CtxLane, pr: &PrKey, on: bool) -> Said {
        let state_dir = self.start.parts.state_dir;
        let (dir_c, pr_c) = (state_dir.clone(), pr.clone());
        let saved = lane.write(move |ctx| -> Result<Target, Said> {
            let at = Self::target(ctx, &dir_c, &pr_c)?;
            let one = PrAutoSet {
                key: &at.key,
                author: &at.picture.author,
                mine: at.picture.mine,
            };
            one.set(ctx, &dir_c, on)
                .map_err(|why| Self::failed(&at.toast, why.line))?;
            Ok(at)
        });
        let at = match saved {
            Ok(Ok(at)) => at,
            Ok(Err(said)) => return said,
            Err(why) => return Said::no(why.line),
        };
        if let Err(why) = View::write_in(lane, state_dir, &self.start.close()) {
            return Self::failed(&at.toast, why.line);
        }
        let words = PressRule::auto_message(on);
        Said::new(true, format!("{}: {words}", at.toast))
    }

    pub fn now_with(&self, ctx: &mut Ctx, pr: &PrKey, auto: bool, ask: AskFor) -> Said {
        self.now_with_in(&DirectCtx::on(ctx), pr, auto, ask)
    }

    pub fn now_with_in(&self, lane: &impl CtxLane, pr: &PrKey, auto: bool, ask: AskFor) -> Said {
        if auto {
            let said = self.auto_in(lane, pr, true);
            if !said.ok {
                return said;
            }
        }
        self.now_in(lane, pr, ask)
    }

    fn now_in(&self, lane: &impl CtxLane, pr: &PrKey, ask: AskFor) -> Said {
        let (dir_c, pr_c) = (self.start.parts.state_dir.clone(), pr.clone());
        let prepared = lane.write(move |ctx| Self::prepare_now(ctx, &dir_c, &pr_c, ask));
        let on = match prepared {
            Ok(Ok(on)) => on,
            Ok(Err(said)) => return said,
            Err(why) => return Self::failed(&pr.shown(), why.line),
        };
        if let Err(why) = self.start.ready_by_hand_in(lane, pr) {
            View::write_in(lane, self.start.parts.state_dir, &self.start.close())
                .or_log("review view");
            return Self::failed(&on.toast, why);
        }
        match self.start.next_in(lane) {
            Ok(()) => self.front_in(lane, &on.key, &on.toast),
            Err(why) => Self::failed(&on.toast, why.line),
        }
    }

    fn prepare_now(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        pr: &PrKey,
        ask: AskFor,
    ) -> Result<Target, Said> {
        let on = Self::target(ctx, state_dir, pr)?;
        let (key, toast) = (&on.key, &on.toast);
        let rules = Rules::read(state_dir);
        match ReviewPass::of(key).state(ctx) {
            Ok(Some(state)) if state == "running" => {
                return Err(Self::failed(toast, "its review runs now"))
            }
            Ok(Some(state)) if state == "ending" => {
                return Err(Self::failed(
                    toast,
                    "its review is posting its end: Stop ends it",
                ))
            }
            Ok(Some(state)) if state == "paused" => {
                return Err(Self::failed(toast, "its review is paused: Resume it"))
            }
            Err(why) => return Err(Self::failed(toast, why.line)),
            _ => {}
        }
        if let Some(why) = rules.too_big(on.picture.size) {
            return Err(Self::failed(toast, why));
        }
        match (rules.max_per_day, Day::started(ctx.conn, ctx.now)) {
            (Some(max), Ok(today)) if today >= max => {
                let until = clock::when(Day::midnight(ctx.now), ctx.now);
                return Err(Self::failed(
                    toast,
                    format!("the limit of {max} a day is reached until {until}"),
                ));
            }
            (_, Err(why)) => return Err(Self::failed(toast, why.line)),
            _ => {}
        }
        Stops::clear(ctx.conn, key).or_log("clear stops");
        keep::Keep::on(ctx.conn)
            .note_del(crate::start::REVIEW_GATE, key)
            .or_log("clear review gate");
        if let Ok(pr) = PullRequest::load(ctx, key) {
            if pr.is_held() {
                if let Err(why) =
                    pr.release_held(ctx, Who::You, "Review now on a PR in Not reviewed")
                {
                    return Err(Self::failed(toast, why.line));
                }
            } else if pr.is_waiting_for_gate() {
                if let Err(why) = pr.enter(
                    ctx,
                    prw_pr::pr::Pr::InReview,
                    Who::You,
                    "Review now on a PR waiting for gate",
                ) {
                    return Err(Self::failed(toast, why.line));
                }
            }
        }
        let asked = (if on.picture.mine {
            PrivateReview::can_review(ctx, key)
        } else {
            Ok(())
        })
        .and_then(|()| Self::ask_for(ctx, key, &on.picture, ask));
        match asked {
            Ok(()) => Ok(on),
            Err(why) => Err(Self::failed(toast, why.line)),
        }
    }

    fn ask_for(ctx: &mut Ctx, key: &str, picture: &Picture, ask: AskFor) -> Result<(), Failure> {
        if Self::look_waits(ctx, key)? {
            Act::drop_queued(ctx, key)?;
        }
        let mut entry = if let (Some("queued"), Some(entry)) = (
            ReviewPass::of(key).state(ctx)?.as_deref(),
            Entry::get(ctx.conn, key)?,
        ) {
            entry
        } else {
            ReviewPass::of(key).queue(ctx)?;
            Entry {
                at: ctx.now,
                lines: picture.size,
                head: picture.head_str().to_string(),
                mine: picture.mine,
                ..Entry::default()
            }
        };
        if ask == AskFor::Full {
            entry.reads = Reads::Whole;
        }
        entry.asked = Some(Entry::next_ask(ctx.conn)?);
        entry.placed = None;
        entry.put(ctx.conn, key)
    }

    fn look_waits(ctx: &Ctx, key: &str) -> Result<bool, Failure> {
        Ok(ReviewPass::of(key).state(ctx)?.as_deref() == Some("queued")
            && short::Kind::read(ctx.conn, key)?.is_some())
    }

    fn front_in(&self, lane: &impl CtxLane, key: &str, toast: &str) -> Said {
        let state_dir = self.start.parts.state_dir;
        let close = self.start.close();
        let done = || View::write_in(lane, state_dir, &close).or_log("review view");
        let (state, held, queue) = match lane.read(|ctx| {
            let state = ReviewPass::of(key)
                .state(ctx)
                .ok()
                .flatten()
                .unwrap_or_default();
            let held: Vec<Hold> = Hold::kept(ctx.conn, key)
                .unwrap_or_default()
                .into_iter()
                .filter(|hold| hold.reason != Reason::Hours)
                .collect();
            let queue = Start::queue_of(ctx, key);
            (state, held, queue)
        }) {
            Ok(read) => read,
            Err(why) => return Self::failed(toast, why.line),
        };
        let holder_id = close
            .holder_in(lane, key)
            .ok()
            .flatten()
            .map(|session| session.id.clone());
        let free = close.free_in(lane, queue).unwrap_or(0);
        if let Some(said) = PressRule::front_early(
            toast,
            &state,
            Hold::latest(&held).map(|hold| hold.reason),
            holder_id.as_deref(),
            free,
        ) {
            done();
            return said;
        }
        let asked = match lane.read(|ctx| self.question(ctx, key)) {
            Ok(Ok(asked)) => asked,
            Ok(Err(why)) | Err(why) => {
                done();
                return Self::failed(toast, why.line);
            }
        };
        let how = Rules::when_busy(state_dir);
        let now = Rules::at_once(state_dir, queue) as u64;
        let answer = match PressRule::decide_busy_front(
            &how,
            asked[&how].is_null(),
            asked["add"].is_null(),
            now,
            reviewrules::ALWAYS_PAST,
        ) {
            BusyFrontChoice::StartBusyAction(chosen) => self.busy_answer_in(lane, key, &chosen),
            BusyFrontChoice::ReturnWaitingWithQuestion { add_kept } => {
                let mut busy = asked.clone();
                if add_kept {
                    busy["kept"] = json!("add");
                }
                done();
                return Said {
                    ok: true,
                    message: format!("{toast}: waits at the front, its queue's workers are busy"),
                    extra: json!({"busy": busy}),
                };
            }
        };
        done();
        match answer {
            Ok(line) => Said::new(true, format!("{toast}: {line}")),
            Err(why) => Self::failed(toast, why),
        }
    }

    fn busy_answer_in(&self, lane: &impl CtxLane, key: &str, how: &str) -> Result<String, Error> {
        let state_dir = self.start.parts.state_dir;
        let queue = lane.read(|ctx| Start::queue_of(ctx, key))?;
        match how {
            "pause" => {
                let victim = lane
                    .read(|ctx| Self::last_by_itself(ctx, queue))?
                    .ok_or("no review runs that can be paused")?;
                self.pause_it_in(lane, &victim, Some(key))?;
            }
            "add" => {
                let now = Rules::at_once(state_dir, queue) as u64;
                if now >= reviewrules::MOST {
                    return Err(Error::Refused(format!(
                        "{} workers is the most",
                        reviewrules::MOST
                    )));
                }
                Self::set_at_once(state_dir, queue, now + 1)?;
            }
            "wait" => return Ok("waits at the front".into()),
            other => return Err(Error::Refused(format!("{other} is not a way"))),
        }
        self.start.next_in(lane)?;
        let running = lane.read(|ctx| {
            ReviewPass::of(key).state(ctx).ok().flatten().as_deref() == Some("running")
        })?;
        Ok(if running {
            "review started".into()
        } else {
            "waits at the front".into()
        })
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

    fn pause_it_in(
        &self,
        lane: &impl CtxLane,
        key: &str,
        sent_first: Option<&str>,
    ) -> Result<(), Failure> {
        let (key_s, sent) = (key.to_string(), sent_first.map(String::from));
        lane.write(move |ctx| -> Result<(), Failure> {
            let pass = ReviewPass::of(&key_s);
            if let Some(sent) = &sent {
                StartFault::forget(ctx.conn, sent)?;
            }
            let goes_on = sent.map_or(GoesOn::AfterNextEnd, GoesOn::After);
            pass.advance(ctx, PassEvent::Pause, Who::You)?;
            pass.resume_next(ctx, Some(&goes_on))?;
            Hold::put(
                ctx.conn,
                &key_s,
                vec![Hold {
                    reason: Reason::Pause,
                    since: ctx.now,
                    until: None,
                    limit: None,
                }],
            )
        })??;
        self.start.escape_in(lane, key);
        Ok(())
    }

    fn let_next_go_first_in(&self, lane: &impl CtxLane, key: &str) -> Result<(), Failure> {
        let queue = lane.read(|ctx| Start::queue_of(ctx, key))?;
        let Some(next) = self.start.next_due_in(lane, queue)? else {
            return Ok(());
        };
        let key_s = key.to_string();
        lane.write(move |ctx| {
            let pass = ReviewPass::of(&key_s);
            if pass.goes_on(ctx)? == Some(GoesOn::AfterNextEnd) {
                pass.resume_next(ctx, Some(&GoesOn::After(next)))?;
            }
            Ok(())
        })?
    }

    pub fn pause_in(&self, lane: &impl CtxLane, pr: &PrKey) -> Said {
        let state_dir = self.start.parts.state_dir;
        let read = lane.read(|ctx| -> Result<NamedPr, Said> {
            let on = Self::not_known_closed(ctx, state_dir, pr)?;
            if ReviewPass::of(&on.key).state(ctx).ok().flatten().as_deref() != Some("running") {
                return Err(Self::failed(&on.toast, "no review runs to pause"));
            }
            if let Some(id) = ReviewPass::of(&on.key).session(ctx).ok().flatten() {
                if keep::Keep::on(ctx.conn).session_asks(&id).unwrap_or(false) {
                    return Err(Self::failed(
                        &on.toast,
                        "it waits at a question: answer it first",
                    ));
                }
            }
            Ok(on)
        });
        let on = match read {
            Ok(Ok(on)) => on,
            Ok(Err(said)) => return said,
            Err(why) => return Self::failed(&pr.shown(), why.line),
        };
        if let Err(why) = self.pause_it_in(lane, &on.key, None) {
            return Self::failed(&on.toast, why.line);
        }
        self.let_next_go_first_in(lane, &on.key)
            .or_log("the review a paused one waits for");
        self.next_and_write_in(lane);
        Said::new(
            true,
            format!("{}: paused · goes on next, in its own session", on.toast),
        )
    }

    pub fn resume_in(&self, lane: &impl CtxLane, pr: &PrKey, force: bool) -> Said {
        let state_dir = self.start.parts.state_dir;
        let read = lane.read(|ctx| -> Result<_, Said> {
            let on = Self::not_known_closed(ctx, state_dir, pr)?;
            let pass = ReviewPass::of(&on.key);
            let version = pass.version(ctx).unwrap_or(0);
            let queue = Start::queue_of(ctx, &on.key);
            if pass.state(ctx).ok().flatten().as_deref() == Some("paused") {
                return Ok((Resumable::Paused(on), queue, version));
            }
            let Some(saved) = keep::Keep::on(ctx.conn)
                .note_get(REVIEW_STOPPED, &on.key)
                .ok()
                .flatten()
                .and_then(|raw| serde_json::from_str::<StoppedNote>(&raw).ok())
            else {
                return Err(Self::failed(&on.toast, "no review is paused"));
            };
            let on = Self::target(ctx, state_dir, pr)?;
            if !force {
                if let Some(sub) = Self::claim_or_lock_warning(ctx, &on) {
                    let title = format!("Resume {}?", on.toast);
                    return Err(Said {
                        ok: false,
                        message: format!("{}: {sub}", on.toast),
                        extra: json!({"ask": {"title": title, "sub": sub, "yes": "Resume anyway"}}),
                    });
                }
            }
            Ok((Resumable::Stopped(Box::new(on), saved), queue, version))
        });
        let (found, queue, version) = match read {
            Ok(Ok(found)) => found,
            Ok(Err(said)) => return said,
            Err(why) => return Self::failed(&pr.shown(), why.line),
        };
        match found {
            Resumable::Paused(on) => self.resume_paused_in(lane, &on, queue, version),
            Resumable::Stopped(on, saved) => {
                self.resume_stopped_in(lane, &on, saved, queue, version)
            }
        }
    }

    fn resume_paused_in(
        &self,
        lane: &impl CtxLane,
        on: &NamedPr,
        queue: &str,
        version: i64,
    ) -> Said {
        let state_dir = self.start.parts.state_dir;
        let close = self.start.close();
        let free = close.free_in(lane, queue).unwrap_or(0) > 0;
        let done = if free {
            self.start.resume_in(lane, &on.key, Some(version))
        } else {
            let key_s = on.key.clone();
            lane.write(move |ctx| -> Result<(), Failure> {
                let pass = ReviewPass::of(&key_s);
                pass.assert_version(ctx, version)?;
                pass.resume_next(ctx, Some(&GoesOn::First))
            })
            .and_then(|res| res)
        };
        if let Err(why) = done {
            return Self::failed(&on.toast, why.line);
        }
        View::write_in(lane, state_dir, &close).or_log("review view");
        if free {
            Said::new(true, format!("{}: goes on", on.toast))
        } else {
            Said::new(
                true,
                format!("{}: goes on first at the next free worker", on.toast),
            )
        }
    }

    fn resume_stopped_in(
        &self,
        lane: &impl CtxLane,
        on: &Target,
        saved: StoppedNote,
        queue: &str,
        version: i64,
    ) -> Said {
        let state_dir = self.start.parts.state_dir;
        let close = self.start.close();
        let same_head = on.picture.head_str() == saved.head && !saved.claude.is_empty();
        let free = close.free_in(lane, queue).unwrap_or(0) > 0;
        let (key_s, head_s, size) = (
            on.key.clone(),
            on.picture.head_str().to_string(),
            on.picture.size,
        );
        let resume_head = if same_head { saved.head } else { String::new() };
        let queued = lane.write(move |ctx| -> Result<(), Failure> {
            let pass = ReviewPass::of(&key_s);
            pass.assert_version(ctx, version)?;
            pass.queue(ctx)?;
            let entry = Entry {
                at: ctx.now,
                lines: size,
                head: head_s,
                resume_head,
                asked: Entry::next_ask(ctx.conn).ok(),
                ..Entry::default()
            };
            if let Err(why) = entry.put(ctx.conn, &key_s) {
                Self::rollback_resume(ctx, &key_s);
                return Err(why);
            }
            Ok(())
        });
        if let Err(why) = queued.and_then(|res| res) {
            return Self::failed(&on.toast, why.line);
        }
        let key_s = on.key.clone();
        if !free {
            lane.write(move |ctx| Self::lift_stop(ctx, &key_s))
                .or_log("lift review stop");
            View::write_in(lane, state_dir, &close).or_log("review view");
            return Said::new(
                true,
                format!("{}: queued to resume at the next free worker", on.toast),
            );
        }
        let started = if same_head {
            self.start.begin_resuming_in(lane, &on.key)
        } else {
            self.start.begin_in(lane, &on.key)
        };
        let said = match started {
            Ok(Some(_)) => {
                lane.write(move |ctx| Self::lift_stop(ctx, &key_s))
                    .or_log("lift review stop");
                if same_head {
                    Said::new(
                        true,
                        format!("{}: resumed in the same conversation", on.toast),
                    )
                } else {
                    Said::new(
                        true,
                        format!("{}: head moved, started a new pass", on.toast),
                    )
                }
            }
            Ok(None) => {
                lane.write(move |ctx| Self::rollback_resume(ctx, &key_s))
                    .or_log("rollback review resume");
                Self::failed(&on.toast, "not started")
            }
            Err(why) => {
                lane.write(move |ctx| Self::rollback_resume(ctx, &key_s))
                    .or_log("rollback review resume");
                Self::failed(&on.toast, why.to_string())
            }
        };
        View::write_in(lane, state_dir, &close).or_log("review view");
        said
    }

    fn lift_stop(ctx: &Ctx, key: &str) {
        Stops::clear(ctx.conn, key).or_log("clear stops");
        keep::Keep::on(ctx.conn)
            .note_del(REVIEW_STOPPED, key)
            .or_log("review stopped note");
    }

    fn rollback_resume(ctx: &mut Ctx, key: &str) {
        if ReviewPass::of(key).state(ctx).ok().flatten().as_deref() == Some("queued") {
            ReviewPass::of(key)
                .advance(ctx, PassEvent::Drop, Who::App)
                .or_log("rollback review pass");
        }
        Entry::del(ctx.conn, key).or_log("rollback review entry");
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
        self.stop_in(&DirectCtx::on(ctx), pr)
    }

    pub fn stop_in(&self, lane: &impl CtxLane, pr: &PrKey) -> Said {
        let state_dir = self.start.parts.state_dir;
        let NamedPr { key, toast } = match Self::named(state_dir, pr) {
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
            Err(why) => return Self::failed(&toast, why.line),
        };
        let ended = match PressRule::decide_stop(&state, &toast) {
            Ok(true) => Self::stop_queued_in(lane, &key, version, info),
            Ok(false) => {
                let res = Hung::of(
                    state_dir,
                    self.start.parts.sessions,
                    self.start.parts.programs,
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
            return Self::failed(&toast, why.line);
        }
        self.next_and_write_in(lane);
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

    pub fn close_in(&self, lane: &impl CtxLane, pr: &PrKey) -> Said {
        let state_dir = self.start.parts.state_dir;
        let NamedPr { key, toast } = match Self::named(state_dir, pr) {
            Ok(named) => named,
            Err(said) => return said,
        };
        let session = lane.read(|ctx| -> Result<Option<Record>, Said> {
            if matches!(
                ReviewPass::of(&key).state(ctx).ok().flatten().as_deref(),
                Some("running" | "paused" | "ending")
            ) {
                return Err(Self::failed(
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
            Err(why) => return Self::failed(&toast, why.line),
        };
        match session {
            Some(session) => {
                match End::of(
                    state_dir,
                    self.start.parts.sessions,
                    self.start.parts.programs,
                )
                .close_in(&OfCtx(lane), &session)
                {
                    Ok(_) => Said::new(true, format!("{toast}: its session is closed")),
                    Err(why) => Self::failed(&toast, why),
                }
            }
            None => Self::failed(&toast, "no session is open"),
        }
    }

    pub fn busy_in(&self, lane: &impl CtxLane, pr: &PrKey, how: &str, always: bool) -> Said {
        let state_dir = self.start.parts.state_dir;
        let on = match lane.read(|ctx| Self::not_known_closed(ctx, state_dir, pr)) {
            Ok(Ok(on)) => on,
            Ok(Err(said)) => return said,
            Err(why) => return Self::failed(&pr.shown(), why.line),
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
        let line = self.busy_answer_in(lane, &on.key, how);
        View::write_in(lane, state_dir, &self.start.close()).or_log("review view");
        match line {
            Ok(line) => Said::new(true, format!("{}: {line}", on.toast)),
            Err(why) => Self::failed(&on.toast, why),
        }
    }

    pub fn order(&self, ctx: &mut Ctx, keys: &[&str], reset: bool, moved: Option<&str>) -> Said {
        self.order_in(&DirectCtx::on(ctx), keys, reset, moved)
    }

    pub fn order_in(
        &self,
        lane: &impl CtxLane,
        keys: &[&str],
        reset: bool,
        moved: Option<&str>,
    ) -> Said {
        let keys_owned: Vec<String> = keys.iter().map(|s| (*s).to_string()).collect();
        let wanted = lane.write(move |ctx| -> Result<Vec<String>, Said> {
            let unsaved = |why: Failure| {
                let said = Said::no(format!("The queue order was not saved: {why}"));
                Err::<(), _>(why).or_log("review queue order");
                said
            };
            let queued = ReviewPass::keys_in(ctx, "queued").map_err(unsaved)?;
            let wanted: Vec<String> = keys_owned
                .iter()
                .filter(|key| queued.iter().any(|queued| queued == *key))
                .cloned()
                .collect();
            if !reset && wanted.is_empty() {
                return Err(Said::no(if keys_owned.is_empty() {
                    "which order?"
                } else {
                    "Nothing of that is queued now."
                }));
            }
            Db::write_step_in(
                ctx,
                |ctx| ctx.conn,
                |ctx| -> Result<(), Failure> {
                    for key in &queued {
                        let rank = wanted.iter().position(|name| name == key);
                        if let Some(mut entry) = Entry::get(ctx.conn, key)? {
                            entry.placed = rank.and_then(|rank| u32::try_from(rank).ok());
                            entry.put(ctx.conn, key)?;
                        }
                    }
                    Ok(())
                },
            )
            .map_err(unsaved)?;
            Ok(wanted)
        });
        let wanted = match wanted {
            Ok(Ok(wanted)) => wanted,
            Ok(Err(said)) => return said,
            Err(why) => return Said::no(why.line),
        };
        View::write_in(lane, self.start.parts.state_dir, &self.start.close()).or_log("review view");
        if reset {
            return Said::new(true, "Queue back to the automatic order");
        }
        let named: Vec<String> = wanted.iter().map(|key| PrKey::shown_of(key)).collect();
        let mut answer = Said::new(
            true,
            format!("Queue reordered by you: {}", named.join(", ")),
        );
        let moved = moved
            .filter(|moved| wanted.iter().any(|key| key == moved))
            .and_then(|moved| moved.parse::<PrKey>().ok());
        if let Some(pr) = moved {
            answer.extra = self.now_in(lane, &pr, AskFor::First).extra;
        }
        answer
    }

    pub fn listed(&self, ctx: &Ctx) -> Vec<String> {
        Self::in_line(ctx, &Rules::read(self.start.parts.state_dir)).unwrap_or_default()
    }

    fn in_line(ctx: &Ctx, rules: &Rules) -> Result<Vec<String>, Failure> {
        let queued = ReviewPass::keys_in(ctx, "queued")?;
        let entries = Entry::all(ctx.conn)?
            .into_iter()
            .filter(|(key, _)| queued.contains(key))
            .collect();
        Ok(Entry::in_order(entries, rules, ctx.now))
    }

    fn set_at_once(state_dir: &StateDir, queue: &str, n: u64) -> Result<(), Error> {
        Ok(Settings::put(
            state_dir,
            &["auto_review", "at_once", queue],
            json!(n),
        )?)
    }

    pub fn at_once_in(&self, lane: &impl CtxLane, queue: &str, n: Option<u64>, ack: bool) -> Said {
        let Some(worker) = Rules::worker(queue) else {
            return Said::no(format!(
                "which queue? {}",
                QUEUES.map(|(name, _)| name).join(" or ")
            ));
        };
        let Some(n) = n.filter(|n| (1..=reviewrules::MOST).contains(n)) else {
            return Said::no(format!("workers are 1 to {}", reviewrules::MOST));
        };
        let state_dir = self.start.parts.state_dir;
        let now = Rules::at_once(state_dir, queue) as u64;
        if n > now && !ack {
            let title = format!("Add another {worker} worker?");
            let sub = format!("{n} reviews would run at the same time, each using your usage.");
            let past = n > reviewrules::ALWAYS_PAST;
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
                    "costs": costs, "least": reviewrules::COST_LEAST, "always": past, "past": reviewrules::ALWAYS_PAST,
                }}),
            };
        }
        if let Err(why) = Self::set_at_once(state_dir, queue, n) {
            return Said::no(why);
        }
        self.next_and_write_in(lane);
        Said::new(true, format!("{worker} workers: {n}"))
    }

    fn next_and_write_in(&self, lane: &impl CtxLane) {
        let close = self.start.close();
        self.start
            .next_in(lane)
            .and_then(|()| View::write_in(lane, self.start.parts.state_dir, &close))
            .or_log("next review pass");
    }

    fn question(&self, ctx: &Ctx, key: &str) -> Result<Value, Failure> {
        let state_dir = self.start.parts.state_dir;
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
        let add = (n as u64) < reviewrules::MOST;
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
        let at = clock::local_time(since);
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
