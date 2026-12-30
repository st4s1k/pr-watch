use prw_answers::merged::MergedAnswer;
use prw_answers::myprs::{Band, MyPrs};
use prw_answers::panel::PanelAnswer;
use prw_answers::queue::QueueAnswer;
use prw_answers::recent::{RecentAnswer, RecentAsk};
use prw_answers::refusal::Refusal;
use prw_answers::reviews::Reviews;
use prw_answers::slices::ErrorsSlice;
use prw_answers::updates::UpdateStatus;
use prw_cards::mergedlists::MergedLists;
#[cfg(feature = "plus")]
use prw_cards::mineband::MineBand;
#[cfg(feature = "plus")]
use prw_cards::minegroups::MineGroups;
use prw_cards::recent::Recent;
use prw_cards::reviewband::ReviewBand;
use prw_cards::reviewqueue::ReviewQueue;
use prw_cards::{AutoRebase, OwnCard, PageHeader, PageState, ProviderNote, RepoState};
use prw_core::config::Settings;
use prw_core::log::OrLog;
use prw_core::ticketboard::TicketBoard;
use prw_loop::Timing;
use prw_sessions::waitmarks::WaitMarks;
use prw_settings::file::ConfigFile;
use prw_store::power::Power;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::loads::{Load, Loads};
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::error::Read;
use crate::errorslice::ErrorSlice;
use crate::keepwrites::ServePut;
use crate::lookpress::LookPress;
use crate::panelicon::PanelIcon;
use crate::parts::BackendParts;
use crate::runtime::AppRuntime;
use crate::slices::SliceStore;
use crate::statecache::StateCache;

struct Window<'a> {
    watcher: &'a prw_loop::Watcher,
    save_seen: &'a dyn Fn(&str),
}

pub struct CardRoutes;

impl CardRoutes {
    pub fn update_status(state_dir: &StateDir, parts: &dyn BackendParts) -> UpdateStatus {
        prw_updates::Updates::of(
            state_dir,
            parts.git(),
            parts.feed(),
            parts.programs(),
            parts.notifier(),
        )
        .status_typed()
    }

    pub fn status_typed(
        state_dir: &StateDir,
        registry: &Registry,
        parts: &dyn BackendParts,
        runtime: Option<&AppRuntime>,
    ) -> Result<Value, Refusal> {
        Self::status(state_dir, registry, parts, runtime)
            .map_err(|why| Refusal::failed(why.to_string()))
    }

    fn status(
        state_dir: &StateDir,
        registry: &Registry,
        parts: &dyn BackendParts,
        runtime: Option<&AppRuntime>,
    ) -> Result<Value, Read> {
        let conn = prw_store::store::Store::open_read(&state_dir.db())?;
        let errors = ErrorSlice::of(&conn).read(clock::now());
        let (state, _) =
            Self::state_given_errors(state_dir, &conn, registry, parts, runtime, errors.as_ref())?;
        let mut answer = state.json();
        Self::add_status_extras(&conn, parts, errors.as_ref(), &mut answer);
        Ok(answer)
    }

    fn add_status_extras(
        conn: &Db,
        parts: &dyn BackendParts,
        errors: Option<&ErrorsSlice>,
        answer: &mut Value,
    ) {
        if let Some(errors) = errors {
            answer["notices"] = json!(errors.notices);
        }
        if let Ok(badge) = prw_sessions::view::View::of(parts.sessions(), conn).badge() {
            answer["sessions"] = badge;
        }
        let ui = LookPress::look_on(conn);
        answer["whatsNewSeen"] = ui["whatsNewSeen"].clone();
        answer["ui"] = ui;
    }

    #[cfg(not(feature = "plus"))]
    pub fn my_prs_from(
        _state_dir: &StateDir,
        _conn: &Db,
        _board: &dyn TicketBoard,
        header: &PageHeader,
        repos: &[RepoState],
        _my_prs: &[OwnCard],
        now: i64,
    ) -> MyPrs {
        MyPrs {
            band: Band::default(),
            cover: prw_cards::cover::Cover::typed(header, repos, now),
            watched: prw_cards::watched::Watched::typed(repos),
            auto_review: header.auto_review.enabled,
            jira_signed_in: false,
            config_stamp: String::new(),
        }
    }

    #[cfg(feature = "plus")]
    pub fn my_prs_from(
        state_dir: &StateDir,
        conn: &Db,
        board: &dyn TicketBoard,
        header: &PageHeader,
        repos: &[RepoState],
        my_prs: &[OwnCard],
        now: i64,
    ) -> MyPrs {
        let mut band = MineBand::window(header, my_prs, now);
        for card in &mut band.cards {
            if let Some(ticket) = card.ticket.as_deref().filter(|t| !t.is_empty()) {
                card.plan = prw_tickets::Card::plan_criteria(state_dir, ticket);
            }
        }
        let asked = Self::asked(state_dir, conn, &band, board);
        MineGroups::stops(&mut band.cards, &asked);
        band.groups = MineGroups::of(&band.cards, &asked);
        MyPrs {
            band,
            cover: prw_cards::cover::Cover::typed(header, repos, now),
            watched: prw_cards::watched::Watched::typed(repos),
            auto_review: header.auto_review.enabled,
            jira_signed_in: !board.nothing_saved(),
            config_stamp: String::new(),
        }
    }

    pub fn my_prs_typed(
        state_dir: &StateDir,
        registry: &Registry,
        parts: &dyn BackendParts,
        runtime: Option<&AppRuntime>,
    ) -> Result<MyPrs, Refusal> {
        let now = clock::now();
        let (conn, answer) = Self::read_state(state_dir, registry, parts, runtime)
            .map_err(|why| Refusal::failed(why.to_string()))?;
        let my_prs = Self::my_prs_from(
            state_dir,
            &conn,
            parts.board(),
            &answer.header,
            &answer.repos,
            &answer.my_prs,
            now,
        );
        Ok(SliceStore::stamp_my_prs(state_dir, my_prs))
    }

    #[cfg(feature = "plus")]
    fn asked(state_dir: &StateDir, conn: &Db, band: &Band, board: &dyn TicketBoard) -> Value {
        let tickets: Vec<&str> = band
            .cards
            .iter()
            .filter_map(|card| card.ticket.as_deref())
            .filter(|ticket| !ticket.is_empty())
            .collect();
        prw_tickets::Tab::groups_of(state_dir, conn, board, &tickets)
    }

    pub fn reviews_typed(
        state_dir: &StateDir,
        registry: &Registry,
        parts: &dyn BackendParts,
        runtime: Option<&AppRuntime>,
    ) -> Result<Reviews, Refusal> {
        let now = clock::now();
        let (_, answer) = Self::read_state(state_dir, registry, parts, runtime)
            .map_err(|why| Refusal::failed(why.to_string()))?;
        Ok(Reviews {
            band: ReviewBand::window(&answer.header, &answer.repos, now),
            cover: prw_cards::cover::Cover::typed(&answer.header, &answer.repos, now),
        })
    }

    pub fn queue_typed(
        state_dir: &StateDir,
        registry: &Registry,
        parts: &dyn BackendParts,
        runtime: Option<&AppRuntime>,
    ) -> Result<QueueAnswer, Refusal> {
        let now = clock::now();
        let (_, answer) = Self::read_state(state_dir, registry, parts, runtime)
            .map_err(|why| Refusal::failed(why.to_string()))?;
        Ok(ReviewQueue::window_for(
            &answer.header,
            &answer.repos,
            &answer.my_prs,
            now,
            cfg!(feature = "plus"),
        ))
    }

    pub fn panel_typed(
        state_dir: &StateDir,
        registry: &Registry,
        parts: &dyn BackendParts,
        runtime: Option<&AppRuntime>,
    ) -> Result<PanelAnswer, Refusal> {
        let now = clock::now();
        let (_, answer, update) = Self::read_state_with_update(state_dir, registry, parts, runtime)
            .map_err(|why| Refusal::failed(why.to_string()))?;
        Ok(prw_cards::panel::Panel::of_typed(
            &answer.header,
            &answer.repos,
            &answer.my_prs,
            &update,
            now,
            cfg!(feature = "plus"),
        ))
    }

    pub fn panel_icon(
        runtime: &AppRuntime,
        conn: &Db,
        errors: Option<&ErrorsSlice>,
        now: i64,
    ) -> PanelAnswer {
        PanelIcon::read(runtime, conn, errors, now)
    }

    pub fn merged_typed(
        state_dir: &StateDir,
        registry: &Registry,
        parts: &dyn BackendParts,
        runtime: Option<&AppRuntime>,
        repo: Option<&str>,
    ) -> Result<MergedAnswer, Refusal> {
        let now = clock::now();
        let repo = repo.filter(|repo| !repo.is_empty());
        if let Some(merged) = runtime.and_then(|rt| rt.fresh_slices()?.merged_source.clone()) {
            return Ok(MergedLists::of_typed(&merged, repo, now));
        }
        let (_, state) = Self::read_state(state_dir, registry, parts, runtime)
            .map_err(|why| Refusal::failed(why.to_string()))?;
        Ok(MergedLists::of_typed(&state.merged, repo, now))
    }

    pub fn recent_typed(
        state_dir: &StateDir,
        registry: &Registry,
        parts: &dyn BackendParts,
        runtime: Option<&AppRuntime>,
        ask: &RecentAsk,
    ) -> Result<RecentAnswer, Refusal> {
        let repo = ask.repo.as_deref().filter(|repo| !repo.is_empty());
        if let Some(slices) = runtime.and_then(AppRuntime::fresh_slices) {
            if let Some(timeline) = slices.timeline.as_deref() {
                return Ok(Recent::page(timeline, repo, ask.page));
            }
        }
        let (_, answer) = Self::read_state(state_dir, registry, parts, runtime)
            .map_err(|why| Refusal::failed(why.to_string()))?;
        Ok(Recent::page(&answer.timeline, repo, ask.page))
    }

    pub fn summary_typed(
        state_dir: &StateDir,
        registry: &Registry,
        parts: &dyn BackendParts,
    ) -> Result<Value, Refusal> {
        let mut answer = prw_store::store::Store::open_read(&state_dir.db())
            .map_err(Read::from)
            .and_then(|conn| {
                prw_cards::Status::of(state_dir, &conn, registry)
                    .summary()
                    .map_err(Read::from)
            })
            .map_err(|why| Refusal::failed(why.to_string()))?;
        answer["manual"] =
            json!(Timing::read(state_dir).manual(clock::local_minutes(clock::now())));
        let update = Self::update_status(state_dir, parts);
        let new_ver = (update.behind > 0).then_some(update.new_version).flatten();
        answer["update"] = new_ver.map_or(Value::Null, Value::String);
        Ok(answer)
    }

    pub fn read_state(
        state_dir: &StateDir,
        registry: &Registry,
        parts: &dyn BackendParts,
        runtime: Option<&AppRuntime>,
    ) -> Result<(Db, PageState), Read> {
        let (conn, answer, _) = Self::read_state_with_update(state_dir, registry, parts, runtime)?;
        Ok((conn, answer))
    }

    pub fn read_state_with_update(
        state_dir: &StateDir,
        registry: &Registry,
        parts: &dyn BackendParts,
        runtime: Option<&AppRuntime>,
    ) -> Result<(Db, PageState, UpdateStatus), Read> {
        let conn = prw_store::store::Store::open_read(&state_dir.db())?;
        let errors = ErrorSlice::of(&conn).read(clock::now());
        let (answer, update) =
            Self::state_given_errors(state_dir, &conn, registry, parts, runtime, errors.as_ref())?;
        Ok((conn, answer, update))
    }

    fn state_given_errors(
        state_dir: &StateDir,
        conn: &Db,
        registry: &Registry,
        parts: &dyn BackendParts,
        runtime: Option<&AppRuntime>,
        errors: Option<&ErrorsSlice>,
    ) -> Result<(PageState, UpdateStatus), Read> {
        if let Some(rt) = runtime {
            return Self::state_on_with_update(rt, conn, errors);
        }
        let mut answer = Self::read_state_parts(state_dir, conn, registry, parts, errors, None)?;
        let update = Self::attach_update(state_dir, parts, &mut answer);
        Ok((answer, update))
    }

    pub fn read_state_without_window(
        state_dir: &StateDir,
        conn: &Db,
        registry: &Registry,
        parts: &dyn BackendParts,
    ) -> Result<PageState, Read> {
        conn.read_step(|| {
            let errors = ErrorSlice::of(conn).read(clock::now());
            Self::read_state_parts(state_dir, conn, registry, parts, errors.as_ref(), None)
        })
    }

    pub fn state_on_with_update(
        runtime: &AppRuntime,
        conn: &Db,
        errors: Option<&ErrorsSlice>,
    ) -> Result<(PageState, UpdateStatus), Read> {
        let save_seen = |value: &str| {
            let seen = ServePut {
                name: "providers_seen",
                value: value.to_string(),
            };
            runtime
                .write_blocking_quiet(seen)
                .map(|kept| kept.or_log("providers seen"))
                .or_log("providers seen");
        };
        let mut answer = Self::read_state_parts(
            &runtime.state_dir,
            conn,
            &runtime.registry,
            &*runtime.parts,
            errors,
            Some(&Window {
                watcher: &runtime.watcher,
                save_seen: &save_seen,
            }),
        )?;
        let update = Self::attach_update(&runtime.state_dir, &*runtime.parts, &mut answer);
        Ok((answer, update))
    }

    fn attach_update(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        answer: &mut PageState,
    ) -> UpdateStatus {
        let raw = prw_updates::Updates::of(
            state_dir,
            parts.git(),
            parts.feed(),
            parts.programs(),
            parts.notifier(),
        )
        .status();
        let update = UpdateStatus::from_json(&raw);
        answer.update = Some(raw);
        update
    }

    fn read_state_parts(
        state_dir: &StateDir,
        conn: &Db,
        registry: &Registry,
        parts: &dyn BackendParts,
        errors: Option<&ErrorsSlice>,
        window: Option<&Window>,
    ) -> Result<PageState, Read> {
        let now = clock::now();
        Loads::note(Load::State);
        conn.read_step(|| {
            let mut answer = StateCache::get_or_build(state_dir, conn, || {
                prw_cards::Status::of(state_dir, conn, registry)
                    .json(now, parts.host(), &|key| {
                        prw_tickets::LocalWork::passed(state_dir, key)
                    })
                    .map_err(Read::from)
            })?;
            answer.now = now;
            Self::add_header(state_dir, conn, errors, window, &mut answer.header);
            let marks = WaitMarks::live(state_dir);
            let sessions = prw_sessions::page::Page::session_cards(conn, &marks)?;
            for repo in &mut answer.repos {
                for pr in &mut repo.prs {
                    let key = pr.key();
                    let background_session = pr
                        .note
                        .background
                        .as_ref()
                        .map(|bg| bg.session.as_deref().unwrap_or_default());
                    pr.sessions = sessions.for_pr(&key, background_session);
                    let reviewing = pr.reviewing();
                    let ending = pr
                        .note
                        .background
                        .as_ref()
                        .is_some_and(|bg| bg.activity.ending);
                    let has_past = pr.sessions.past.is_some();
                    pr.run = prw_reviews::Runs::for_pr(
                        conn,
                        &key,
                        reviewing,
                        ending,
                        has_past,
                        prw_reviews::RunSide::Theirs,
                    )?;
                }
            }
            Self::attach_my_prs(state_dir, conn, parts, &marks, &sessions, now, &mut answer)?;
            Ok(answer)
        })
    }

    fn attach_my_prs(
        state_dir: &StateDir,
        conn: &Db,
        parts: &dyn BackendParts,
        marks: &WaitMarks,
        sessions: &prw_sessions::page::SessionCards,
        now: i64,
        answer: &mut PageState,
    ) -> Result<(), Read> {
        let thread_pass =
            prw_fix::thread::ThreadPass::open(conn, state_dir, parts.git(), parts.host(), marks)?;
        let claim_sessions = prw_tickets::Claimer::sessions_cache();
        for pr in &mut answer.my_prs {
            let key = pr.key();
            let background_session = pr
                .note
                .background
                .as_ref()
                .map(|bg| bg.session.as_deref().unwrap_or_default());
            pr.sessions = sessions.for_pr(&key, background_session);
            if let Some(who) = pr.sessions.solve.as_ref().map(|s| s.who.clone()) {
                pr.apply_solver(&who);
            }
            let reviewing = pr.reviewing();
            let ending = pr
                .note
                .background
                .as_ref()
                .is_some_and(|bg| bg.activity.ending);
            let has_past = pr.sessions.past.is_some();
            pr.run = prw_reviews::Runs::for_pr(
                conn,
                &key,
                reviewing,
                ending,
                has_past,
                prw_reviews::RunSide::Mine,
            )?;
            let findings = pr
                .review
                .as_ref()
                .map_or(&[][..], |r| r.findings.as_slice());
            let input = prw_fix::thread::OwnThreadInput {
                key: &key,
                number: pr.number,
                ticket: pr.ticket.as_deref(),
                branch: &pr.branch,
                head: &pr.head,
                staged: pr.own_flags.staged,
                why: &pr.why,
                state: pr.state,
                findings,
                comments: &pr.from_reviewers.threads,
            };
            pr.thread = Some(thread_pass.for_pr(now, &input)?);
            pr.ticket_claim = pr
                .ticket
                .as_deref()
                .and_then(|ticket| prw_tickets::Claimer::for_ticket(conn, ticket, &claim_sessions));
        }
        prw_cards::minestate::attach(&answer.header, &mut answer.my_prs, now);
        Ok(())
    }

    fn offline_watcher_status(state_dir: &StateDir) -> prw_answers::watcher::WatcherState {
        let now = clock::now();
        let (timing, minutes) = (Timing::read(state_dir), clock::local_minutes(now));
        prw_loop::Facts {
            off: Power::of(state_dir).is_off(),
            checking: false,
            paused: None,
            tried: None,
            last: None,
            checks: 0,
        }
        .watcher(state_dir, &timing, minutes, now)
    }

    fn add_header(
        state_dir: &StateDir,
        conn: &Db,
        errors: Option<&ErrorsSlice>,
        window: Option<&Window>,
        header: &mut PageHeader,
    ) {
        let now = clock::now();
        let (timing, minutes) = (Timing::read(state_dir), clock::local_minutes(now));
        let watcher = window.map_or_else(
            || Self::offline_watcher_status(state_dir),
            |window| window.watcher.status(),
        );
        header.health = prw_loop::Facts::health(&watcher);
        header.watcher = watcher;
        let today = prw_reviews::Day::started(conn, now).unwrap_or(0);
        header.auto_review =
            ConfigFile::of(state_dir).auto_review(today, minutes, timing.after_hours());
        header.background = prw_reviews::View::background(conn, state_dir);
        let mut running: Vec<String> = prw_sessions::page::Page::solving(conn)
            .map(|solving| solving.into_keys().collect())
            .unwrap_or_default();
        running.sort();
        header.auto_rebase = AutoRebase {
            on: Settings::of(state_dir).auto_rebase(),
            running,
        };
        header.errors = errors.map(|slice| slice.errors.clone());
        header.providers.both =
            prw_core::cli::providers::Providers::new(state_dir).both_signed_in();
        header.providers.note = Self::provider_note(state_dir, conn, &|seen| {
            if let Some(window) = window {
                (window.save_seen)(seen);
            }
        });
        header.providers.cli_source = prw_core::cli::sourcewords::SourceWords::for_state(
            state_dir,
            &Settings::of(state_dir),
            &|kind, pick| {
                prw_sessions::handover::Handover::starts_on(conn, state_dir, pick, kind, now)
            },
        );
        header.plus_migration = !cfg!(feature = "plus")
            && prw_types::System::current() == prw_types::System::Mac
            && prw_updates::Migration::uses_plus_features(state_dir, Some(conn))
            && !prw_updates::Migration::is_dismissed(conn);
    }

    pub(crate) fn provider_note(
        state_dir: &StateDir,
        conn: &Db,
        save_seen: &dyn Fn(&str),
    ) -> Option<ProviderNote> {
        let net = prw_core::cli::providers::Providers::new(state_dir);
        let standings = prw_core::cli::Cli::ALL.map(|cli| (cli, net.standing_for(cli)));
        if standings
            .iter()
            .any(|(_, standing)| *standing == prw_core::cli::standing::Standing::Unknown)
        {
            return None;
        }
        let signed: Vec<&str> = standings
            .iter()
            .filter(|(_, standing)| standing.is_in())
            .map(|(cli, _)| cli.word())
            .collect();
        Self::provider_note_for(state_dir, conn, &signed, save_seen)
    }

    pub(crate) fn provider_note_for(
        state_dir: &StateDir,
        conn: &Db,
        signed: &[&str],
        save_seen: &dyn Fn(&str),
    ) -> Option<ProviderNote> {
        let kept = match prw_store::keep::Keep::on(conn).serve_get("providers_seen") {
            Ok(kept) => kept,
            Err(why) => {
                prw_core::log::action(&format!("AI tools note: could not read it: {why}"));
                return None;
            }
        };
        let note = kept.map(|raw| {
            serde_json::from_str::<Value>(&raw).unwrap_or_else(|_| json!({"dismissed": true}))
        });
        match note {
            None => {
                if !signed.is_empty() {
                    if let [first] = signed {
                        if prw_core::cli::Cli::parse(first).is_some_and(|cli| {
                            cli != prw_core::cli::Cli::picked(&Settings::of(state_dir))
                        }) {
                            prw_settings::apply::Apply::of(state_dir).persist_first_cli(first);
                        }
                    }
                    let note = json!({"seen": signed, "dismissed": signed.len() > 1});
                    save_seen(&note.to_string());
                }
                None
            }
            Some(note) => {
                if note["dismissed"] == true || signed.len() < 2 {
                    return None;
                }
                let seen: Vec<&str> = note["seen"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .collect();
                if let [first] = seen.as_slice() {
                    prw_settings::apply::Apply::of(state_dir).persist_first_cli(first);
                }
                let new_cli = prw_core::cli::Cli::ALL
                    .into_iter()
                    .find(|cli| !seen.contains(&cli.word()));
                let other = new_cli?;
                let default_cli = prw_core::cli::Cli::picked(&Settings::of(state_dir));
                let default = if default_cli == other {
                    other.other()
                } else {
                    default_cli
                };
                Some(ProviderNote {
                    other: other.name().to_string(),
                    default: default.name().to_string(),
                })
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/cards.rs"]
pub(crate) mod tests;
