use std::sync::Arc;

use prw_core::config::Settings;
use prw_core::log;
use prw_pr::check::{Check, Progress, Report, Said};
use prw_pr::engine::{Answer, Ctx};
use prw_pr::pictures::Pictures;
use prw_pr::read::Repos;
use prw_store::check::{Place, Round};
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store::{Db, Store};
use prw_store::Role;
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
        Self::register_steps(&mut registry, parts);
        Arc::new(registry)
    }

    pub fn register_steps(registry: &mut Registry, parts: &Arc<dyn BackendParts>) {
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
        let a = Arc::clone(parts);
        registry.add_step(Place::Cards, move |round| {
            prw_reviews::Act::sweep_old_guard(round, a.host(), a.host());
        });
        registry.add_step(Place::Cards, prw_reviews::Reread::run);
        let a = Arc::clone(parts);
        registry.add_step(Place::Cards, move |round| {
            prw_cards::DeployRead::run(round, a.host(), a.host());
        });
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
                    board: board.signed_in().then_some(board),
                    sessions: a.sessions(),
                    programs: a.programs(),
                    claude: a.claude(),
                    notifier: a.notifier(),
                },
            );
        });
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

    fn open(&self) -> Result<Db, Failure> {
        match Store::process_role() {
            Some(Role::App) => Store::open_app(&self.state_dir),
            Some(role) => Store::open_cli(&self.state_dir, role),
            None => Store::open_cli(&self.state_dir, Role::TicketWorkflow),
        }
        .map_err(usage)
    }

    fn read(&self, ctx: &mut Ctx, repos: &[Repo]) -> Result<Repos, Failure> {
        ctx.fold_old_rows(repos)?;
        Ticket::unpark_claimed(ctx.conn)?;
        let host = (!repos.is_empty()).then(|| self.parts.host()).flatten();
        Repos::read(ctx, &self.state_dir, repos, host)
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
}

impl Check for Checker {
    fn check(&self, progress: &mut dyn FnMut(Progress)) -> Result<Report, Failure> {
        let mut conn = self.open()?;
        let settings = Settings::of(&self.state_dir);
        let repos = settings.watched_with_logins(self.parts.host());
        for repo in &repos {
            if let Some(me) = &repo.me {
                let _ = keep::Keep::on(&conn).note_put(
                    "github_login",
                    repo.host_or_default(),
                    me.as_str(),
                );
            }
        }
        let mut ctx = Ctx::new(&mut conn, &self.registry, &self.state_dir, &settings);
        if !repos.is_empty() {
            self.parts.host_or().map_err(usage)?;
        }
        let mut read = self.read(&mut ctx, &repos)?;
        progress(Progress::Read { repos: &read.timed });
        let (names, answers) = self.cards(&mut ctx, &repos, &mut read)?;
        progress(Progress::Cards {
            cards: read.found.len(),
        });
        let unread = read.unread_repos();
        let mut round = ctx.round(&repos, &unread, &mut read.found);
        let lines = Self::acted(&mut round, &answers);
        progress(Progress::Act { lines });
        let jira = prw_tickets::Check {
            state_dir: round.state_dir,
            sessions: self.parts.sessions(),
            programs: self.parts.programs(),
            claude: self.parts.claude(),
            notifier: self.parts.notifier(),
            git: self.parts.git(),
            branches: self.parts.host(),
            reads: self.parts.host(),
            now: round.now,
        }
        .run(round.registry, round.conn, self.parts.board());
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
