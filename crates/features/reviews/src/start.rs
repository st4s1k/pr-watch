use std::time::Instant;

#[cfg(test)]
use prw_core::config::Settings;
use prw_core::log::OrLog;
use prw_core::session::Kind;
use prw_core::table::Who;
use prw_pr::engine::Ctx;
use prw_pr::lane::{CtxLane, DirectCtx};
use prw_pr::picture::Picture;
use prw_sessions::launch::Started;
use prw_sessions::options::{Job, Pass};
use prw_sessions::record::Record;
use prw_store::keep;
use prw_store::pass::PassEvent;
#[cfg(test)]
use prw_store::prjob::PrWork;
use prw_types::clock;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;

use crate::act::Act;
use crate::closes::Close;
use crate::holds::Hold;
#[cfg(test)]
use crate::holds::Reason;
use crate::mine::PrivateReview;
use crate::parts::ReviewParts;
use crate::pass::ReviewPass;
use crate::queue::Entry;
use crate::readscope::{Marks, ReadScope};
#[cfg(test)]
use crate::reviewrules::Rules;
use crate::rules::pass::ByHand;
#[cfg(test)]
use crate::rules::start::RoundHoldsSnap;
use crate::rules::start::{Seen, StartRule};
use crate::session::SessionWords;
use crate::time::Day;
use crate::Error;

mod holds;
mod prelock;
mod queue;
mod resume;

#[cfg(test)]
use holds::RoundHolds;
use prelock::{PreLock, StartLock, UNSTARTED};
#[cfg(test)]
use queue::Due;
use queue::StartQueue;
use resume::StartResume;
#[cfg(test)]
use resume::CONTINUE_HELD;

pub const PRS: &str = "prs";
pub const MINE: &str = "mine";

pub const NOT_A_CHECKOUT: &str = "Your folder is not a git repo: `git show` and `git diff` fail there. \
Read the PR with `pr-watch read pr {repo} {number}`, the code with `pr-watch read code`; a file at the PR's head: `pr-watch read pr {repo} {number} file <path>`; a search there: `pr-watch read pr {repo} {number} grep <pattern>`. \
Another watched repo's full name is printed by `pr-watch read repo <repo>` (and is the first line of `pr-watch read log <repo>`): never guess it or search for it.";

pub const REVIEW_GATE: &str = "review-gate";

pub struct Start<'a> {
    pub(crate) parts: ReviewParts<'a>,
    unread: Vec<String>,
}

#[derive(Clone, Copy)]
struct StartTarget<'a> {
    pr_key: &'a PrKey,
    picture: &'a Picture,
    words: &'a str,
    pass: Pass,
    short: Option<&'static crate::short::Kind>,
    resuming: bool,
    by_hand: ByHand,
    now: i64,
    began: Instant,
}

struct InputWords<'a> {
    pr_key: &'a PrKey,
    picture: &'a Picture,
    gh_repo: &'a str,
    short: Option<&'a crate::short::Kind>,
    resuming: bool,
    by_hand: bool,
    pass_info: Option<&'a str>,
}

impl<'a> Start<'a> {
    pub fn of(parts: ReviewParts<'a>) -> Self {
        Self {
            parts,
            unread: Vec::new(),
        }
    }

    pub fn with_unread(mut self, unread: Vec<String>) -> Self {
        self.unread = unread;
        self
    }

    pub fn close(&self) -> Close<'a> {
        self.parts.close()
    }

    fn lock(&self) -> StartLock<'_> {
        StartLock::of(self)
    }

    fn resume_ctl(&self) -> StartResume<'_> {
        StartResume::of(self)
    }

    fn queue(&self) -> StartQueue<'_> {
        StartQueue::of(self)
    }

    pub fn queue_of(ctx: &Ctx, key: &str) -> &'static str {
        if ctx.shared_picture(key).is_ok_and(|picture| picture.mine) {
            MINE
        } else {
            PRS
        }
    }

    fn locked_head<'b>(pass_info: &'b str, fallback: &'b str) -> &'b str {
        pass_info
            .lines()
            .next()
            .and_then(|line| line.strip_prefix("head: "))
            .unwrap_or(fallback)
    }

    fn first_words(
        pr: &PrKey,
        gh_repo: &str,
        head: &str,
        by_hand: bool,
        news: &[String],
        pass_info: Option<&str>,
    ) -> String {
        let since = if news.is_empty() {
            String::new()
        } else {
            format!(
            " It is for what came since your review of {}: {} (a reply, a review or a resolved thread), not a duplicate. Read that, then end as usual, also when it asks for nothing.",
            &head[..head.len().min(7)],
            news.join(", ")
        )
        };
        let step = Self::pass_step(pr, head, by_hand, pass_info);
        let folder = Self::not_a_checkout(pr, gh_repo);
        match pass_info {
            Some(info) => format!("{step}{since}\n{info}\n{folder}"),
            None => format!("{step}{since} {folder}"),
        }
    }

    fn pass_step(pr: &PrKey, head: &str, by_hand: bool, pass_info: Option<&str>) -> String {
        let (repo, number) = (pr.repo(), pr.number());
        if let Some(info) = pass_info {
            let locked = Self::locked_head(info, head);
            return format!(
                "PR Watch already claimed and locked this PR (step 1 is done). Start at step 2 with `pr-watch review heartbeat {repo} {number} --step 2` and finish with `pr-watch review end-pass {repo} {number} --head {locked}`."
            );
        }
        let full = if by_hand { " --full" } else { "" };
        format!(
            "The PR is at head {head}. Run a new pass: `pr-watch review start-pass {repo} {number}{full}`."
        )
    }

    fn resumed_words(pr: &PrKey, head: &str, by_hand: bool, pass_info: Option<&str>) -> String {
        let go_on = prw_sessions::record::GO_ON;
        let step = Self::pass_step(pr, head, by_hand, pass_info);
        match pass_info {
            Some(info) => format!("{go_on}\n{step}\n{info}"),
            None => format!("{go_on}\n{step}"),
        }
    }

    pub fn not_a_checkout(pr: &PrKey, gh_repo: &str) -> String {
        NOT_A_CHECKOUT
            .replace("{gh_repo}", gh_repo)
            .replace("{repo}", pr.repo())
            .replace("{number}", &pr.number().to_string())
    }

    #[cfg(test)]
    pub fn holds_for(
        &self,
        ctx: &mut Ctx,
        rules: &Rules,
        entry: &Entry,
    ) -> Result<Vec<Hold>, Failure> {
        Ok(RoundHolds::of_in(self, &DirectCtx::on(ctx), rules)?.for_entry(rules, entry))
    }

    pub fn running(ctx: &Ctx) -> Result<Vec<String>, Failure> {
        ReviewPass::keys_in(ctx, "running")
    }

    pub fn running_in(ctx: &Ctx, queue: &str) -> Result<Vec<String>, Failure> {
        Ok(Self::running(ctx)?
            .into_iter()
            .filter(|key| Self::queue_of(ctx, key) == queue)
            .collect())
    }

    fn seen(
        ctx: &Ctx,
        key: &str,
        picture: &Picture,
        by_hand: ByHand,
        short: bool,
    ) -> Result<Seen, Failure> {
        if short {
            return Ok(Seen::Short);
        }
        if !picture.mine {
            let ended = ReviewPass::of(key)
                .ended_head(ctx)?
                .is_some_and(|head| !head.is_empty());
            return Ok(Seen::Others {
                ended,
                by_hand: by_hand != ByHand::No,
            });
        }
        let marks = Marks::of(ctx.conn, key)?;
        Ok(Seen::Mine(ReadScope::of(picture, &marks, by_hand)))
    }

    fn by_hand_of(ctx: &Ctx, key: &str) -> Result<ByHand, Failure> {
        Ok(Entry::get(ctx.conn, key)?.map_or(ByHand::No, |entry| entry.by_hand()))
    }

    fn next_pass(
        ctx: &Ctx,
        key: &str,
        picture: &Picture,
        by_hand: ByHand,
        short: bool,
    ) -> Result<Pass, Failure> {
        Self::seen(ctx, key, picture, by_hand, short).map(StartRule::seen_pass)
    }

    fn ready(&self, repo: &str, pass: Pass) -> Result<(), Error> {
        Job {
            kind: Kind::Review,
            repo,
            pass,
            ..Job::default()
        }
        .ready(self.parts.state_dir)
        .map_err(prw_sessions::Error::from)?;
        Ok(())
    }

    pub(crate) fn ready_by_hand_in(&self, lane: &impl CtxLane, pr: &PrKey) -> Result<(), Error> {
        let key = pr.to_string();
        let pass = lane.read(|ctx| {
            let picture = ctx.picture(&key)?;
            let short = crate::short::Kind::of(ctx.conn, &key).is_some();
            let by_hand = Self::by_hand_of(ctx, &key)?;
            Self::next_pass(ctx, &key, &picture, by_hand, short)
        })??;
        self.ready(pr.repo(), pass)
    }

    pub fn begin(&self, ctx: &mut Ctx, key: &str) -> Result<Option<String>, Error> {
        self.begin_as_in(&DirectCtx::on(ctx), key, false)
    }

    pub(crate) fn begin_in(&self, lane: &impl CtxLane, key: &str) -> Result<Option<String>, Error> {
        self.begin_as_in(lane, key, false)
    }

    pub(crate) fn begin_resuming_in(
        &self,
        lane: &impl CtxLane,
        key: &str,
    ) -> Result<Option<String>, Error> {
        self.begin_as_in(lane, key, true)
    }

    fn begin_as_in(
        &self,
        lane: &impl CtxLane,
        key: &str,
        resuming: bool,
    ) -> Result<Option<String>, Error> {
        let state_dir = self.parts.state_dir;
        let pr_key = key.parse::<PrKey>()?;
        let repo = pr_key.repo();
        let (now, began, picture, by_hand, short, by_itself, pass) = lane.read(|ctx| {
            let (now, began) = (ctx.now, clock::begin());
            let picture = ctx.picture(key)?;
            let by_hand = match Self::by_hand_of(ctx, key)? {
                ByHand::No if resuming => ByHand::First,
                asked @ (ByHand::No | ByHand::First | ByHand::Whole) => asked,
            };
            let short = crate::short::Kind::of(ctx.conn, key).map(|(kind, _)| kind);
            let by_itself = by_hand != ByHand::No || short.is_some() || Act::by_itself(ctx, key);
            let pass = Self::next_pass(ctx, key, &picture, by_hand, short.is_some())?;
            Ok::<_, Error>((now, began, picture, by_hand, short, by_itself, pass))
        })??;
        if !by_itself {
            let key_s = key.to_string();
            lane.write(move |ctx| Self::drop_pass(ctx, &key_s))??;
            return Ok(None);
        }
        let gh_repo = crate::checkspass::ChecksPass::gh_repo(state_dir, repo);
        self.ready(repo, pass)?;
        let (pre_locked, pass_info) = if StartLock::locks_its_pr(&picture, short) {
            match self
                .lock()
                .pre_lock_in(lane, &pr_key, pass, resuming, by_hand != ByHand::No)?
            {
                PreLock::None => (None, None),
                PreLock::Blocked => return Ok(None),
                PreLock::Locked {
                    repo,
                    session_id,
                    info,
                } => (Some((repo, session_id)), Some(info)),
            }
        } else {
            (None, None)
        };
        let read = lane.read(|ctx| {
            Self::input_words(
                ctx,
                key,
                &InputWords {
                    pr_key: &pr_key,
                    picture: &picture,
                    gh_repo: &gh_repo,
                    short,
                    resuming,
                    by_hand: by_hand != ByHand::No,
                    pass_info: pass_info.as_deref(),
                },
            )
        });
        let words = match read.map_err(Error::from).flatten() {
            Ok(words) => words,
            Err(why) => {
                self.lock().undo_pre_lock_in(
                    lane,
                    &pr_key,
                    pre_locked.as_ref(),
                    picture.head_str(),
                );
                return Err(why);
            }
        };
        self.finish_start_in(
            lane,
            &StartTarget {
                pr_key: &pr_key,
                picture: &picture,
                words: &words,
                pass,
                short,
                resuming,
                by_hand,
                now,
                began,
            },
            pre_locked,
        )
    }

    fn finish_start_in(
        &self,
        lane: &impl CtxLane,
        target: &StartTarget<'_>,
        pre_locked: Option<(Repo, String)>,
    ) -> Result<Option<String>, Error> {
        let &StartTarget {
            pr_key,
            picture,
            words,
            pass,
            short,
            resuming,
            by_hand,
            now,
            began,
        } = target;
        let key = pr_key.to_string();
        let number = pr_key.number().to_string();
        let job = Job {
            kind: Kind::Review,
            repo: pr_key.repo(),
            pr: &number,
            ticket: picture
                .ticket
                .as_ref()
                .filter(|_| picture.mine)
                .map_or("", prw_types::TicketKey::as_str),
            folder: None,
            input: words,
            short: short.is_some(),
            pass,
            model: None,
        };
        match self.launch_session_in(
            lane,
            &key,
            &job,
            resuming || picture.mine,
            by_hand != ByHand::No,
        ) {
            Ok(Started::Started(id)) => {
                let (key_s, id_c, mine) = (key, id.clone(), picture.mine);
                let session_pre = pre_locked.map(|(_, s)| s);
                lane.write(move |ctx| -> Result<(), Error> {
                    if let Some(session_id) = session_pre {
                        if session_id != id_c.as_str() {
                            SessionWords::rebind_start(
                                ctx.conn,
                                &key_s,
                                &session_id,
                                id_c.as_str(),
                            )?;
                        }
                    }
                    ctx.catch_up_from(now, began);
                    Self::record_started(ctx, &key_s, &id_c, mine, by_hand, short)
                })??;
                Ok(Some(id.to_string()))
            }
            Ok(Started::Has(id)) => {
                if let Some((repo_cfg, session_id)) = &pre_locked {
                    self.lock()
                        .cancel_pre_lock_in(lane, repo_cfg, pr_key, session_id);
                }
                prw_core::log::action(&format!(
                    "{key}: the review did not start: {id} holds {key}"
                ));
                Ok(None)
            }
            Err(why) => {
                self.lock()
                    .undo_pre_lock_in(lane, pr_key, pre_locked.as_ref(), picture.head_str());
                Err(why)
            }
        }
    }

    fn drop_pass(ctx: &mut Ctx, key: &str) -> Result<(), Error> {
        Act::drop_queued(ctx, key)?;
        prw_core::log::action(&format!(
            "{key} is not reviewed by itself: its pass is dropped"
        ));
        Ok(())
    }

    fn input_words(ctx: &Ctx, key: &str, input: &InputWords<'_>) -> Result<String, Error> {
        let pr_key = input.pr_key;
        let picture = input.picture;
        if input.resuming {
            let locks = StartLock::locks_its_pr(picture, input.short);
            return Ok(if locks {
                Self::resumed_words(pr_key, picture.head_str(), input.by_hand, input.pass_info)
            } else {
                prw_sessions::record::GO_ON.to_string()
            });
        }
        if let Some(kind) = input.short {
            let number = pr_key.number().to_string();
            return Ok((kind.words)(pr_key.repo(), &number));
        }
        if picture.mine {
            return Ok(PrivateReview::first_words(pr_key, input.gh_repo));
        }
        let news = ReviewPass::of(key)
            .news(ctx)?
            .map(|since| picture.told_since(&picture.counted_from(since)).names())
            .unwrap_or_default();
        Ok(Self::first_words(
            pr_key,
            input.gh_repo,
            picture.head_str(),
            input.by_hand,
            &news,
            input.pass_info,
        ))
    }

    fn launch_session_in(
        &self,
        lane: &impl CtxLane,
        key: &str,
        job: &Job<'_>,
        resuming: bool,
        by_hand: bool,
    ) -> Result<Started, Error> {
        let launcher = self.parts.launcher();
        let launcher = if by_hand {
            launcher.by_hand()
        } else {
            launcher
        };
        let go = || {
            if resuming {
                launcher.start_resuming(job)
            } else {
                launcher.start(job)
            }
        };
        let mut started = go()?;
        if let Started::Has(older) = &started {
            if self.close().replace_in(lane, key, older.as_str())? {
                started = go()?;
            }
        }
        Ok(started)
    }

    fn record_started(
        ctx: &mut Ctx,
        key: &str,
        id: &prw_types::SessionId,
        mine: bool,
        by_hand: ByHand,
        short: Option<&crate::short::Kind>,
    ) -> Result<(), Error> {
        if mine {
            if let Err(why) = PrivateReview::take_for_review(ctx, key) {
                prw_core::log::action(&format!(
                    "{key}: not moved In review at the start: {}",
                    why.line
                ));
            }
        }
        let pass = ReviewPass::of(key);
        pass.advance(ctx, PassEvent::Start, Who::App)
            .and_then(|_| pass.started(ctx, id.as_str(), by_hand))
            .and_then(|()| Entry::del(ctx.conn, key))
            .and_then(|()| Hold::clear(ctx.conn, key))
            .and_then(|()| Day::count_start(ctx.conn, ctx.now))?;
        keep::Keep::on(ctx.conn)
            .note_del(crate::press::REVIEW_STOPPED, key)
            .or_log("review stopped note");
        keep::Keep::on(ctx.conn)
            .note_del(UNSTARTED, key)
            .or_log("review unstarted note");
        keep::Keep::on(ctx.conn)
            .note_del(REVIEW_GATE, key)
            .or_log("review gate note");
        if let Some(kind) = short {
            Record::relabel(ctx.conn, id, kind.session)?;
        }
        Ok(())
    }

    pub fn resume(&self, ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        self.resume_in(&DirectCtx::on(ctx), key, None)
    }

    pub(crate) fn resume_in(
        &self,
        lane: &impl CtxLane,
        key: &str,
        version: Option<i64>,
    ) -> Result<(), Failure> {
        self.resume_ctl().resume_in(lane, key, version)
    }

    #[cfg(test)]
    fn go_on(&self, ctx: &mut Ctx, key: &str) {
        self.resume_ctl().go_on(ctx, key);
    }

    pub(crate) fn escape_in(&self, lane: &impl CtxLane, key: &str) {
        self.resume_ctl().escape_in(lane, key);
    }

    #[cfg(test)]
    pub(crate) fn send_held(&self, ctx: &mut Ctx) {
        self.send_held_in(&DirectCtx::on(ctx));
    }

    pub(crate) fn send_held_in(&self, lane: &impl CtxLane) {
        self.resume_ctl().send_held_in(lane);
    }

    pub fn next(&self, ctx: &mut Ctx) -> Result<(), Failure> {
        self.next_in(&DirectCtx::on(ctx))
    }

    pub fn next_in(&self, lane: &impl CtxLane) -> Result<(), Failure> {
        self.queue().next_in(lane)
    }

    #[cfg(test)]
    fn plan(
        &self,
        ctx: &mut Ctx,
    ) -> Result<(std::collections::HashMap<&'static str, usize>, Vec<Due>), Failure> {
        let lane = DirectCtx::on(ctx);
        let rules = Rules::read(self.parts.state_dir);
        let queue = self.queue();
        let round_holds = queue.round_holds_if_due_in(&lane, &rules)?;
        queue.plan_with_in(&lane, &rules, round_holds)
    }

    pub(crate) fn next_due_in(
        &self,
        lane: &impl CtxLane,
        queue: &str,
    ) -> Result<Option<String>, Failure> {
        self.queue().next_due_in(lane, queue)
    }

    pub(crate) fn start_one(&self, ctx: &mut Ctx, key: &str, resuming: bool) -> bool {
        self.start_one_in(&DirectCtx::on(ctx), key, resuming)
    }

    pub(crate) fn start_one_in(&self, lane: &impl CtxLane, key: &str, resuming: bool) -> bool {
        self.queue().start_one_in(lane, key, resuming)
    }
}

#[cfg(test)]
#[path = "tests/start.rs"]
mod tests;
