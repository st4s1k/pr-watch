use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use prw_cards::mergedlists::MergedLists;
use prw_cards::mineband::MineBand;
use prw_cards::minegroups::MineGroups;
use prw_cards::recent::Recent;
use prw_cards::reviewband::ReviewBand;
use prw_cards::reviewqueue::ReviewQueue;
use prw_cards::{Part, Which};
use prw_core::config::Settings;
use prw_core::laststatus::LastStatus;
use prw_core::log;
use prw_core::ticketboard::TicketBoard;
use prw_loop::Timing;
use prw_settings::fields;
use prw_settings::file::ConfigFile;
use prw_store::store::Connection;
use prw_types::clock;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::app::{App, Shared};
use crate::error::Read;
use crate::errorslice::ErrorSlice;
use crate::routes::Routes;

type Ask = Query<HashMap<String, String>>;

pub struct CardRoutes;

impl CardRoutes {
    pub fn routes() -> Router<App> {
        Router::new()
            .route("/api/status", get(Self::status))
            .route("/api/summary", get(Self::summary))
            .route("/api/my-prs", get(Self::my_prs))
            .route("/api/reviews", get(Self::reviews))
            .route("/api/queue", get(Self::queue))
            .route("/api/panel", get(Self::panel))
            .route("/api/merged", get(Self::merged))
            .route("/api/history", get(Self::history))
            .route("/api/recent", get(Self::recent))
            .route(
                "/api/map",
                get(|app: State<App>, ask: Ask| async move { Self::map(app, ask, Which::Pr) }),
            )
            .route(
                "/api/stages",
                get(|app: State<App>, ask: Ask| async move { Self::stages(app, ask) }),
            )
            .route(
                "/api/map/review",
                get(|app: State<App>, ask: Ask| async move { Self::reviewed(app, ask) }),
            )
            .route(
                "/api/map/diagram",
                get(|app: State<App>, ask: Ask| async move { Self::parted(app, ask) }),
            )
            .route(
                "/api/map/review/diagram",
                get(|app: State<App>| async move { Self::picture(app, Some(Part::Review)) }),
            )
    }

    fn failed(why: impl std::fmt::Display) -> Response {
        let said = json!({"error": "failed", "message": why.to_string()});
        (StatusCode::INTERNAL_SERVER_ERROR, Json(said)).into_response()
    }

    fn answered<E: std::fmt::Display>(read: Result<Value, E>) -> Response {
        read.map_or_else(Self::failed, |value| Json(value).into_response())
    }

    async fn status(State(app): State<App>) -> Response {
        Self::answered(Self::state(&app).await)
    }

    async fn my_prs(State(app): State<App>) -> Response {
        let now = clock::now();
        let state_dir = app.shared.state_dir.clone();
        let memory = app.shared.reader();
        let read = Self::state(&app).await.and_then(|answer| {
            let conn = memory?;
            let mut band = MineBand::window(&answer, now);
            if let Some(cards) = band["cards"].as_array_mut() {
                for card in cards.iter_mut() {
                    if let Some(ticket) = card["ticket"].as_str().filter(|t| !t.is_empty()) {
                        card["plan"] = json!(prw_tickets::Card::plan_criteria(&state_dir, ticket));
                    }
                }
            }
            let board = app.shared.parts.board();
            let asked = Self::asked(&state_dir, &conn, &band, board);
            MineGroups::stops(&mut band, &asked);
            band["groups"] = Self::groups(&band, &asked);
            Ok(json!({
                "band": band,
                "cover": prw_cards::cover::Cover::of(&answer, now),
                "watched": prw_cards::watched::Watched::of(&answer),
                "autoReview": answer["autoReview"]["enabled"].as_bool().unwrap_or(true),
                "jiraSignedIn": board.signed_in(),
            }))
        });
        Self::answered(read)
    }

    fn groups(band: &Value, asked: &Value) -> Value {
        let cards = band["cards"].as_array().map_or(&[][..], Vec::as_slice);
        MineGroups::of(cards, asked)
    }

    fn asked(
        state_dir: &StateDir,
        conn: &Connection,
        band: &Value,
        board: &dyn TicketBoard,
    ) -> Value {
        let cards = band["cards"].as_array().map_or(&[][..], Vec::as_slice);
        let tickets: Vec<&str> = cards
            .iter()
            .filter_map(|card| card["ticket"].as_str())
            .filter(|ticket| !ticket.is_empty())
            .collect();
        prw_tickets::Tab::groups_of(state_dir, conn, board, &tickets)
    }

    async fn reviews(State(app): State<App>) -> Response {
        let now = clock::now();
        let read = Self::state(&app).await.map(|answer| {
            json!({
                "band": ReviewBand::window(&answer, now),
                "cover": prw_cards::cover::Cover::of(&answer, now),
            })
        });
        Self::answered(read)
    }

    async fn queue(State(app): State<App>) -> Response {
        let now = clock::now();
        let read = Self::state(&app)
            .await
            .map(|answer| ReviewQueue::window(&answer, now));
        Self::answered(read)
    }

    async fn panel(State(app): State<App>) -> Response {
        let now = clock::now();
        Self::answered(
            Self::state(&app)
                .await
                .map(|answer| prw_cards::panel::Panel::of(&answer, now)),
        )
    }

    async fn merged(State(app): State<App>, Query(ask): Ask) -> Response {
        let now = clock::now();
        let read = Self::state(&app).await.map(|answer| {
            let repo = ask
                .get("repo")
                .map(String::as_str)
                .filter(|repo| !repo.is_empty());
            MergedLists::window(&answer, repo, now)
        });
        Self::answered(read)
    }

    async fn history(State(app): State<App>, Query(ask): Ask) -> Response {
        let open = ask
            .get("open")
            .is_some_and(|value| value == "1" || value == "true");
        let now = clock::now();
        let open_keys: std::collections::HashSet<String> = Self::state(&app)
            .await
            .ok()
            .map(|answer| {
                MineBand::window(&answer, now)["cards"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|card| card["key"].as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();
        let shared = Arc::clone(&app.shared);
        let read =
            tokio::task::spawn_blocking(move || Self::read_history(&shared, open, &open_keys, now))
                .await
                .map_err(Read::from)
                .and_then(|read| read);
        Self::answered(read)
    }

    fn read_history(
        shared: &Arc<Shared>,
        open: bool,
        open_keys: &std::collections::HashSet<String>,
        now: i64,
    ) -> Result<Value, Read> {
        let conn = shared.reader()?;
        let round = prw_loop::Steps::new(&shared.state_dir).shown()["startedAt"]
            .as_str()
            .and_then(clock::parse)
            .unwrap_or(0);
        let hosts = Settings::of(&shared.state_dir).hosts();
        let found = match shared.parts.account_or() {
            Ok(account) if open => prw_cards::historyfind::HistoryFind {
                conn: &conn,
                account,
                hosts: &hosts,
                round,
                now,
            }
            .run(true)?,
            _ => prw_cards::historyfind::HistoryFind::kept(&conn),
        };
        let links = prw_cards::prlinks::PrLinks(&conn).all()?;
        let read = prw_store::claimed::Claims(&conn).read();
        let groups = prw_cards::historygroups::HistoryGroups::of(
            &found,
            &links,
            read.as_ref(),
            open_keys,
            now,
        );
        if open {
            Self::link_history_behind(Arc::clone(shared), found, round);
        }
        Ok(groups)
    }

    fn link_history_behind(shared: Arc<Shared>, found: Value, round: i64) {
        std::thread::spawn(move || {
            let Ok(_turn) = shared.history_turn.try_lock() else {
                return;
            };
            let (Ok(conn), Ok(reads)) = (shared.reader(), shared.parts.reads_or()) else {
                return;
            };
            let link = prw_cards::historylink::HistoryLink {
                conn: &conn,
                reads,
                round,
            };
            if let Err(why) = link.run(&found) {
                log::action(&format!("history: {}", why.line));
            }
        });
    }

    async fn recent(State(app): State<App>, Query(ask): Ask) -> Response {
        let read = Self::state(&app).await.map(|answer| {
            let repo = ask
                .get("repo")
                .map(String::as_str)
                .filter(|repo| !repo.is_empty());
            let page = ask
                .get("page")
                .and_then(|page| page.parse().ok())
                .unwrap_or(1);
            Recent::page(&answer["timeline"], repo, page)
        });
        Self::answered(read)
    }

    pub async fn state(app: &App) -> Result<Value, Read> {
        let shared = Arc::clone(&app.shared);
        let read = tokio::task::spawn_blocking(move || Self::read_state(&shared))
            .await
            .map_err(Read::from)
            .and_then(|read| read);
        Self::add_update(app, read).await
    }

    pub fn read_state(shared: &Shared) -> Result<Value, Read> {
        let started = LastStatus::start();
        let conn = shared.reader()?;
        let mut answer = prw_cards::Status::of(&shared.state_dir, &conn, &shared.registry).json(
            clock::now(),
            shared.parts.account(),
            &|key| prw_tickets::LocalWork::passed(&shared.state_dir, key),
        )?;
        Self::add_header(shared, &conn, &mut answer);
        prw_sessions::page::Page::on_cards(&conn, &mut answer)?;
        prw_reviews::Runs::on_cards(&conn, &mut answer)?;
        prw_fix::thread::Lines::on_cards(
            &conn,
            &shared.state_dir,
            shared.parts.git(),
            shared.parts.branches(),
            clock::now(),
            &mut answer,
        )?;
        for pr in answer["myPrs"].as_array_mut().into_iter().flatten() {
            if let Some(ticket) = pr["ticket"].as_str().filter(|t| !t.is_empty()) {
                if let Some(claim) = prw_tickets::Claimer::card_of(&conn, ticket) {
                    pr["ticketClaim"] = claim;
                }
            }
        }
        prw_cards::minestate::on_cards(&mut answer, clock::now());
        shared.last.keep(started, &answer);
        Ok(answer)
    }

    pub fn add_header(shared: &Shared, conn: &Connection, answer: &mut Value) {
        let (state_dir, now) = (&shared.state_dir, clock::now());
        let (timing, minutes) = (Timing::read(state_dir), clock::local_minutes(now));
        let rules = fields::page();
        let mut watcher = shared.watcher.status();
        watcher["intervalRules"] =
            json!({"check": rules["check_interval"], "after": rules["after_hours_interval"]});
        answer["health"] = prw_loop::Facts::health(&watcher);
        answer["watcher"] = watcher;
        let today = prw_reviews::Day::started(conn, now).unwrap_or(0);
        answer["autoReview"] =
            ConfigFile::of(state_dir).auto_review(today, minutes, timing.after_hours());
        answer["background"] = prw_reviews::View::background(conn, state_dir);
        let mut running: Vec<String> = prw_sessions::page::Page::solving(conn)
            .map(|solving| solving.into_keys().collect())
            .unwrap_or_default();
        running.sort();
        answer["autoRebase"] = json!({"on": Settings::of(state_dir).auto_rebase(), "running": running, "summary": null});
        if let Some(errors) = ErrorSlice::of(conn).read(now) {
            answer["errors"] = errors["errors"].clone();
            answer["notices"] = errors["notices"].clone();
        }
        if let Ok(badge) = prw_sessions::view::View::of(shared.parts.sessions(), conn).badge() {
            answer["sessions"] = badge;
        }
        let ui = Routes::look_on(conn);
        answer["whatsNewSeen"] = ui["whatsNewSeen"].clone();
        answer["ui"] = ui;
        answer["bothProviders"] =
            json!(prw_core::cli::providers::Providers::new(state_dir).both_signed_in());
        answer["providerNote"] = Self::provider_note(shared, conn);
        answer["cliSource"] = json!(prw_core::cli::sourcewords::SourceWords::for_state(
            state_dir,
            &Settings::of(state_dir),
        ));
    }

    pub(crate) fn provider_note(shared: &Shared, conn: &Connection) -> Value {
        let state_dir = &shared.state_dir;
        let net = prw_core::cli::providers::Providers::new(state_dir);
        let signed: Vec<&str> = prw_core::cli::Cli::ALL
            .into_iter()
            .filter(|cli| net.login_state_for(*cli).is_none())
            .map(prw_core::cli::Cli::word)
            .collect();
        Self::provider_note_for(state_dir, conn, &signed, &|value| {
            let _ =
                shared.with_db(|w| prw_store::keep::Keep::on(w).serve_put("providers_seen", value));
        })
    }

    fn persist_first_cli(state_dir: &StateDir, word: &str) {
        let unset = Settings::of(state_dir)
            .setting("sessions")
            .get("cli")
            .and_then(Value::as_str)
            .and_then(prw_core::cli::Cli::parse)
            .is_none();
        if unset && prw_core::cli::Cli::parse(word).is_some() {
            let _ = prw_settings::apply::Apply::of(state_dir).set(
                "sessions.cli",
                &json!(word),
                "first signed-in provider",
            );
        }
    }

    pub(crate) fn provider_note_for(
        state_dir: &StateDir,
        conn: &Connection,
        signed: &[&str],
        save_seen: &dyn Fn(&str),
    ) -> Value {
        let kept = prw_store::keep::Keep::on(conn)
            .serve_get("providers_seen")
            .ok()
            .flatten()
            .and_then(|raw| serde_json::from_str::<Value>(&raw).ok());
        match kept {
            None => {
                if !signed.is_empty() {
                    if let [first] = signed {
                        if prw_core::cli::Cli::parse(first).is_some_and(|cli| {
                            cli != prw_core::cli::Cli::picked(&Settings::of(state_dir))
                        }) {
                            Self::persist_first_cli(state_dir, first);
                        }
                    }
                    let note = json!({"seen": signed, "dismissed": signed.len() > 1});
                    save_seen(&note.to_string());
                }
                Value::Null
            }
            Some(note) => {
                if note["dismissed"] == true || signed.len() < 2 {
                    return Value::Null;
                }
                let seen: Vec<&str> = note["seen"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .collect();
                if let [first] = seen.as_slice() {
                    Self::persist_first_cli(state_dir, first);
                }
                let new_cli = prw_core::cli::Cli::ALL
                    .into_iter()
                    .find(|cli| !seen.contains(&cli.word()));
                let Some(other) = new_cli else {
                    return Value::Null;
                };
                let default_cli = prw_core::cli::Cli::picked(&Settings::of(state_dir));
                let default = if default_cli == other {
                    other.other()
                } else {
                    default_cli
                };
                json!({"other": other.name(), "default": default.name()})
            }
        }
    }

    pub async fn put_state(app: &App, answer: &mut Value) {
        match Self::state(app).await {
            Ok(state) => answer["status"] = state,
            Err(_) => {
                answer.as_object_mut().map(|map| map.remove("status"));
            }
        }
    }

    async fn add_update(app: &App, read: Result<Value, Read>) -> Result<Value, Read> {
        let (dir, parts) = (app.shared.state_dir.clone(), Arc::clone(&app.shared.parts));
        let update = tokio::task::spawn_blocking(move || {
            prw_updates::Updates::of(
                &dir,
                parts.git(),
                parts.branches(),
                parts.programs(),
                parts.notifier(),
            )
            .status()
        })
        .await;
        read.map(|mut answer| {
            answer["update"] = update.unwrap_or(Value::Null);
            answer
        })
    }

    async fn add_offer(app: &App, read: Result<Value, Read>) -> Result<Value, Read> {
        let (dir, parts) = (app.shared.state_dir.clone(), Arc::clone(&app.shared.parts));
        let update = tokio::task::spawn_blocking(move || {
            prw_updates::Updates::of(
                &dir,
                parts.git(),
                parts.branches(),
                parts.programs(),
                parts.notifier(),
            )
            .status()
        })
        .await;
        read.map(|mut answer| {
            let offered = update
                .ok()
                .filter(|info| info["behind"].as_u64().unwrap_or(0) > 0)
                .map(|info| info["newVersion"].clone());
            answer["update"] = offered.unwrap_or(Value::Null);
            answer
        })
    }

    async fn summary(State(app): State<App>) -> Response {
        let shared = Arc::clone(&app.shared);
        let read = tokio::task::spawn_blocking(move || {
            shared.reader().and_then(|conn| {
                prw_cards::Status::of(&shared.state_dir, &conn, &shared.registry)
                    .summary()
                    .map_err(Read::from)
            })
        })
        .await
        .map_err(Read::from)
        .and_then(|read| read);
        Self::answered(Self::add_offer(&app, read).await)
    }

    fn reviewed(State(app): State<App>, Query(ask): Ask) -> Response {
        Self::answered_map(Self::review_read(&app, &ask))
    }

    fn review_read(app: &App, ask: &HashMap<String, String>) -> Result<Option<Value>, Read> {
        let shared = &app.shared;
        let number = ask
            .get("number")
            .and_then(|n| n.parse().ok())
            .unwrap_or_default();
        let key = ask
            .get("repo")
            .and_then(|repo| repo.parse().ok())
            .map_or_else(|| PrKey::empty(number), |repo| PrKey::new(repo, number))
            .to_string();
        shared.reader().and_then(|conn| {
            prw_cards::Card::all_in(&conn, &shared.registry, &shared.state_dir)
                .and_then(|cards| {
                    let card = cards.iter().find(|card| card.key == key);
                    card.map(|card| prw_cards::ReviewMap::new(card).json(&conn, &cards))
                        .transpose()
                })
                .map_err(Read::from)
        })
    }

    fn map(State(app): State<App>, Query(ask): Ask, which: Which) -> Response {
        Self::answered_map(Self::map_read(&app, &ask, which))
    }

    fn stages(State(app): State<App>, Query(ask): Ask) -> Response {
        let shared = &app.shared;
        let map = if ask.contains_key("review") {
            Self::review_read(&app, &ask)
        } else {
            Self::map_read(&app, &ask, Which::Pr)
        };
        let read = map.map(|map| {
            map.and_then(|map| prw_cards::Stages::of(&map, &shared.registry, clock::now()))
        });
        Self::answered_map(read)
    }

    fn map_read(
        app: &App,
        ask: &HashMap<String, String>,
        which: Which,
    ) -> Result<Option<Value>, Read> {
        let shared = &app.shared;
        let (key, which) = if let Some(ticket) = ask.get("ticket") {
            (ticket.clone(), Which::Ticket)
        } else {
            let number = ask
                .get("number")
                .and_then(|n| n.parse().ok())
                .unwrap_or_default();
            let key = ask
                .get("repo")
                .and_then(|repo| repo.parse().ok())
                .map_or_else(|| PrKey::empty(number), |repo| PrKey::new(repo, number))
                .to_string();
            (key, which)
        };
        shared.reader().and_then(|conn| {
            if let Some(story) = ask
                .get("ticket")
                .and_then(|ticket| (prw_tickets::StoryMap { story: ticket }).of(&conn))
            {
                return Ok(Some(story));
            }
            let stopped = matches!(which, Which::Ticket)
                && prw_tickets::Button {
                    conn: &conn,
                    key: &key,
                }
                .stopped(&shared.state_dir);
            which
                .map(&conn, &shared.registry, &key, stopped)
                .map_err(Read::from)
        })
    }

    fn answered_map(read: Result<Option<Value>, Read>) -> Response {
        match read {
            Ok(Some(found)) => Json(found).into_response(),
            Ok(None) => (
                StatusCode::NOT_FOUND,
                Json(json!({"ok": false, "message": "Nothing is kept for this PR."})),
            )
                .into_response(),
            Err(why) => Self::failed(why),
        }
    }

    fn parted(app: State<App>, Query(ask): Ask) -> Response {
        Self::picture(
            app,
            Part::named(ask.get("part").map_or("pr", String::as_str)),
        )
    }

    fn picture(State(app): State<App>, part: Option<Part>) -> Response {
        match part.and_then(|part| part.diagram(&app.shared.registry)) {
            Some((svg, css)) => Json(json!({"ok": true, "svg": svg, "css": css})).into_response(),
            None => (
                StatusCode::BAD_REQUEST,
                Json(json!({"ok": false, "message": "No such part."})),
            )
                .into_response(),
        }
    }
}

#[cfg(test)]
#[path = "tests/cards.rs"]
mod tests;
