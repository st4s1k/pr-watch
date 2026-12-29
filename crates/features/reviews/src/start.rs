use std::time::Instant;

use prw_core::config::Settings;
use prw_core::log::{self, OrLog};
use prw_errors::Report;
use prw_store::keep;
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;

use prw_core::session::Kind;
use prw_core::table::Who;
use prw_pr::engine::{Ctx, PrGate};
use prw_pr::lane::{CtxLane, DirectCtx};
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_sessions::lane::OfCtx;
use prw_sessions::launch::Started;
use prw_sessions::options::{Job, Pass};
use prw_sessions::record::Record;
use prw_sessions::sender::{Sender, Sent};
use prw_store::pass::PassEvent;
use prw_store::prjob::{Enqueued, PrWork};
use prw_types::clock;
use prw_types::failure::{refused, usage, Failure};
use prw_types::{CommitSha, SessionId};

use crate::act::Act;
use crate::claim::Claim;
use crate::closes::{Close, Workers};
use crate::holds::{Hold, Reason};
use crate::mine::PrivateReview;
use crate::parts::ReviewParts;
use crate::pass::ReviewPass;
use crate::plan::PlanLimit;
use crate::queue::Entry;
use crate::readscope::{Marks, ReadScope};
use crate::reviewrules::Rules;
use crate::rules::pass::ByHand;
use crate::rules::start::{RoundHoldsSnap, Seen, StartRule};
use crate::session::SessionWords;
use crate::startfault::StartFault;
use crate::time::Day;
use crate::Error;

pub const PRS: &str = "prs";
pub const MINE: &str = "mine";

pub const NOT_A_CHECKOUT: &str = "Your folder is not a git repo: `git show` and `git diff` fail there. \
Read the PR with `pr-watch read pr {repo} {number}`, the code with `pr-watch read code`; a file at the PR's head: `pr-watch read pr {repo} {number} file <path>`; a search there: `pr-watch read pr {repo} {number} grep <pattern>`. \
Another watched repo's full name is printed by `pr-watch read repo <repo>` (and is the first line of `pr-watch read log <repo>`): never guess it or search for it.";

const CONTINUE_HELD: &str = "continue-held";
const GO_ON: &str = "continue";
const UNSTARTED: &str = "review-unstarted";
pub const REVIEW_GATE: &str = "review-gate";

pub struct Start<'a> {
    pub(crate) parts: ReviewParts<'a>,
    unread: Vec<String>,
}

struct Due {
    key: String,
    resuming: bool,
    has: bool,
    counted: bool,
}

enum PreLock {
    None,
    Blocked,
    Locked {
        repo: Repo,
        session_id: String,
        info: String,
    },
}

struct RoundHolds {
    now: i64,
    plan_reset: Option<i64>,
    agy_reset: Option<i64>,
    usage_held: Option<(i64, String)>,
    day_started: Option<u32>,
    other_ready: bool,
}

struct UsageOfCtx<'l, L: CtxLane>(&'l L);

#[derive(Clone, Copy)]
struct OtherCheck<'a> {
    settings: &'a Settings,
    cli: prw_core::cli::Cli,
    now: i64,
    passes: &'a [prw_usage::Pass],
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

impl<L: CtxLane> prw_usage::lane::UsageLane for UsageOfCtx<'_, L> {
    fn read<T>(&self, job: impl FnOnce(&prw_store::store::Db) -> T) -> Result<T, Failure> {
        self.0.read(|ctx| job(ctx.conn))
    }

    fn write<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut prw_store::store::Db) -> T + Send + 'static,
    ) -> Result<T, Failure> {
        self.0.write(move |ctx| job(ctx.conn))
    }
}

impl RoundHolds {
    fn pool_free_in(
        start: &Start<'_>,
        lane: &impl CtxLane,
        cli: prw_core::cli::Cli,
        model: &str,
        now: i64,
        passes: &[prw_usage::Pass],
    ) -> Result<bool, Failure> {
        if lane
            .read(|ctx| PlanLimit::until_for(ctx.conn, cli, model, now))??
            .is_some()
        {
            return Ok(false);
        }
        let source = prw_usage::agy::SourceId::of_model(cli, model);
        let usage = UsageOfCtx(lane);
        if prw_usage::hold::Hold::new(
            start.parts.state_dir,
            start.parts.claude,
            start.parts.notifier,
            &prw_errors::ErrorLog,
        )
        .with_agy(&prw_usage::answer::RealAgyUsage)
        .peek_for_in(&usage, source, "review", now, passes)?
        .is_some()
        {
            return Ok(false);
        }
        if !cli.provider().info().has_local_usage_hold()
            && prw_sessions::handover::Handover::agy_out_until(start.parts.state_dir, model, now)
                .is_some()
        {
            return Ok(false);
        }
        Ok(true)
    }

    fn alternate_pool_ready_in(
        start: &Start<'_>,
        lane: &impl CtxLane,
        cli: prw_core::cli::Cli,
        current_model: &str,
        now: i64,
        passes: &[prw_usage::Pass],
    ) -> Result<bool, Failure> {
        let provider = cli.provider();
        let current_pool = provider.usage_pool(current_model);
        for &pool in provider.usage_pools() {
            if pool == current_pool {
                continue;
            }
            let Some(alt) = provider.pool_fallback_model(start.parts.state_dir, "full", pool)
            else {
                continue;
            };
            if Self::pool_free_in(start, lane, cli, &alt.name, now, passes)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn of_in(start: &Start<'_>, lane: &impl CtxLane, rules: &Rules) -> Result<Self, Failure> {
        let state_dir = start.parts.state_dir;
        let settings = Settings::of(state_dir);
        let pick = prw_core::cli::pick::Pick::for_state(state_dir, &settings, Kind::Review);
        let cli = pick.cli;
        let model = if pick.model.is_empty() {
            let saved = settings.model_of(cli, "full").name;
            if saved.is_empty() {
                cli.provider().info().default_for("full").model.to_string()
            } else {
                saved
            }
        } else {
            pick.model
        };
        let (now, passes, refused, plan_reset) = lane.read(|ctx| {
            let now = ctx.now;
            let passes = prw_sessions::usage::SessionUsage::passes(ctx.conn)?;
            let refused = prw_sessions::planhold::PlanHold::refused(ctx.conn, cli)?;
            let plan_reset = PlanLimit::until_for(ctx.conn, cli, &model, now)?;
            Ok::<_, Failure>((now, passes, refused, plan_reset))
        })??;
        let plan_reset = plan_reset.or_else(|| refused.as_ref().map(|_| now + 3600));
        let local_usage = cli.provider().info().has_local_usage_hold();
        let agy_reset = if plan_reset.is_none() && !local_usage {
            prw_sessions::handover::Handover::agy_out_until(state_dir, &model, now)
        } else {
            None
        };
        let source = prw_usage::agy::SourceId::of_model(cli, &model);
        let usage = UsageOfCtx(lane);
        let usage_held = prw_usage::hold::Hold::new(
            state_dir,
            start.parts.claude,
            start.parts.notifier,
            &prw_errors::ErrorLog,
        )
        .with_agy(&prw_usage::answer::RealAgyUsage)
        .check_for_in(&usage, source, "review", now, &passes)?
        .map(|held| (held.until, held.limit.into()));
        let needs_other = refused.is_some()
            || plan_reset.is_some()
            || agy_reset.is_some()
            || usage_held.is_some();
        let other_ready = if needs_other && prw_core::cli::Cli::usage_fallback(&settings) {
            let same_cli_pool = refused.is_none()
                && Self::alternate_pool_ready_in(start, lane, cli, &model, now, &passes)?;
            if same_cli_pool {
                true
            } else {
                Self::other_ready_in(
                    start,
                    lane,
                    &OtherCheck {
                        settings: &settings,
                        cli,
                        now,
                        passes: &passes,
                    },
                )?
            }
        } else {
            false
        };
        let day_started = if rules.max_per_day.is_some() {
            Some(lane.read(|ctx| Day::started(ctx.conn, now))??)
        } else {
            None
        };
        Ok(Self {
            now,
            plan_reset,
            agy_reset,
            usage_held,
            day_started,
            other_ready,
        })
    }

    #[cfg(test)]
    fn other_ready(
        start: &Start<'_>,
        ctx: &mut Ctx,
        settings: &Settings,
        cli: prw_core::cli::Cli,
        passes: &[prw_usage::Pass],
    ) -> Result<bool, Failure> {
        let now = ctx.now;
        Self::other_ready_in(
            start,
            &DirectCtx::on(ctx),
            &OtherCheck {
                settings,
                cli,
                now,
                passes,
            },
        )
    }

    fn other_ready_in(
        start: &Start<'_>,
        lane: &impl CtxLane,
        check: &OtherCheck<'_>,
    ) -> Result<bool, Failure> {
        let &OtherCheck {
            settings,
            cli,
            now,
            passes,
        } = check;
        if !prw_core::cli::Cli::usage_fallback(settings) {
            return Ok(false);
        }
        let other = cli.other();
        if !prw_core::cli::providers::Providers::new(start.parts.state_dir)
            .standing_for(other)
            .is_in()
        {
            return Ok(false);
        }
        if lane
            .read(|ctx| prw_sessions::planhold::PlanHold::refused(ctx.conn, other))??
            .is_some()
        {
            return Ok(false);
        }
        let saved = settings.model_of(other, "full").name;
        let other_model = if saved.is_empty() {
            other
                .provider()
                .info()
                .default_for("full")
                .model
                .to_string()
        } else {
            saved
        };
        if Self::pool_free_in(start, lane, other, &other_model, now, passes)? {
            return Ok(true);
        }
        Self::alternate_pool_ready_in(start, lane, other, &other_model, now, passes)
    }

    fn for_entry(&self, rules: &Rules, entry: &Entry) -> Vec<Hold> {
        StartRule::holds_for_entry(
            &RoundHoldsSnap {
                now: self.now,
                plan_reset: self.plan_reset,
                agy_reset: self.agy_reset,
                usage_held: self.usage_held.clone(),
                day_started: self.day_started,
                other_ready: self.other_ready,
            },
            rules,
            entry,
        )
    }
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
        let (pre_locked, pass_info) = if Self::locks_its_pr(&picture, short) {
            match self.pre_lock_in(lane, &pr_key, pass, resuming, by_hand != ByHand::No)? {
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
                self.undo_pre_lock_in(lane, &pr_key, pre_locked.as_ref(), picture.head_str());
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
                    self.cancel_pre_lock_in(lane, repo_cfg, pr_key, session_id);
                }
                prw_core::log::action(&format!(
                    "{key}: the review did not start: {id} holds {key}"
                ));
                Ok(None)
            }
            Err(why) => {
                self.undo_pre_lock_in(lane, pr_key, pre_locked.as_ref(), picture.head_str());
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

    fn pre_lock_in(
        &self,
        lane: &impl CtxLane,
        pr_key: &PrKey,
        pass: Pass,
        resuming: bool,
        by_hand: bool,
    ) -> Result<PreLock, Error> {
        let Some(host) = self.parts.host else {
            return Ok(PreLock::None);
        };
        let key = pr_key.to_string();
        if lane.read(|ctx| Self::unstarted_at_head(ctx, &key))?? {
            return Ok(PreLock::None);
        }
        let repo = pr_key.repo();
        let Some(repo_cfg) = pr_key.repo_name().and_then(|name| {
            Settings::of(self.parts.state_dir).repo_with_login(&name, self.parts.account())
        }) else {
            return Ok(PreLock::None);
        };
        prw_sessions::end::End::of(
            self.parts.state_dir,
            self.parts.sessions,
            self.parts.programs,
        )
        .reap_in(&OfCtx(lane))
        .map_err(refused)?;
        let holding = lane.read(|ctx| Close::holding(ctx, &key))??;
        for older in holding {
            if !self.close().replace_in(lane, &key, older.id.as_str())? {
                prw_core::log::action(&format!(
                    "{key}: the review did not start: {} holds {key}",
                    older.id
                ));
                return Ok(PreLock::Blocked);
            }
        }
        let number = pr_key.number().to_string();
        let base_id = Job {
            kind: Kind::Review,
            repo,
            pr: &number,
            ticket: "",
            folder: None,
            input: "",
            short: false,
            pass,
            model: None,
        }
        .name();
        let session_id = lane.read(|ctx| {
            Record::next_id(ctx.conn, &base_id, &key, Kind::Review, resuming).map_err(refused)
        })??;
        let next = session_id.clone();
        lane.write(move |ctx| -> Result<(), Failure> {
            let older = Claim::held(ctx.conn, &key, ctx.now)?.filter(|one| one.session != next);
            if let Some(older) = older {
                older.release_if_ended(ctx, &key)?;
            }
            Ok(())
        })??;
        let close = self.close();
        let info = self.parts.session_words(host, &close).start_pass_in(
            lane,
            &repo_cfg,
            pr_key,
            &session_id,
            by_hand,
        )?;
        Ok(PreLock::Locked {
            repo: repo_cfg,
            session_id,
            info,
        })
    }

    fn locks_its_pr(picture: &Picture, short: Option<&crate::short::Kind>) -> bool {
        !picture.mine && short.is_none()
    }

    fn unstarted_at_head(ctx: &Ctx, key: &str) -> Result<bool, Failure> {
        let Some(head) = keep::Keep::on(ctx.conn).note_get(UNSTARTED, key)? else {
            return Ok(false);
        };
        Ok(head == ctx.picture(key)?.head_str())
    }

    fn note_unstarted_in(lane: &impl CtxLane, key: &str, head: &str) {
        let (key_s, head_s) = (key.to_string(), head.to_string());
        lane.write(move |ctx| {
            keep::Keep::on(ctx.conn)
                .note_put(UNSTARTED, &key_s, &head_s)
                .or_log("review unstarted note");
        })
        .or_log("review unstarted note");
    }

    fn input_words(ctx: &Ctx, key: &str, input: &InputWords<'_>) -> Result<String, Error> {
        let pr_key = input.pr_key;
        let picture = input.picture;
        if input.resuming {
            let locks = Self::locks_its_pr(picture, input.short);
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

    fn undo_pre_lock_in(
        &self,
        lane: &impl CtxLane,
        pr: &PrKey,
        pre_locked: Option<&(Repo, String)>,
        head: &str,
    ) {
        let Some((repo, session)) = pre_locked else {
            return;
        };
        if self.cancel_pre_lock_in(lane, repo, pr, session) {
            Self::note_unstarted_in(lane, &pr.to_string(), head);
        }
    }

    fn cancel_pre_lock_in(
        &self,
        lane: &impl CtxLane,
        repo: &Repo,
        pr: &PrKey,
        session: &str,
    ) -> bool {
        let Some(host) = self.parts.host else {
            return false;
        };
        let key = pr.to_string();
        match lane.read(|ctx| Close::holding(ctx, &key)).flatten() {
            Ok(holding) if holding.iter().any(|held| held.id.as_str() == session) => return false,
            Ok(_) => {}
            Err(why) => {
                log::action(&format!(
                    "{key}: the pre-start lock stays: its sessions could not be read: {why}"
                ));
                return false;
            }
        }
        let close = self.close();
        self.parts
            .session_words(host, &close)
            .cancel_start_in(lane, repo, pr, session);
        true
    }

    fn waits_for_network(&self, ctx: &Ctx, key: &str) -> bool {
        let repo = key.rsplit_once('#').map_or(key, |(repo, _)| repo);
        self.unread.iter().any(|name| name == repo)
            && Hold::kept(ctx.conn, key)
                .unwrap_or_default()
                .iter()
                .any(|hold| hold.reason == Reason::Network)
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
    fn go_on(&self, ctx: &mut Ctx, key: &str) {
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
        match Sender::new(self.parts.state_dir, self.parts.sessions).to_host(&host, GO_ON) {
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

    pub(crate) fn escape_in(&self, lane: &impl CtxLane, key: &str) {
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

    #[cfg(test)]
    pub(crate) fn send_held(&self, ctx: &mut Ctx) {
        self.send_held_in(&DirectCtx::on(ctx));
    }

    pub(crate) fn send_held_in(&self, lane: &impl CtxLane) {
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
        let sender = Sender::new(self.parts.state_dir, self.parts.sessions);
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

    pub fn next(&self, ctx: &mut Ctx) -> Result<(), Failure> {
        self.next_in(&DirectCtx::on(ctx))
    }

    pub fn next_in(&self, lane: &impl CtxLane) -> Result<(), Failure> {
        self.send_held_in(lane);
        let rules = Rules::read(self.parts.state_dir);
        let round_holds = self.round_holds_if_due_in(lane, &rules)?;
        let span = tracing::info_span!(target: "spans", "queue.step", ok = tracing::field::Empty)
            .entered();
        let planned = self.plan_with_in(lane, &rules, round_holds);
        span.record("ok", planned.is_ok());
        drop(span);
        let (mut free, due) = planned?;
        for step in due {
            self.start_due_in(lane, &mut free, step);
        }
        Ok(())
    }

    fn round_holds_if_due_in(
        &self,
        lane: &impl CtxLane,
        rules: &Rules,
    ) -> Result<Option<RoundHolds>, Failure> {
        let any_eligible = lane.read(|ctx| {
            let queued = ReviewPass::free_in(ctx, "queued")?;
            Ok::<_, Failure>(
                Entry::all(ctx.conn)?
                    .into_iter()
                    .any(|(key, entry)| queued.contains(&key) && entry.may_start(rules.background)),
            )
        })??;
        if any_eligible {
            Ok(Some(RoundHolds::of_in(self, lane, rules)?))
        } else {
            Ok(None)
        }
    }

    #[cfg(test)]
    fn plan(
        &self,
        ctx: &mut Ctx,
    ) -> Result<(std::collections::HashMap<&'static str, usize>, Vec<Due>), Failure> {
        let lane = DirectCtx::on(ctx);
        let rules = Rules::read(self.parts.state_dir);
        let round_holds = self.round_holds_if_due_in(&lane, &rules)?;
        self.plan_with_in(&lane, &rules, round_holds)
    }

    fn plan_with_in(
        &self,
        lane: &impl CtxLane,
        rules: &Rules,
        mut round_holds: Option<RoundHolds>,
    ) -> Result<(std::collections::HashMap<&'static str, usize>, Vec<Due>), Failure> {
        let close = self.close();
        let mut workers = close.workers_in_lane(lane)?;
        let (mut free, paused_due) = lane.read(|ctx| {
            let running = ctx.reg.running();
            for key in ReviewPass::keys_in(ctx, "queued")? {
                if running.contains(&key) {
                    workers.add(key);
                }
            }
            let mut free = std::collections::HashMap::new();
            for queue in [PRS, MINE] {
                let busy = workers
                    .prs
                    .iter()
                    .filter(|key| Self::queue_of(ctx, key) == queue)
                    .count();
                free.insert(
                    queue,
                    Rules::at_once(self.parts.state_dir, queue).saturating_sub(busy),
                );
            }
            let mut paused_due = Vec::new();
            for key in ReviewPass::free_in(ctx, "paused")? {
                if self.waits_for_network(ctx, &key) || !Act::pr_reads(ctx, &key) {
                    continue;
                }
                let queue = Self::queue_of(ctx, &key);
                if free.get(queue).copied().unwrap_or(0) > 0
                    && ReviewPass::of(&key).resumes_next(ctx, rules.background)?
                {
                    paused_due.push((key, queue));
                }
            }
            Ok::<_, Failure>((free, paused_due))
        })??;
        for (key, queue) in paused_due {
            let workers = free.entry(queue).or_default();
            if *workers > 0 {
                self.resume_in(lane, &key, None)?;
                *workers -= 1;
            }
        }
        self.due_entries_in(lane, rules, &workers, &mut round_holds)
            .map(|due| (free, due))
    }

    pub(crate) fn next_due_in(
        &self,
        lane: &impl CtxLane,
        queue: &str,
    ) -> Result<Option<String>, Failure> {
        let rules = Rules::read(self.parts.state_dir);
        let workers = self.close().workers_in_lane(lane)?;
        let due = self.due_entries_in(lane, &rules, &workers, &mut None)?;
        lane.read(|ctx| {
            for Due { key, .. } in due {
                if Self::queue_of(ctx, &key) == queue
                    && ReviewPass::of(&key).can_start(ctx, rules.background)?
                {
                    return Ok(Some(key));
                }
            }
            Ok(None)
        })?
    }

    fn due_entries_in(
        &self,
        lane: &impl CtxLane,
        rules: &Rules,
        workers: &Workers,
        round_holds: &mut Option<RoundHolds>,
    ) -> Result<Vec<Due>, Failure> {
        let (ordered, entries, heads) = lane.read(|ctx| {
            let queued = ReviewPass::free_in(ctx, "queued")?;
            let entries: Vec<_> = Entry::all(ctx.conn)?
                .into_iter()
                .filter(|(key, _)| queued.contains(key) && Act::pr_reads(ctx, key))
                .collect();
            let ordered = Entry::in_order(entries.clone(), rules, ctx.now);
            let heads: std::collections::HashMap<String, CommitSha> = ordered
                .iter()
                .filter_map(|key| {
                    let head = ctx.shared_picture(key).ok()?.head.clone()?;
                    Some((key.clone(), head))
                })
                .collect();
            Ok::<_, Failure>((ordered, entries, heads))
        })??;
        let mut held_updates = Vec::new();
        let mut due = Vec::new();
        for key in ordered {
            let Some((_, entry)) = entries.iter().find(|(name, _)| *name == key) else {
                continue;
            };
            if !entry.may_start(rules.background) {
                continue;
            }
            let cached = match round_holds {
                Some(cached) => cached,
                None => round_holds.insert(RoundHolds::of_in(self, lane, rules)?),
            };
            let holds = cached.for_entry(rules, entry);
            let empty = holds.is_empty();
            held_updates.push((key.clone(), holds));
            if !empty {
                continue;
            }
            let resuming = heads
                .get(&key)
                .is_some_and(|head| StartRule::is_resuming(&entry.resume_head, head));
            due.push(Due {
                has: workers.read.contains(&key),
                counted: workers.prs.contains(&key),
                key,
                resuming,
            });
        }
        if !held_updates.is_empty() {
            lane.write(move |ctx| {
                for (key, holds) in held_updates {
                    let usage_hold = holds
                        .iter()
                        .find(|hold| hold.reason == Reason::Usage)
                        .cloned();
                    Hold::put(ctx.conn, &key, holds)?;
                    Self::sync_gate(ctx, &key, usage_hold.as_ref())?;
                }
                Ok::<_, Failure>(())
            })??;
        }
        Ok(due)
    }

    fn sync_gate(ctx: &mut Ctx, key: &str, usage_hold: Option<&Hold>) -> Result<(), Failure> {
        let mine = ctx.shared_picture(key).is_ok_and(|picture| picture.mine);
        if let Some(hold) = usage_hold {
            let limit = hold.limit.as_deref().unwrap_or("usage gate");
            let until = hold.until.unwrap_or(ctx.now);
            if mine {
                if let Some(pr) = PullRequest::read(ctx, key)? {
                    let for_review = pr.is_in_review()
                        || (pr.is_waiting_for_gate()
                            && pr.gate(ctx)?.and_then(|gate| gate.resume_state())
                                == Some(Pr::InReview));
                    if for_review {
                        pr.hold_for_gate(ctx, Pr::InReview, limit, until)?;
                    }
                }
            } else {
                let note = serde_json::json!({
                    "resume_to": "reviewing_now",
                    "limit": limit,
                    "until": until,
                });
                keep::Keep::on(ctx.conn).note_put(REVIEW_GATE, key, &note.to_string())?;
            }
        } else {
            keep::Keep::on(ctx.conn).note_del(REVIEW_GATE, key)?;
            if mine {
                if let Some(pr) =
                    PullRequest::read(ctx, key)?.filter(PullRequest::is_waiting_for_gate)
                {
                    if pr.gate(ctx)?.and_then(|gate| gate.resume_state()) == Some(Pr::InReview) {
                        pr.enter(ctx, Pr::InReview, Who::App, "usage gate reopened")?;
                    }
                }
            }
        }
        Ok(())
    }

    fn start_due_in(
        &self,
        lane: &impl CtxLane,
        free: &mut std::collections::HashMap<&'static str, usize>,
        step: Due,
    ) {
        let Due {
            key,
            resuming,
            has,
            counted,
        } = step;
        let Ok(queue) = lane.read(|ctx| Self::queue_of(ctx, &key)) else {
            return;
        };
        if *free.entry(queue).or_default() == 0 && !has {
            return;
        }
        let key_s = key.clone();
        let Ok(handed_over) = lane
            .write(move |ctx| PullRequest::handed_over(ctx, &key_s, PrWork::Review { resuming }))
        else {
            return;
        };
        let started = match handed_over {
            Some(handed) => handed == Enqueued::Started,
            None => self.start_one_in(lane, &key, resuming),
        };
        if started && !counted {
            *free.entry(queue).or_default() -= 1;
        }
    }

    pub(crate) fn start_one(&self, ctx: &mut Ctx, key: &str, resuming: bool) -> bool {
        self.start_one_in(&DirectCtx::on(ctx), key, resuming)
    }

    pub(crate) fn start_one_in(&self, lane: &impl CtxLane, key: &str, resuming: bool) -> bool {
        let _ = lane.read(|ctx| ctx.conn.end_read());
        let started = if resuming {
            self.begin_resuming_in(lane, key)
        } else {
            self.begin_in(lane, key)
        };
        match started {
            Ok(None) => false,
            Ok(Some(id)) => {
                prw_core::log::action(&format!("{key}: the review session {id} started"));
                true
            }
            Err(why) => {
                if let Some(held) = why.gate_hold().cloned() {
                    let key_s = key.to_string();
                    lane.write(move |ctx| -> Result<(), Failure> {
                        let hold = Hold {
                            reason: Reason::Usage,
                            since: ctx.now,
                            until: Some(held.until),
                            limit: Some(held.limit.to_string()),
                        };
                        Hold::upsert(ctx.conn, &key_s, hold.clone())?;
                        Self::sync_gate(ctx, &key_s, Some(&hold))
                    })
                    .flatten()
                    .or_log("hold review for gate");
                    prw_core::log::action(&format!(
                        "{key}: {}",
                        PrGate::row_words(held.until, clock::now())
                    ));
                    return false;
                }
                prw_core::log::action(&format!("{key}: the review did not start: {why}"));
                self.note_fault_in(lane, key, &why.to_string());
                false
            }
        }
    }

    fn note_fault_in(&self, lane: &impl CtxLane, key: &str, why: &str) {
        let read = lane.read(|ctx| {
            Ok::<_, Failure>(StartFault::read(ctx, key)?.filter(|fault| fault.is_due(ctx.now)))
        });
        let fault = match read.flatten() {
            Ok(Some(fault)) => fault,
            Ok(None) => return,
            Err(unread) => return Err::<(), _>(unread).or_log("review fault note"),
        };
        let mut error = Report::new(
            &format!("review-start:{key}"),
            "error",
            &format!("{key}: the review has not started for 10 minutes"),
        );
        error.detail = Some(why.to_string());
        error.send(self.parts.state_dir);
        let key_s = key.to_string();
        lane.write(move |ctx| {
            fault.tell(ctx.conn, &key_s).or_log("review fault note");
        })
        .or_log("review fault note");
    }
}

#[cfg(test)]
#[path = "tests/start.rs"]
mod tests;
