use prw_core::cli::provider::Provider;
use prw_core::config::Settings;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::log::OrLog;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::sessions::Sessions;
use prw_errors::Report;
use prw_store::{door, keep};
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;

use prw_core::session::Kind;
use prw_core::table::Who;
use prw_pr::engine::{Ctx, PASS};
use prw_pr::picture::Picture;
use prw_pr::request::PullRequest;
use prw_sessions::launch::{Launcher, Started};
use prw_sessions::options::{Job, Pass};
use prw_sessions::record::Record;
use prw_sessions::sender::{Sender, Sent};
use prw_store::pass::PassEvent;
use prw_store::prjob::{Enqueued, PrWork};
use prw_types::failure::{refused, Failure};
use prw_types::SessionId;

use crate::act::Act;
use crate::closes::Close;
use crate::holds::Hold;
use crate::mine::PrivateReview;
use crate::pass::ReviewPass;
use crate::plan::PlanLimit;
use crate::queue::Entry;
use crate::refschange::RefsChange;
use crate::rules::Rules;
use crate::session::SessionWords;
use crate::textpass::TextPass;
use crate::ticketprint::{Decided, TicketPrint};
use crate::time::Day;
use crate::Error;

pub const PRS: &str = "prs";
pub const MINE: &str = "mine";

pub const NOT_A_CHECKOUT: &str = "Your folder is not a git repo: `git show` and `git diff` fail there. \
Read the PR with `pr-watch read pr {repo} {number}`, the code with `pr-watch read code`; a file at the PR's head: `pr-watch read pr {repo} {number} file <path>`; a search there: `pr-watch read pr {repo} {number} grep <pattern>`. \
Another watched repo's full name is printed by `pr-watch read repo <repo>` (and is the first line of `pr-watch read log <repo>`): never guess it or search for it.";

const CONTINUE_HELD: &str = "continue-held";
const GO_ON: &str = "continue";
const FAULT_KIND: &str = "pass start fault";
const FAULT_WAIT: i64 = 600;

#[derive(Clone, Copy)]
pub(crate) struct Github<'a> {
    pub(crate) reads: &'a dyn GitHost,
    pub(crate) writes: &'a dyn GitHost,
    pub(crate) branches: &'a dyn GitHost,
    pub(crate) git: Option<&'a dyn Git>,
}

pub struct Start<'a> {
    pub(crate) state_dir: &'a StateDir,
    pub(crate) sessions: &'a dyn Sessions,
    pub(crate) programs: &'a dyn Programs,
    pub(crate) link: &'a dyn Provider,
    pub(crate) notifier: &'a dyn Notifier,
    pub(crate) github: Option<Github<'a>>,
    pub(crate) account: Option<&'a dyn GitHost>,
}

#[derive(Clone, Copy)]
pub(crate) enum Seen {
    Short,
    Mine { text_only: bool, recheck: bool },
    Others { ended: bool, by_hand: bool },
}

impl Seen {
    fn pass(self) -> Pass {
        match self {
            Seen::Mine {
                text_only: true, ..
            } => Pass::Description,
            Seen::Mine { recheck: true, .. } => Pass::MineRecheck,
            Seen::Mine { .. } => Pass::MineFirst,
            Seen::Others {
                ended: true,
                by_hand: false,
            } => Pass::Recheck,
            Seen::Short | Seen::Others { .. } => Pass::Full,
        }
    }
}

struct Due {
    key: String,
    resuming: bool,
    has: bool,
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

impl RoundHolds {
    fn of(start: &Start<'_>, ctx: &mut Ctx, rules: &Rules) -> Result<Self, Failure> {
        let now = ctx.now;
        let settings = Settings::of(start.state_dir);
        let pick = prw_core::cli::pick::Pick::for_state(start.state_dir, &settings, Kind::Review);
        let cli = pick.cli;
        let model = if pick.model.is_empty() {
            settings.model_of(cli, "full").0
        } else {
            pick.model
        };
        let passes = prw_sessions::usage::SessionUsage::passes(ctx.conn)?;
        let plan_reset = PlanLimit::until(ctx.conn, cli, now)?;
        let local_usage = cli.provider().info().has_local_usage_hold();
        let agy_reset = if plan_reset.is_none() && !local_usage {
            prw_sessions::handover::Handover::agy_out_until(start.state_dir, &model, now)
        } else {
            None
        };
        let source = prw_usage::agy::SourceId::of_model(cli, &model);
        let usage_held = prw_usage::hold::Hold::new(
            start.state_dir,
            start.link,
            start.notifier,
            &prw_errors::ErrorLog,
        )
        .with_agy(&prw_usage::answer::RealAgyUsage)
        .check_for(ctx.conn, source, "review", now, &passes)?
        .map(|held| (held.until, held.limit.into()));
        let needs_other = plan_reset.is_some() || agy_reset.is_some() || usage_held.is_some();
        let other_ready = if needs_other {
            Self::other_ready(start, ctx, &settings, cli, &passes)?
        } else {
            false
        };
        let day_started = if rules.max_per_day.is_some() {
            Some(Day::started(ctx.conn, now)?)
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

    fn other_ready(
        start: &Start<'_>,
        ctx: &mut Ctx,
        settings: &Settings,
        cli: prw_core::cli::Cli,
        passes: &[prw_usage::Pass],
    ) -> Result<bool, Failure> {
        if !prw_core::cli::Cli::usage_fallback(settings) {
            return Ok(false);
        }
        let other = cli.other();
        if prw_core::cli::providers::Providers::new(start.state_dir)
            .login_state_for(other)
            .is_some()
        {
            return Ok(false);
        }
        if PlanLimit::until(ctx.conn, other, ctx.now)?.is_some() {
            return Ok(false);
        }
        let other_model = settings.model_of(other, "full").0;
        let other_source = prw_usage::agy::SourceId::of_model(other, &other_model);
        if prw_usage::hold::Hold::new(
            start.state_dir,
            start.link,
            start.notifier,
            &prw_errors::ErrorLog,
        )
        .with_agy(&prw_usage::answer::RealAgyUsage)
        .peek_for(ctx.conn, other_source, "review", ctx.now, passes)?
        .is_some()
        {
            return Ok(false);
        }
        if !other.provider().info().has_local_usage_hold()
            && prw_sessions::handover::Handover::agy_out_until(
                start.state_dir,
                &other_model,
                ctx.now,
            )
            .is_some()
        {
            return Ok(false);
        }
        Ok(true)
    }

    fn for_entry(&self, rules: &Rules, entry: &Entry) -> Vec<Hold> {
        let now = self.now;
        let hold = |reason: &str, until| Hold {
            reason: reason.into(),
            since: now,
            until: Some(until),
            limit: None,
        };
        let mut holds = Vec::new();
        if !self.other_ready {
            if let Some(reset) = self.plan_reset.or(self.agy_reset) {
                holds.push(hold("plan", reset));
            }
        }
        if entry.asked.is_none() {
            if let Some(begins) = Day::hours_begin(rules.hours, now) {
                holds.push(hold("hours", begins));
            }
        }
        if let Some(until) = entry.quiet_until(rules.quiet).filter(|until| *until > now) {
            holds.push(hold("quiet", until));
        }
        if let (Some(max), Some(started)) = (rules.max_per_day, self.day_started) {
            if started >= max {
                holds.push(hold("limit", Day::midnight(now)));
            }
        }
        if !self.other_ready {
            if let Some((until, limit)) = &self.usage_held {
                holds.push(Hold {
                    limit: Some(limit.clone()),
                    ..hold("usage", *until)
                });
            }
        }
        holds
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
    pub fn of(
        state_dir: &'a StateDir,
        sessions: &'a dyn Sessions,
        programs: &'a dyn Programs,
        link: &'a dyn Provider,
        notifier: &'a dyn Notifier,
    ) -> Self {
        Self {
            state_dir,
            sessions,
            programs,
            link,
            notifier,
            github: None,
            account: None,
        }
    }

    #[must_use]
    pub fn with_account(mut self, account: Option<&'a dyn GitHost>) -> Self {
        self.account = account;
        self
    }

    #[must_use]
    pub fn with_github(
        mut self,
        reads: &'a dyn GitHost,
        writes: &'a dyn GitHost,
        branches: &'a dyn GitHost,
        git: Option<&'a dyn Git>,
    ) -> Self {
        self.github = Some(Github {
            reads,
            writes,
            branches,
            git,
        });
        self
    }

    pub fn close(&self) -> Close<'a> {
        Close::of(self.state_dir, self.sessions, self.programs)
    }

    pub fn queue_of(ctx: &Ctx, key: &str) -> &'static str {
        if ctx.picture(key).is_ok_and(|picture| picture.mine) {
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
        if let Some(info) = pass_info {
            let locked = Self::locked_head(info, head);
            return format!(
                "PR Watch already claimed and locked this PR (step 1 is done). Start at step 2 with `pr-watch review heartbeat {} {} --step 2` and finish with `pr-watch review end-pass {} {} --head {locked}`.{since}\n{info}\n{}",
                pr.repo(),
                pr.number(),
                pr.repo(),
                pr.number(),
                Self::not_a_checkout(pr, gh_repo)
            );
        }
        format!(
            "The PR is at head {head}. Run a new pass: `pr-watch review start-pass {} {}{}`.{since} {}",
            pr.repo(),
            pr.number(),
            if by_hand { " --full" } else { "" },
            Self::not_a_checkout(pr, gh_repo)
        )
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
        Ok(RoundHolds::of(self, ctx, rules)?.for_entry(rules, entry))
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
        by_hand: bool,
        short: bool,
    ) -> Result<Seen, Failure> {
        if short {
            return Ok(Seen::Short);
        }
        if !picture.mine {
            let ended = ReviewPass::of(key)
                .ended_head(ctx)?
                .is_some_and(|head| !head.is_empty());
            return Ok(Seen::Others { ended, by_hand });
        }
        let other = TicketPrint::marked(ctx.conn, key).is_some()
            || RefsChange::marked(ctx.conn, key).is_some();
        let decided = Decided::at(ctx.conn, key);
        let since = PrivateReview::since(picture, decided.as_deref());
        Ok(Seen::Mine {
            text_only: TextPass::text_only(ctx.conn, key, picture.head_str(), other),
            recheck: PrivateReview::rechecks(since, picture.head_str(), decided.is_some()),
        })
    }

    pub fn begin(&self, ctx: &mut Ctx, key: &str) -> Result<Option<String>, Error> {
        self.begin_as(ctx, key, false)
    }

    pub fn begin_resuming(&self, ctx: &mut Ctx, key: &str) -> Result<Option<String>, Error> {
        self.begin_as(ctx, key, true)
    }

    fn begin_as(&self, ctx: &mut Ctx, key: &str, resuming: bool) -> Result<Option<String>, Error> {
        let state_dir = self.state_dir;
        let pr_key = key.parse::<PrKey>()?;
        let repo = pr_key.repo();
        let number = pr_key.number().to_string();
        let picture = ctx.picture(key)?;
        let by_hand =
            resuming || Entry::get(ctx.conn, key)?.is_some_and(|entry| entry.asked.is_some());
        let short = crate::short::Kind::of(ctx.conn, key).map(|(kind, _)| kind);
        if !by_hand && short.is_none() && !Act::by_itself(ctx, state_dir, key) {
            Self::drop_pass(ctx, key)?;
            return Ok(None);
        }
        let gh_repo = crate::checkspass::ChecksPass::gh_repo(state_dir, repo);
        let pass = Self::seen(ctx, key, &picture, by_hand, short.is_some())?.pass();
        Job {
            kind: Kind::Review,
            repo,
            pass,
            ..Job::default()
        }
        .ready(state_dir)
        .map_err(prw_sessions::Error::from)?;
        let (pre_locked, pass_info) = if !picture.mine && short.is_none() {
            match self.pre_lock(ctx, key, &pr_key, pass, resuming, by_hand)? {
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
        let words = Self::input_words(
            ctx,
            key,
            &InputWords {
                pr_key: &pr_key,
                picture: &picture,
                gh_repo: &gh_repo,
                short,
                resuming,
                by_hand,
                pass_info: pass_info.as_deref(),
            },
        )?;
        let job = Job {
            kind: Kind::Review,
            repo,
            pr: &number,
            ticket: picture
                .ticket
                .as_ref()
                .filter(|_| picture.mine)
                .map_or("", prw_types::TicketKey::as_str),
            folder: None,
            input: &words,
            short: short.is_some(),
            pass,
            model: None,
        };
        match self.launch_session(ctx, key, &job, resuming || picture.mine) {
            Ok(Started::Started(id)) => {
                if let Some((_, session_id)) = &pre_locked {
                    if session_id != id.as_str() {
                        SessionWords::rebind_start(ctx.conn, key, session_id, id.as_str())?;
                    }
                }
                Self::record_started(ctx, key, &id, picture.mine, by_hand, short)?;
                Ok(Some(id.to_string()))
            }
            Ok(Started::Has(id)) => {
                if let Some((repo_cfg, session_id)) = &pre_locked {
                    self.cancel_pre_lock(ctx, repo_cfg, &pr_key, session_id);
                }
                prw_core::log::action(&format!(
                    "{key}: the review did not start: {id} holds {key}"
                ));
                Ok(None)
            }
            Err(why) => {
                if let Some((repo_cfg, session_id)) = &pre_locked {
                    self.cancel_pre_lock(ctx, repo_cfg, &pr_key, session_id);
                }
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

    fn pre_lock(
        &self,
        ctx: &mut Ctx,
        key: &str,
        pr_key: &PrKey,
        pass: Pass,
        resuming: bool,
        by_hand: bool,
    ) -> Result<PreLock, Error> {
        let Some(github) = self.github else {
            return Ok(PreLock::None);
        };
        let repo = pr_key.repo();
        let Some(repo_cfg) = pr_key
            .repo_name()
            .and_then(|name| Settings::of(self.state_dir).repo_with_login(&name, self.account))
        else {
            return Ok(PreLock::None);
        };
        prw_sessions::end::End::of(self.state_dir, self.sessions, self.programs, None)
            .reap(ctx.conn)
            .map_err(refused)?;
        for older in Record::holding(
            ctx.conn,
            key,
            &prw_sessions::SessionKey::Empty,
            Kind::Review,
        )
        .map_err(refused)?
        {
            if !self.close().replace(ctx, key, older.id.as_str())? {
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
        let session_id =
            Record::next_id(ctx.conn, &base_id, key, Kind::Review, resuming).map_err(refused)?;
        let close = self.close();
        let words = SessionWords::new(
            self.state_dir,
            github.reads,
            github.writes,
            github.branches,
            github.git,
            self.programs,
            &close,
        )
        .with_account(self.account);
        let info = words.start_pass(ctx, &repo_cfg, pr_key, &session_id, by_hand)?;
        Ok(PreLock::Locked {
            repo: repo_cfg,
            session_id,
            info,
        })
    }

    fn input_words(ctx: &Ctx, key: &str, input: &InputWords<'_>) -> Result<String, Error> {
        let pr_key = input.pr_key;
        let picture = input.picture;
        if input.resuming {
            return Ok(if let Some(info) = input.pass_info {
                let locked = Self::locked_head(info, picture.head_str());
                format!(
                    "{}\nPR Watch already claimed and locked this PR (step 1 is done). Start at step 2 with `pr-watch review heartbeat {} {} --step 2` and finish with `pr-watch review end-pass {} {} --head {locked}`.\n{info}",
                    prw_sessions::record::GO_ON,
                    pr_key.repo(),
                    pr_key.number(),
                    pr_key.repo(),
                    pr_key.number(),
                )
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

    fn launch_session(
        &self,
        ctx: &mut Ctx,
        key: &str,
        job: &Job<'_>,
        resuming: bool,
    ) -> Result<Started, Error> {
        let launcher = Launcher::of(
            self.state_dir,
            self.sessions,
            self.programs,
            self.link,
            self.notifier,
            None,
        );
        let go = || {
            if resuming {
                launcher.start_resuming(job)
            } else {
                launcher.start(job)
            }
        };
        let mut started = go()?;
        if let Started::Has(older) = &started {
            if self.close().replace(ctx, key, older.as_str())? {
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
        by_hand: bool,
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
        if let Some(kind) = short {
            Record::relabel(ctx.conn, id, kind.session)?;
        }
        Ok(())
    }

    fn cancel_pre_lock(&self, ctx: &mut Ctx, repo: &Repo, pr: &PrKey, session: &str) {
        let Some(github) = self.github else {
            return;
        };
        let close = self.close();
        SessionWords::new(
            self.state_dir,
            github.reads,
            github.writes,
            github.branches,
            github.git,
            self.programs,
            &close,
        )
        .cancel_start(ctx, repo, pr, session);
    }

    pub fn resume(&self, ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        let pass = ReviewPass::of(key);
        pass.advance(ctx, PassEvent::Resume, Who::App)?;
        Hold::clear(ctx.conn, key)?;
        pass.resume_next(ctx, None)?;
        self.go_on(ctx, key);
        Ok(())
    }

    fn host_of(ctx: &Ctx, key: &str) -> Option<SessionId> {
        let session = ReviewPass::of(key)
            .session(ctx)
            .ok()
            .flatten()
            .and_then(|id| id.parse().ok())
            .and_then(|sid| Record::get(ctx.conn, &sid).ok().flatten());
        session.and_then(|session| session.host)
    }

    fn go_on(&self, ctx: &Ctx, key: &str) {
        let Some(host) = Self::host_of(ctx, key) else {
            return;
        };
        match Sender::new(self.state_dir, self.sessions).to_host(&host, GO_ON) {
            Ok(Sent::NotNow(_)) => keep::Keep::on(ctx.conn)
                .note_put(CONTINUE_HELD, key, GO_ON)
                .or_log("held continue note"),
            sent => sent.or_log("tell review session"),
        }
    }

    pub fn escape(&self, ctx: &Ctx, key: &str) {
        keep::Keep::on(ctx.conn)
            .note_del(CONTINUE_HELD, key)
            .or_log("held continue note");
        if let Some(host) = Self::host_of(ctx, key) {
            self.sessions
                .press(&host, b"\x1b")
                .or_log("escape review session");
        }
    }

    pub(crate) fn send_held(&self, ctx: &mut Ctx) {
        for (key, _) in keep::Keep::on(ctx.conn)
            .notes(CONTINUE_HELD)
            .unwrap_or_default()
        {
            let running =
                ReviewPass::of(&key).state(ctx).ok().flatten().as_deref() == Some("running");
            let host = Self::host_of(ctx, &key).filter(|_| running);
            let Some(host) = host else {
                keep::Keep::on(ctx.conn)
                    .note_del(CONTINUE_HELD, &key)
                    .or_log("held continue note");
                continue;
            };
            let sent = Sender::new(self.state_dir, self.sessions).to_host(&host, GO_ON);
            if matches!(sent, Ok(Sent::Typed)) {
                keep::Keep::on(ctx.conn)
                    .note_del(CONTINUE_HELD, &key)
                    .or_log("held continue note");
            }
        }
    }

    pub fn next(&self, ctx: &mut Ctx) -> Result<(), Failure> {
        self.send_held(ctx);
        let rules = Rules::read(self.state_dir);
        let round_holds = self.round_holds_if_due(ctx, &rules)?;
        let span = tracing::info_span!(target: "spans", "queue.step", ok = tracing::field::Empty)
            .entered();
        let planned = self.plan_with(ctx, &rules, round_holds);
        span.record("ok", planned.is_ok());
        drop(span);
        let (mut free, due) = planned?;
        for step in due {
            self.start_due(ctx, &mut free, step);
        }
        Ok(())
    }

    fn round_holds_if_due(
        &self,
        ctx: &mut Ctx,
        rules: &Rules,
    ) -> Result<Option<RoundHolds>, Failure> {
        let queued = ReviewPass::free_in(ctx, "queued")?;
        let any_eligible = Entry::all(ctx.conn)?.into_iter().any(|(key, entry)| {
            queued.contains(&key) && (rules.background || entry.asked.is_some())
        });
        if any_eligible {
            Ok(Some(RoundHolds::of(self, ctx, rules)?))
        } else {
            Ok(None)
        }
    }

    #[cfg(test)]
    fn plan(
        &self,
        ctx: &mut Ctx,
    ) -> Result<(std::collections::HashMap<&'static str, usize>, Vec<Due>), Failure> {
        let rules = Rules::read(self.state_dir);
        let round_holds = self.round_holds_if_due(ctx, &rules)?;
        self.plan_with(ctx, &rules, round_holds)
    }

    fn plan_with(
        &self,
        ctx: &mut Ctx,
        rules: &Rules,
        mut round_holds: Option<RoundHolds>,
    ) -> Result<(std::collections::HashMap<&'static str, usize>, Vec<Due>), Failure> {
        let close = self.close();
        let running = ctx.reg.running();
        let mut starting = ReviewPass::keys_in(ctx, "queued")?;
        starting.retain(|key| running.contains(key));
        let mut working = close.workers(ctx)?;
        starting.retain(|key| !working.contains(key));
        working.append(&mut starting);
        let mut free = std::collections::HashMap::new();
        for queue in [PRS, MINE] {
            let busy = working
                .iter()
                .filter(|key| Self::queue_of(ctx, key) == queue)
                .count();
            free.insert(
                queue,
                Rules::at_once(self.state_dir, queue).saturating_sub(busy),
            );
        }
        for key in ReviewPass::free_in(ctx, "paused")? {
            let workers = free.entry(Self::queue_of(ctx, &key)).or_default();
            if *workers > 0 && ReviewPass::of(&key).resumes_next(ctx)? {
                self.resume(ctx, &key)?;
                *free.entry(Self::queue_of(ctx, &key)).or_default() -= 1;
            }
        }
        let queued = ReviewPass::free_in(ctx, "queued")?;
        let entries: Vec<_> = Entry::all(ctx.conn)?
            .into_iter()
            .filter(|(key, _)| queued.contains(key))
            .collect();
        let mut due = Vec::new();
        for key in Entry::in_order(entries.clone(), ctx.now, rules.max_wait) {
            let Some((_, entry)) = entries.iter().find(|(name, _)| *name == key) else {
                continue;
            };
            if !rules.background && entry.asked.is_none() {
                continue;
            }
            let holds = if let Some(cached) = &round_holds {
                cached.for_entry(rules, entry)
            } else {
                let cached = RoundHolds::of(self, ctx, rules)?;
                let holds = cached.for_entry(rules, entry);
                round_holds = Some(cached);
                holds
            };
            Hold::put(ctx.conn, &key, holds.clone())?;
            if !holds.is_empty() {
                continue;
            }
            let resuming = !entry.resume_head.is_empty()
                && ctx
                    .picture(&key)
                    .is_ok_and(|picture| picture.head_str() == entry.resume_head);
            let has = working.contains(&key);
            due.push(Due { key, resuming, has });
        }
        Ok((free, due))
    }

    fn start_due(
        &self,
        ctx: &mut Ctx,
        free: &mut std::collections::HashMap<&'static str, usize>,
        step: Due,
    ) {
        let Due { key, resuming, has } = step;
        let queue = Self::queue_of(ctx, &key);
        if *free.entry(queue).or_default() == 0 && !has {
            return;
        }
        let started = match PullRequest::handed_over(ctx, &key, PrWork::Review { resuming }) {
            Some(handed) => handed == Enqueued::Started,
            None => self.start_one(ctx, &key, resuming),
        };
        if started && !has {
            *free.entry(queue).or_default() -= 1;
        }
    }

    pub(crate) fn start_one(&self, ctx: &mut Ctx, key: &str, resuming: bool) -> bool {
        let started = if resuming {
            self.begin_resuming(ctx, key)
        } else {
            self.begin(ctx, key)
        };
        match started {
            Ok(None) => false,
            Ok(Some(id)) => {
                prw_core::log::action(&format!("{key}: the review session {id} started"));
                true
            }
            Err(why) => {
                prw_core::log::action(&format!("{key}: the review did not start: {why}"));
                self.note_fault(ctx, key, &why.to_string());
                false
            }
        }
    }

    fn fault_due(since: i64, now: i64, reported: Option<i64>) -> bool {
        now - since >= FAULT_WAIT && reported != Some(since)
    }

    fn note_fault(&self, ctx: &mut Ctx, key: &str, why: &str) {
        let Some(since) = door::Kept::read(ctx.conn, PASS, key)
            .ok()
            .flatten()
            .map(|kept| kept.since)
        else {
            return;
        };
        let reported = keep::Keep::on(ctx.conn)
            .note_get(FAULT_KIND, key)
            .ok()
            .flatten()
            .and_then(|text| text.parse().ok());
        if !Self::fault_due(since, ctx.now, reported) {
            return;
        }
        let mut error = Report::new(
            &format!("review-start:{key}"),
            "error",
            &format!("{key}: the review has not started for 10 minutes"),
        );
        error.detail = Some(why.to_string());
        error.send(self.state_dir);
        keep::Keep::on(ctx.conn)
            .note_put(FAULT_KIND, key, &since.to_string())
            .or_log("review fault note");
    }
}

#[cfg(test)]
#[path = "tests/start.rs"]
mod tests;
