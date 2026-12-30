#[cfg(feature = "plus")]
use std::collections::BTreeSet;
use std::collections::HashSet;
#[cfg(feature = "plus")]
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
#[cfg(feature = "plus")]
use std::time::Duration;

#[cfg(feature = "plus")]
use prw_core::cli::models::Models;
#[cfg(feature = "plus")]
use prw_core::cli::pick::Pick;
#[cfg(feature = "plus")]
use prw_core::cli::provider::Provider;
use prw_core::config::Settings;
use prw_core::log::{self, OrLog};
#[cfg(feature = "plus")]
use prw_core::notifier::Notifier;
#[cfg(feature = "plus")]
use prw_core::session::Kind;
#[cfg(feature = "plus")]
use prw_core::turn::Turn;
#[cfg(not(feature = "plus"))]
use prw_pr::check::JiraStep;
use prw_pr::check::{Check, Progress, Report, Said};
use prw_pr::engine::{Answer, Ctx, Waits};
#[cfg(feature = "plus")]
use prw_pr::picture::Picture;
use prw_pr::pictures::Pictures;
use prw_pr::read::{Logins, Repos};
#[cfg(feature = "plus")]
use prw_reads::cardtext::CardText;
#[cfg(feature = "plus")]
use prw_sessions::handover::Handover;
#[cfg(feature = "plus")]
use prw_sessions::learned::RUN_NOTE;
#[cfg(feature = "plus")]
use prw_sessions::learnedpass::{LearnedBatch, LearnedPass};
#[cfg(feature = "plus")]
use prw_store::chat::Chat;
use prw_store::check::{Place, Round};
use prw_store::keep;
use prw_store::prjob::JobSpawning;
use prw_store::registry::Registry;
use prw_store::store::{Db, Store};
use prw_store::Role;
#[cfg(feature = "plus")]
use prw_tickets::ticket::Ticket;
#[cfg(feature = "plus")]
use prw_tickets::NewComment;
use prw_types::failure::{usage, Failure};
#[cfg(feature = "plus")]
use prw_types::outside::Outside;
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;
#[cfg(feature = "plus")]
use serde_json::json;

use crate::acts::Acts;
#[cfg(feature = "plus")]
use crate::cardsources::CardSources;
use crate::parts::BackendParts;

#[cfg(test)]
static OPENS: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<std::path::PathBuf, usize>>,
> = std::sync::LazyLock::new(|| std::sync::Mutex::new(std::collections::HashMap::new()));

pub struct Checker {
    pub state_dir: StateDir,
    pub registry: Arc<Registry>,
    pub parts: Arc<dyn BackendParts>,
    kept: Mutex<Option<Db>>,
}

#[cfg(feature = "plus")]
static LEARNED_BUSY: AtomicBool = AtomicBool::new(false);

#[cfg(feature = "plus")]
struct LearnedBusyGuard;

#[cfg(feature = "plus")]
impl Drop for LearnedBusyGuard {
    fn drop(&mut self) {
        LEARNED_BUSY.store(false, Ordering::Release);
    }
}

impl Checker {
    pub fn new(state_dir: StateDir, registry: Arc<Registry>, parts: Arc<dyn BackendParts>) -> Self {
        Self {
            state_dir,
            registry,
            parts,
            kept: Mutex::new(None),
        }
    }

    pub fn default_registry() -> Registry {
        let mut registry = Registry::default();
        prw_pr::register(&mut registry);
        prw_tickets::register(&mut registry);
        prw_sessions::register(&mut registry);
        prw_reviews::register(&mut registry);
        registry
    }

    fn check_registry(parts: &Arc<dyn BackendParts>) -> Registry {
        let mut registry = Self::default_registry();
        parts.own_steps(&mut registry);
        Self::register_steps(&mut registry, parts);
        registry
    }

    pub fn full_registry(parts: &Arc<dyn BackendParts>) -> Arc<Registry> {
        let mut registry = Self::check_registry(parts);
        #[cfg(feature = "plus")]
        {
            let a = Arc::clone(parts);
            registry.add_step(Place::After, move |round| {
                Self::triage_new_comments(round, a.as_ref());
            });
        }
        let a = Arc::clone(parts);
        registry.add_step(Place::After, move |round| {
            prw_chat::sweep(round, a.sessions(), a.programs(), a.claude(), a.notifier());
        });
        Arc::new(registry)
    }

    #[cfg(feature = "plus")]
    fn triage_new_comments(round: &mut Round, parts: &dyn BackendParts) {
        let due = NewComment::due_triages(round.conn, round.state_dir);
        if due.is_empty() {
            return;
        }
        let settings = Settings::of(round.state_dir);
        let scratch = round.state_dir.turn_scratch();
        for triage in due {
            let chat = match Chat::open_record(round.conn, &json!({"key": triage.key}), round.now) {
                Ok(chat) => chat,
                Err(why) => {
                    Err::<(), _>(why).or_log("new comment triage chat");
                    continue;
                }
            };
            if let Err(why) = NewComment::put_bubble(round.conn, &chat.id, &triage, round.now) {
                Err::<(), _>(why).or_log("new comment triage bubble");
                continue;
            }
            let pick = Pick::for_state(round.state_dir, &settings, Kind::Chat);
            let Ok(pick) = Handover::before_start(
                round.conn,
                round.state_dir,
                pick,
                Kind::Chat,
                round.now,
                parts.claude(),
                parts.notifier(),
            ) else {
                continue;
            };
            let small = pick.cli.provider().info().smallest;
            let flags = Models::of(pick.cli, round.state_dir).flags(small.model, small.effort, "");
            let card = chat
                .card()
                .and_then(|target| {
                    CardText::of(
                        &CardSources::of(round.state_dir, parts).with_registry(round.registry),
                    )
                    .text(target, round.now)
                    .ok()
                })
                .unwrap_or_default();
            let mut prompt = triage.prompt();
            if !card.is_empty() {
                prompt.push('\n');
                prompt.push_str(&Outside::wrap("card", None, &card));
            }
            let reply = parts.claude().turn(&Turn {
                cli: pick.cli,
                name: "PR Watch · Jira comment triage",
                prompt: &prompt,
                folder: &scratch,
                reads: &[],
                flags: &flags,
                limit: Duration::from_secs(90),
                no_tools: true,
                use_credits: prw_core::cli::Cli::agy_use_credits(&settings),
            });
            match reply {
                Ok(text) => {
                    let clean = text.trim();
                    if clean.is_empty() {
                        log::action(&format!(
                            "{}: new comment triage returned an empty reply",
                            triage.key
                        ));
                        continue;
                    }
                    let fields = json!({"from": "Triage", "comment": triage.comment_id});
                    match Chat::add(
                        round.conn, &chat.id, "session", "say", clean, &fields, round.now,
                    ) {
                        Ok(_) => {
                            NewComment::mark_triaged(round.conn, &triage.key, &triage.comment_id);
                        }
                        Err(why) => Err::<(), _>(why).or_log("new comment triage reply"),
                    }
                }
                Err(why) => Err::<(), _>(why).or_log("new comment triage"),
            }
        }
    }

    pub(crate) fn registry_with(
        parts: &Arc<dyn BackendParts>,
        jobs: Arc<dyn JobSpawning>,
    ) -> Arc<Registry> {
        let mut registry = Self::check_registry(parts);
        registry.run_jobs_on(jobs);
        Arc::new(registry)
    }

    pub fn register_steps(registry: &mut Registry, parts: &Arc<dyn BackendParts>) {
        #[cfg(feature = "plus")]
        {
            let a = Arc::clone(parts);
            registry.add_step(Place::Read, move |round| {
                prw_push::carry::Carry::run(round, a.git(), a.host());
            });
            let a = Arc::clone(parts);
            registry.add_step(Place::Read, move |round| {
                prw_rebase::Trial::run(round, a.git(), a.host());
            });
            let a = Arc::clone(parts);
            registry.add_step(Place::Base, move |round| {
                prw_merge::Act::base(round, a.host());
            });
            let a = Arc::clone(parts);
            registry.add_step(Place::Cards, move |round| {
                prw_fix::Held::mark(round, a.git());
            });
        }
        let a = Arc::clone(parts);
        registry.add_step(Place::Cards, move |round| {
            prw_reviews::Act::sweep_old_guard(round, a.host());
        });
        registry.add_step(Place::Cards, prw_reviews::Reread::run);
        let a = Arc::clone(parts);
        registry.add_step(Place::Cards, move |round| {
            prw_cards::DeployRead::run(round, a.host(), a.host());
        });
        #[cfg(feature = "plus")]
        {
            registry.add_step(Place::Before, prw_tickets::StoryLine::write);
            let a = Arc::clone(parts);
            registry.add_step(Place::Push, move |round| {
                a.pushes().run(round);
            });
            let a = Arc::clone(parts);
            registry.add_step(Place::Rebase, move |round| {
                let dir = round.state_dir;
                let rebases = a.rebases(dir).ok();
                prw_rebase::Act::run(round, rebases, a.sessions(), a.programs());
            });
            let a = Arc::clone(parts);
            registry.add_step(Place::Fix, move |round| {
                let dir = round.state_dir;
                prw_fix::Act {
                    parts: a.fixes(dir, a.jira()).ok(),
                }
                .run(round);
            });
        }
        let a = Arc::clone(parts);
        registry.add_step(Place::Reviews, move |round| {
            let dir = round.state_dir;
            prw_reviews::Act::run(round, &a.reviews(dir));
        });
        Self::register_after_steps(registry, parts);
    }

    fn register_after_steps(registry: &mut Registry, parts: &Arc<dyn BackendParts>) {
        #[cfg(feature = "plus")]
        {
            let a = Arc::clone(parts);
            registry.add_step(Place::Merge, move |round| {
                prw_merge::Act { parts: a.merge() }.run(round);
            });
            let a = Arc::clone(parts);
            registry.add_step(Place::After, move |round| {
                prw_tickets::told::sweep(round, a.sessions());
            });
        }
        let a = Arc::clone(parts);
        registry.add_step(Place::After, move |round| {
            prw_errors::look_old_state(round, a.programs());
        });
        let a = Arc::clone(parts);
        registry.add_step(Place::After, move |round| {
            prw_sessions::rogue::Rogue::check(round, a.sessions());
        });
        registry.add_step(Place::After, prw_sessions::usage::SessionUsage::keep_series);
        #[cfg(feature = "plus")]
        {
            let a = Arc::clone(parts);
            registry.add_step(Place::After, move |round| {
                if LEARNED_BUSY
                    .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                    .is_err()
                {
                    return;
                }
                let guard = LearnedBusyGuard;
                let state_dir = round.state_dir.clone();
                let now = round.now;
                let batches =
                    Self::lease_learned_batches(round.conn, Pictures::found(round.found), now);
                if batches.is_empty() {
                    return;
                }
                let leased_repos: BTreeSet<String> =
                    batches.iter().map(|batch| batch.repo.clone()).collect();
                let parts = Arc::clone(&a);
                let dir = state_dir.clone();
                let spawned = std::thread::Builder::new()
                    .name("prw-learned".into())
                    .spawn(move || {
                        let _guard = guard;
                        Self::run_learned_batches(&dir, parts.as_ref(), &batches, now);
                    });
                if spawned.is_err() {
                    for repo in &leased_repos {
                        Self::clear_run_note(round.conn, repo);
                    }
                }
            });
            let a = Arc::clone(parts);
            registry.add_step(Place::After, move |round| {
                prw_sessions::planhold::PlanHold::handover_pr_sessions(
                    round,
                    a.sessions(),
                    a.programs(),
                    a.claude(),
                    a.notifier(),
                );
            });
            let a = Arc::clone(parts);
            registry.add_step(Place::After, move |round| {
                let dir = round.state_dir;
                if let Ok(parts) = a.rebases(dir) {
                    prw_rebase::Reread { parts }.run(round);
                }
            });
        }
    }

    #[cfg(feature = "plus")]
    pub(crate) fn lease_learned_batches(
        conn: &Db,
        pictures: &[Picture],
        now: i64,
    ) -> Vec<LearnedBatch> {
        let mut collected = Vec::new();
        let mut unread = None;
        for picture in pictures {
            match LearnedPass::collect(conn, picture) {
                Ok(batch) => collected.extend(batch),
                Err(why) => unread = Some(why),
            }
        }
        if let Some(why) = unread {
            log::action(&format!(
                "learned-rules: what was learned before cannot be read, the next check looks again: {}",
                why.line
            ));
        }
        collected.sort_by(|a, b| {
            a.repo
                .cmp(&b.repo)
                .then_with(|| a.pr.number().cmp(&b.pr.number()))
        });
        let mut leased = BTreeSet::new();
        let mut skipped = BTreeSet::new();
        let mut out = Vec::new();
        for batch in collected {
            if skipped.contains(&batch.repo) {
                continue;
            }
            if !leased.contains(&batch.repo) {
                if keep::Keep::on(conn)
                    .note_lease(RUN_NOTE, &batch.repo, now, 300)
                    .unwrap_or(false)
                {
                    leased.insert(batch.repo.clone());
                } else {
                    skipped.insert(batch.repo.clone());
                    continue;
                }
            }
            out.push(batch);
        }
        out
    }

    #[cfg(feature = "plus")]
    fn run_learned_batches(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        batches: &[LearnedBatch],
        now: i64,
    ) {
        if let Ok(mut conn) = Self::open_for(state_dir) {
            Self::run_learned_batches_on(
                state_dir,
                &mut conn,
                parts.claude(),
                parts.notifier(),
                batches,
                now,
            );
        }
    }

    #[cfg(feature = "plus")]
    pub(crate) fn run_learned_batches_on(
        state_dir: &StateDir,
        conn: &mut Db,
        provider: &dyn Provider,
        notifier: &dyn Notifier,
        batches: &[LearnedBatch],
        now: i64,
    ) {
        let repos: BTreeSet<&str> = batches.iter().map(|batch| batch.repo.as_str()).collect();
        for batch in batches {
            if let Err(why) = LearnedPass::run(state_dir, conn, provider, notifier, batch, now) {
                log::action(&format!("learned-rules: {}: {}", batch.pr, why.line));
            }
        }
        for repo in repos {
            Self::clear_run_note(conn, repo);
        }
    }

    #[cfg(feature = "plus")]
    fn clear_run_note(conn: &Db, repo: &str) {
        keep::Keep::on(conn)
            .note_del(RUN_NOTE, repo)
            .or_log("clear run note");
    }

    pub(crate) fn open_for(state_dir: &StateDir) -> Result<Db, Failure> {
        #[cfg(test)]
        {
            let mut opens = OPENS
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            *opens.entry(state_dir.db()).or_insert(0) += 1;
        }
        Self::open_private(state_dir)
    }

    pub(crate) fn open_private(state_dir: &StateDir) -> Result<Db, Failure> {
        match Store::process_role() {
            Some(Role::App) => Store::open_app(state_dir),
            Some(role) => Store::open_cli(state_dir, role),
            None => Store::open_cli(state_dir, Role::TicketWorkflow),
        }
        .map_err(|why| usage(why).as_store())
    }

    #[cfg(test)]
    pub(crate) fn opens_for(state_dir: &StateDir) -> usize {
        OPENS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&state_dir.db())
            .copied()
            .unwrap_or(0)
    }

    fn open(&self) -> Result<Db, Failure> {
        Self::open_for(&self.state_dir)
    }

    fn take_conn(&self) -> Result<Db, Failure> {
        let kept = self
            .kept
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        match kept {
            Some(conn) => Ok(conn),
            None => self.open(),
        }
    }

    fn keep_conn(&self, conn: Db) {
        if !conn.is_idle() {
            return;
        }
        *self
            .kept
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(conn);
    }

    fn check_on(
        &self,
        conn: &mut Db,
        progress: &mut dyn FnMut(Progress),
    ) -> Result<Report, Failure> {
        let settings = Settings::of(&self.state_dir);
        let now = prw_types::clock::now();
        let logins = Repos::resolve_logins(conn, settings.watched(), self.parts.host(), now);
        let repos = logins.repos.as_slice();
        let mut ctx = Ctx::new(conn, &self.registry, &self.state_dir, &settings);
        if !repos.is_empty() {
            self.parts.host_or().map_err(usage)?;
        }
        #[cfg(feature = "plus")]
        let JiraAct {
            step: step_res,
            fetched: jira_prefetched,
            round_me,
        } = self.check_with_jira(&mut ctx, &logins, now, progress);
        #[cfg(not(feature = "plus"))]
        let step_res = self.read_save_act(&mut ctx, &logins, &[], None, None, progress);

        let (mut read, names, answers) = step_res?;
        let unread = read.unread_repos();
        let cut_prs = read.cut_prs();
        let main_shas = &read.main_shas;
        let mut round = ctx.round(repos, &unread, &mut read.found);
        round.cut_prs = &cut_prs;
        round.main_shas = main_shas;
        #[cfg(feature = "plus")]
        {
            round.jira_me = Some(&round_me);
        }
        #[cfg(feature = "plus")]
        let jira = {
            let prefetched_branches = prw_tickets::PrefetchedBranches {
                asked: &read.branch_keys,
                by_repo: &read.branches,
                cut: &read.branches_cut,
            };
            let shelf = prw_pr::pictureshelf::PictureShelf::from_round(&round);
            prw_tickets::Check {
                run: &self.parts.ticket_run(round.state_dir, None),
                now: round.now,
            }
            .run_with(
                round.registry,
                round.conn,
                self.parts.board(),
                prw_tickets::RoundContext {
                    prefetched: jira_prefetched,
                    branches: Some(&prefetched_branches),
                    pictures: Some(&shelf),
                    main_shas: Some(main_shas),
                },
            )
        };
        #[cfg(not(feature = "plus"))]
        let jira = JiraStep::skipped("reviews-only edition");
        round.run(Place::After);
        let slack = self.read_slack(round.conn, &settings, round.now);
        let mut report = read.report(repos.len(), names, answers, jira);
        report.slack = slack;
        Ok(report)
    }

    fn read_slack(&self, conn: &Db, settings: &Settings, now: i64) -> JiraStep {
        let cfg = settings.slack();
        if !cfg.on {
            return JiraStep::skipped("off");
        }
        let Some(slack) = self.parts.slack() else {
            return JiraStep::skipped("not wired");
        };
        if let Ok(Some(last)) = prw_slack::kept::Kept::on(conn).last_read_at() {
            let interval = i64::try_from(cfg.interval).unwrap_or(300);
            if now - last < interval {
                return JiraStep::skipped("waiting for interval");
            }
        }
        let started = prw_types::clock::begin();
        let watch = prw_slack::watch::Watch::new(cfg.channels);
        let round = prw_slack::reads::Reads::run(slack, conn, &watch, now);
        let seconds = started.elapsed().as_secs_f64();
        let mut lines: Vec<Said> = round
            .skipped
            .iter()
            .map(|skip| (format!("{}: {}", skip.channel, skip.line), true))
            .collect();
        match round.stopped {
            Some(prw_core::slack::Fail::NoToken(line)) => JiraStep {
                state: "skipped",
                summary: line,
                lines,
                seconds,
            },
            Some(fail) => {
                lines.push((fail.to_string(), true));
                JiraStep {
                    state: "failed",
                    summary: fail.to_string(),
                    lines,
                    seconds,
                }
            }
            None => JiraStep {
                state: "done",
                summary: format!("{} channels, {} messages", round.read, round.kept),
                lines,
                seconds,
            },
        }
    }

    fn read(
        &self,
        ctx: &mut Ctx,
        logins: &Logins,
        ticket_keys: &[prw_types::TicketKey],
    ) -> Result<Repos, Failure> {
        ctx.fold_old_rows(&logins.repos)?;
        #[cfg(feature = "plus")]
        Ticket::unpark_claimed(ctx.conn)?;
        let host = (!logins.repos.is_empty())
            .then(|| self.parts.host())
            .flatten();
        Repos::read_with_keys(ctx, &self.state_dir, logins, host, ticket_keys)
    }

    fn save(
        &self,
        ctx: &mut Ctx,
        repos: &[Repo],
        read: &mut Repos,
        ran_at_read: &HashSet<String>,
    ) -> Result<(usize, Vec<Answer>), Failure> {
        read.finish(ctx, repos);
        let names = keep::Keep::on(ctx.conn).put_names(&read.names, ctx.now)?;
        let answers = Pictures::of(&read.found).apply_beside(ctx, ran_at_read)?;
        let unread = read.unread_repos();
        let read_well = |repo: &Repo| !unread.iter().any(|one| one.repo == repo.name.as_str());
        let looked: Vec<(String, bool)> = repos
            .iter()
            .map(|repo| (repo.name.to_string(), read_well(repo)))
            .collect();
        prw_reviews::FirstLook::mark(ctx, &self.state_dir, &looked, &read.seen, &read.found)?;
        Ok((names, answers))
    }

    pub(crate) fn acted(round: &mut Round, answers: &[Answer]) -> Vec<Said> {
        round.run(Place::Cards);
        round.run(Place::Before);
        let push = Self::said(round, Place::Push);
        let rebase = Self::said(round, Place::Rebase);
        round.run(Place::Fix);
        let reviews = Self::said(round, Place::Reviews);
        let merge = Self::said(round, Place::Merge);
        let queued = Db::read_step_in(
            round,
            |round| round.conn,
            |round| prw_reviews::Act::queued(&Ctx::of(round)),
        );
        let mut lines = Acts([rebase, reviews, merge, push]).lines(queued);
        lines.extend(
            answers
                .iter()
                .filter(|answer| answer.moved || answer.parked || answer.start.is_some())
                .map(|answer| {
                    (
                        format!("{}: {}", PrKey::shown_of(&answer.key), answer.state),
                        answer.parked,
                    )
                }),
        );
        lines
    }

    fn said(round: &mut Round, place: Place) -> Vec<String> {
        log::captured(|| round.run(place)).1
    }

    fn read_save_act(
        &self,
        ctx: &mut Ctx,
        logins: &Logins,
        kept_keys: &[prw_types::TicketKey],
        jira_me: Option<&prw_core::ticketboard::RoundMe>,
        jira_updated: Option<&prw_core::ticketboard::RoundUpdated>,
        progress: &mut dyn FnMut(Progress),
    ) -> Result<(Repos, usize, Vec<Answer>), Failure> {
        let began = prw_types::clock::begin();
        let repos = logins.repos.as_slice();
        let ran_at_read = ctx.reg.running();
        let mut read =
            Db::read_step_in(ctx, |ctx| ctx.conn, |ctx| self.read(ctx, logins, kept_keys))?;
        let (names, mut answers) = Db::read_step_in(
            ctx,
            |ctx| ctx.conn,
            |ctx| self.save(ctx, repos, &mut read, &ran_at_read),
        )?;
        progress(Progress::Read { repos: &read.timed });
        ctx.catch_up(began);
        let unread = read.unread_repos();
        let cut_prs = read.cut_prs();
        let main_shas = &read.main_shas;
        let mut round = ctx.round(repos, &unread, &mut read.found);
        round.cut_prs = &cut_prs;
        round.main_shas = main_shas;
        round.jira_me = jira_me;
        round.jira_updated = jira_updated;
        let lines = Self::acted(&mut round, &answers);
        for answer in &mut answers {
            if round.left_behind.contains(&answer.key) {
                answer.waits = Waits::SecondCheck;
            }
        }
        progress(Progress::Act { lines });
        Ok((read, names, answers))
    }
    #[cfg(feature = "plus")]
    fn check_with_jira(
        &self,
        ctx: &mut Ctx,
        logins: &Logins,
        now: i64,
        progress: &mut dyn FnMut(Progress),
    ) -> JiraAct {
        let round_me = prw_core::ticketboard::RoundMe::new();
        let round_updated = prw_core::ticketboard::RoundUpdated::new();
        let kept = prw_tickets::Check::read_kept(ctx.conn);
        let kept_keys = prw_tickets::Branches::open_keys(&kept.tickets);
        let initial_jira = prw_tickets::Check::login_for_round(self.parts.board());
        if initial_jira.is_ok() {
            progress(Progress::JiraStarted);
        }
        let dispatch = tracing::dispatcher::get_default(Clone::clone);
        let (step, fetched) = std::thread::scope(|scope| {
            let jira_task = initial_jira.map(|()| {
                let board = self.parts.board();
                let state_dir = &self.state_dir;
                let me_ref = &round_me;
                let updated_ref = &round_updated;
                let dispatch = dispatch.clone();
                scope.spawn(move || {
                    tracing::dispatcher::with_default(&dispatch, || {
                        prw_tickets::Check::fetch_for_round(
                            state_dir,
                            kept,
                            board,
                            Some(me_ref),
                            Some(updated_ref),
                            now,
                        )
                    })
                })
            });
            let step = self.read_save_act(
                ctx,
                logins,
                &kept_keys,
                Some(&round_me),
                Some(&round_updated),
                progress,
            );
            let fetched = match jira_task {
                Ok(task) => task
                    .join()
                    .unwrap_or_else(|_| prw_tickets::RoundFetch::Failed {
                        fail: prw_core::jira::Fail::Failed {
                            status: None,
                            line: "Jira check panicked".into(),
                        },
                        seconds: 0.0,
                    }),
                Err(early) => early,
            };
            (step, fetched)
        });
        JiraAct {
            step,
            fetched,
            round_me,
        }
    }
}

#[cfg(feature = "plus")]
struct JiraAct {
    step: Result<(Repos, usize, Vec<Answer>), Failure>,
    fetched: prw_tickets::RoundFetch,
    round_me: prw_core::ticketboard::RoundMe,
}

impl Check for Checker {
    fn check(&self, progress: &mut dyn FnMut(Progress)) -> Result<Report, Failure> {
        let mut conn = self.take_conn()?;
        let outcome = self.check_on(&mut conn, progress);
        match &outcome {
            Err(err) if err.store => {}
            _ => self.keep_conn(conn),
        }
        outcome
    }

    fn offline(&self) {
        if let Ok(mut conn) = self.take_conn() {
            let mut ctx = Ctx::new(
                &mut conn,
                &self.registry,
                &self.state_dir,
                &Settings::of(&self.state_dir),
            );
            prw_reviews::Act::offline(
                &mut ctx,
                &self.state_dir,
                self.parts.sessions(),
                self.parts.programs(),
            );
            self.keep_conn(conn);
        }
    }
}

#[cfg(test)]
#[path = "tests/checker.rs"]
mod tests;
