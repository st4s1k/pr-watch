#[cfg(feature = "plus")]
use std::collections::BTreeSet;
#[cfg(feature = "plus")]
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[cfg(feature = "plus")]
use prw_core::cli::provider::Provider;
use prw_core::config::Settings;
use prw_core::log::{self, OrLog};
#[cfg(not(feature = "plus"))]
use prw_pr::check::JiraStep;
use prw_pr::check::{Check, Progress, Report, Said};
use prw_pr::engine::{Answer, Ctx};
#[cfg(feature = "plus")]
use prw_pr::picture::Picture;
use prw_pr::pictures::Pictures;
use prw_pr::read::Repos;
#[cfg(feature = "plus")]
use prw_sessions::learned::RUN_NOTE;
#[cfg(feature = "plus")]
use prw_sessions::learnedpass::{LearnedBatch, LearnedPass};
use prw_store::check::{Place, Round};
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store::{Db, Store};
use prw_store::Role;
#[cfg(feature = "plus")]
use prw_tickets::ticket::Ticket;
use prw_types::failure::{usage, Failure};
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;

use crate::acts::Acts;
use crate::parts::BackendParts;

pub struct Checker {
    pub state_dir: StateDir,
    pub registry: Arc<Registry>,
    pub parts: Arc<dyn BackendParts>,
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
    pub fn default_registry() -> Registry {
        let mut registry = Registry::default();
        prw_pr::register(&mut registry);
        prw_tickets::register(&mut registry);
        prw_sessions::register(&mut registry);
        prw_reviews::register(&mut registry);
        registry
    }

    pub fn full_registry(parts: &Arc<dyn BackendParts>) -> Arc<Registry> {
        let mut registry = Self::default_registry();
        parts.own_steps(&mut registry);
        Self::register_steps(&mut registry, parts);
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
                prw_merge::Act::base(round, a.host(), a.host());
            });
            let a = Arc::clone(parts);
            registry.add_step(Place::Cards, move |round| {
                prw_fix::Held::mark(round, a.git());
            });
        }
        let a = Arc::clone(parts);
        registry.add_step(Place::Cards, move |round| {
            prw_reviews::Act::sweep_old_guard(round, a.host(), a.host());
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
                let board = a.board();
                prw_push::Act {
                    git: a.git(),
                    reads: a.host(),
                    writes: a.host(),
                    branches: a.host(),
                    account: a.host(),
                    sessions: a.sessions(),
                    programs: a.programs(),
                    jira: board.signed_in().then_some(board),
                }
                .run(round);
            });
            let a = Arc::clone(parts);
            registry.add_step(Place::Rebase, move |round| {
                let board = a.board();
                prw_rebase::Act {
                    git: a.git(),
                    reads: a.host(),
                    writes: a.host(),
                    branches: a.host(),
                    account: a.host(),
                    sessions: a.sessions(),
                    programs: a.programs(),
                    claude: a.claude(),
                    notifier: a.notifier(),
                    jira: board.signed_in().then_some(board),
                }
                .run(round);
            });
            let a = Arc::clone(parts);
            registry.add_step(Place::Fix, move |round| {
                let board = a.board();
                prw_fix::Act {
                    git: a.git(),
                    reads: a.host(),
                    writes: a.host(),
                    branches: a.host(),
                    account: a.host(),
                    sessions: a.sessions(),
                    programs: a.programs(),
                    claude: a.claude(),
                    notifier: a.notifier(),
                    jira: board.signed_in().then_some(board),
                }
                .run(round);
            });
        }
        let a = Arc::clone(parts);
        registry.add_step(Place::Reviews, move |round| {
            let board = a.board();
            prw_reviews::Act::run(
                round,
                &prw_reviews::RunParts {
                    reads: a.host(),
                    writes: a.host(),
                    branches: a.host(),
                    git: a.git(),
                    account: a.host(),
                    board: if cfg!(feature = "plus") {
                        board.signed_in().then_some(board)
                    } else {
                        None
                    },
                    sessions: a.sessions(),
                    programs: a.programs(),
                    claude: a.claude(),
                    notifier: a.notifier(),
                    include_mine: cfg!(feature = "plus"),
                },
            );
        });
        #[cfg(feature = "plus")]
        {
            let a = Arc::clone(parts);
            registry.add_step(Place::Merge, move |round| {
                let board = a.board();
                prw_merge::Act {
                    reads: a.host(),
                    writes: a.host(),
                    branches: a.host(),
                    account: a.host(),
                    git: a.git(),
                    sessions: a.sessions(),
                    programs: a.programs(),
                    claude: a.claude(),
                    notifier: a.notifier(),
                    jira: board.signed_in().then_some(board),
                }
                .run(round);
            });
            let a = Arc::clone(parts);
            registry.add_step(Place::After, move |round| {
                prw_tickets::told::sweep(round, a.sessions());
            });
        }
        let a = Arc::clone(parts);
        registry.add_step(Place::After, move |round| {
            prw_chat::sweep(round, a.sessions(), a.programs(), a.claude(), a.notifier());
        });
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
                        if let Ok(conn) = Self::open_for(&dir) {
                            Self::run_learned_batches_on(
                                &dir,
                                &conn,
                                parts.claude(),
                                &batches,
                                now,
                            );
                        }
                    });
                if spawned.is_err() {
                    for repo in &leased_repos {
                        Self::clear_run_note(round.conn, repo);
                    }
                }
            });
            let a = Arc::clone(parts);
            registry.add_step(Place::After, move |round| {
                let (Some(git), Some(branches), Some(reads)) = (a.git(), a.host(), a.host()) else {
                    return;
                };
                let board = a.board();
                prw_rebase::Reread {
                    state_dir: round.state_dir,
                    git,
                    branches,
                    reads,
                    sessions: a.sessions(),
                    programs: a.programs(),
                    claude: a.claude(),
                    notifier: a.notifier(),
                    jira: board.signed_in().then_some(board),
                }
                .run(round);
            });
        }
    }

    #[cfg(feature = "plus")]
    pub(crate) fn lease_learned_batches(
        conn: &Db,
        pictures: &[Picture],
        now: i64,
    ) -> Vec<LearnedBatch> {
        let mut collected: Vec<LearnedBatch> = pictures
            .iter()
            .filter_map(|picture| LearnedPass::collect(conn, picture))
            .collect();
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
    pub(crate) fn run_learned_batches_on(
        state_dir: &StateDir,
        conn: &Db,
        provider: &dyn Provider,
        batches: &[LearnedBatch],
        now: i64,
    ) {
        let repos: BTreeSet<&str> = batches.iter().map(|batch| batch.repo.as_str()).collect();
        for batch in batches {
            if let Err(why) = LearnedPass::run(state_dir, conn, provider, batch, now) {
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

    fn open_for(state_dir: &StateDir) -> Result<Db, Failure> {
        match Store::process_role() {
            Some(Role::App) => Store::open_app(state_dir),
            Some(role) => Store::open_cli(state_dir, role),
            None => Store::open_cli(state_dir, Role::TicketWorkflow),
        }
        .map_err(usage)
    }

    fn open(&self) -> Result<Db, Failure> {
        Self::open_for(&self.state_dir)
    }

    fn read(
        &self,
        ctx: &mut Ctx,
        repos: &[Repo],
        ticket_keys: &[prw_types::TicketKey],
    ) -> Result<Repos, Failure> {
        ctx.fold_old_rows(repos)?;
        #[cfg(feature = "plus")]
        Ticket::unpark_claimed(ctx.conn)?;
        let host = (!repos.is_empty()).then(|| self.parts.host()).flatten();
        Repos::read_with_keys(ctx, &self.state_dir, repos, host, ticket_keys)
    }

    fn cards(
        &self,
        ctx: &mut Ctx,
        repos: &[Repo],
        read: &mut Repos,
    ) -> Result<(usize, Vec<Answer>), Failure> {
        let reads = (!repos.is_empty()).then(|| self.parts.host()).flatten();
        read.finish(ctx, repos, reads);
        let names = keep::Keep::on(ctx.conn).put_names(&read.names, ctx.now)?;
        let answers = Pictures::of(&read.found).apply(ctx)?;
        let unread = read.unread_repos();
        let read_well = |repo: &Repo| !unread.iter().any(|(name, _)| name == repo.name.as_str());
        let looked: Vec<(String, bool)> = repos
            .iter()
            .map(|repo| (repo.name.to_string(), read_well(repo)))
            .collect();
        prw_reviews::FirstLook::mark(ctx, &self.state_dir, &looked, &read.seen, &read.found)?;
        Ok((names, answers))
    }

    fn acted(round: &mut Round, answers: &[Answer]) -> Vec<Said> {
        round.run(Place::Cards);
        round.run(Place::Before);
        let push = Self::said(round, Place::Push);
        let rebase = Self::said(round, Place::Rebase);
        round.run(Place::Fix);
        let reviews = Self::said(round, Place::Reviews);
        let merge = Self::said(round, Place::Merge);
        let queued = prw_reviews::Act::queued(&Ctx::of(round));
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

    fn read_cards_act(
        &self,
        ctx: &mut Ctx,
        repos: &[Repo],
        kept_keys: &[prw_types::TicketKey],
        jira_me: Option<&prw_core::ticketboard::RoundMe>,
        progress: &mut dyn FnMut(Progress),
    ) -> Result<(Repos, usize, Vec<Answer>), Failure> {
        let mut read = self.read(ctx, repos, kept_keys)?;
        progress(Progress::Read { repos: &read.timed });
        let (names, answers) = self.cards(ctx, repos, &mut read)?;
        progress(Progress::Cards {
            cards: read.found.len(),
        });
        let unread = read.unread_repos();
        let main_shas = &read.main_shas;
        let mut round = ctx.round(repos, &unread, &mut read.found);
        round.main_shas = main_shas;
        round.jira_me = jira_me;
        let lines = Self::acted(&mut round, &answers);
        progress(Progress::Act { lines });
        Ok((read, names, answers))
    }
}

impl Check for Checker {
    fn check(&self, progress: &mut dyn FnMut(Progress)) -> Result<Report, Failure> {
        let mut conn = self.open()?;
        let settings = Settings::of(&self.state_dir);
        let now = prw_types::clock::now();
        let repos = Repos::resolve_logins(&conn, settings.watched(), self.parts.host(), now);
        let mut ctx = Ctx::new(&mut conn, &self.registry, &self.state_dir, &settings);
        if !repos.is_empty() {
            self.parts.host_or().map_err(usage)?;
        }
        #[cfg(feature = "plus")]
        let (step_res, jira_prefetched, round_me) = {
            let round_me = prw_core::ticketboard::RoundMe::new();
            let kept = prw_tickets::Check::read_kept(ctx.conn);
            let kept_keys = prw_tickets::Branches::open_keys(&kept.tickets);
            let initial_jira = match self.parts.board().check_login() {
                Ok(()) => {
                    progress(Progress::JiraStarted);
                    Ok(())
                }
                Err(prw_core::jira::Fail::NoSite(_)) => {
                    Err(prw_tickets::RoundFetch::Skipped("not set up"))
                }
                Err(prw_core::jira::Fail::NoLogin(_)) => Err(prw_tickets::RoundFetch::Skipped(
                    "no Jira login: paste a token in Settings › Jira",
                )),
                Err(fail) => Err(prw_tickets::RoundFetch::Failed { fail, seconds: 0.0 }),
            };
            let dispatch = tracing::dispatcher::get_default(Clone::clone);
            let (step_res, jira_prefetched) = std::thread::scope(|scope| {
                let jira_task = match initial_jira {
                    Ok(()) => {
                        let board = self.parts.board();
                        let state_dir = &self.state_dir;
                        let kept_ref = &kept;
                        let me_ref = &round_me;
                        let dispatch = dispatch.clone();
                        Some(scope.spawn(move || {
                            tracing::dispatcher::with_default(&dispatch, || {
                                prw_tickets::Check::fetch_for_round(
                                    state_dir,
                                    kept_ref,
                                    board,
                                    Some(me_ref),
                                    now,
                                )
                            })
                        }))
                    }
                    Err(_) => None,
                };
                let step_res =
                    self.read_cards_act(&mut ctx, &repos, &kept_keys, Some(&round_me), progress);
                let jira_prefetched = match (jira_task, initial_jira) {
                    (Some(task), _) => {
                        task.join()
                            .unwrap_or_else(|_| prw_tickets::RoundFetch::Failed {
                                fail: prw_core::jira::Fail::Failed {
                                    status: None,
                                    line: "Jira check panicked".into(),
                                },
                                seconds: 0.0,
                            })
                    }
                    (None, Err(early)) => early,
                    (None, Ok(())) => prw_tickets::RoundFetch::Skipped("not set up"),
                };
                (step_res, jira_prefetched)
            });
            (step_res, jira_prefetched, round_me)
        };
        #[cfg(not(feature = "plus"))]
        let step_res = self.read_cards_act(&mut ctx, &repos, &[], None, progress);

        let (mut read, names, answers) = step_res?;
        let unread = read.unread_repos();
        let main_shas = &read.main_shas;
        let mut round = ctx.round(&repos, &unread, &mut read.found);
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
            };
            prw_tickets::Check {
                run: &self.parts.ticket_run(round.state_dir, None),
                now: round.now,
            }
            .run_with(
                round.registry,
                round.conn,
                self.parts.board(),
                Some(jira_prefetched),
                Some(&prefetched_branches),
                Some(&round_me),
            )
        };
        #[cfg(not(feature = "plus"))]
        let jira = JiraStep::skipped("reviews-only edition");
        round.run(Place::After);
        let report = read.report(repos.len(), names, answers, jira);
        Ok(report)
    }

    fn offline(&self) {
        if let Ok(mut conn) = self.open() {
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
        }
    }
}

#[cfg(test)]
#[path = "tests/checker.rs"]
mod tests;
