use prw_core::branches::Branches;
use prw_core::git::Git;
use prw_core::gitcli::GitCli;
use prw_core::github::Github;
use prw_core::notify::HostNotifier;
use prw_core::programs::HostPrograms;
use prw_core::session::sessionhost::SessionHost;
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
use prw_core::clock;
use prw_core::config::Settings;
use prw_core::laststatus::LastStatus;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_loop::Timing;
use prw_settings::fields;
use prw_settings::file::ConfigFile;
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
            let asked = Self::asked(&state_dir, &conn, &band);
            MineGroups::stops(&mut band, &asked);
            band["groups"] = Self::groups(&band, &asked);
            Ok(json!({
                "band": band,
                "cover": prw_cards::cover::Cover::of(&answer, now),
                "watched": prw_cards::watched::Watched::of(&answer),
                "jiraSignedIn": prw_core::jira::Jira::signed_in(&state_dir),
            }))
        });
        Self::answered(read)
    }

    fn groups(band: &Value, asked: &Value) -> Value {
        let cards = band["cards"].as_array().map_or(&[][..], Vec::as_slice);
        MineGroups::of(cards, asked)
    }

    fn asked(state_dir: &StateDir, conn: &Connection, band: &Value) -> Value {
        let cards = band["cards"].as_array().map_or(&[][..], Vec::as_slice);
        let tickets: Vec<&str> = cards
            .iter()
            .filter_map(|card| card["ticket"].as_str())
            .filter(|ticket| !ticket.is_empty())
            .collect();
        prw_tickets::Tab::groups_of(state_dir, conn, &tickets)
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
        let mut answer =
            prw_cards::status(&shared.state_dir, &conn, &shared.registry, clock::now())?;
        Self::add_header(shared, &conn, &mut answer);
        prw_sessions::page::Page::on_cards(&conn, &mut answer)?;
        prw_reviews::Runs::on_cards(&conn, &mut answer)?;
        let git = GitCli::find().ok();
        let github = Github::find().ok();
        prw_fix::thread::Lines::on_cards(
            &conn,
            &shared.state_dir,
            git.as_ref().map(|git| git as &dyn Git),
            github.as_ref().map(|gh| gh as &dyn Branches),
            clock::now(),
            &mut answer,
        )?;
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
        if let Ok(badge) = prw_sessions::view::View::of(&SessionHost::new(state_dir), conn).badge()
        {
            answer["sessions"] = badge;
        }
        let ui = Routes::look_on(conn);
        answer["whatsNewSeen"] = ui["whatsNewSeen"].clone();
        answer["ui"] = ui;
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
        let dir = app.shared.state_dir.clone();
        let update = tokio::task::spawn_blocking(move || {
            let git = GitCli::find().ok();
            let github = Github::find().ok();
            prw_updates::Updates::of(
                &dir,
                git.as_ref().map(|git| git as &dyn Git),
                github.as_ref().map(|gh| gh as &dyn Branches),
                &HostPrograms,
                &HostNotifier,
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
        let dir = app.shared.state_dir.clone();
        let update = tokio::task::spawn_blocking(move || {
            let git = GitCli::find().ok();
            let github = Github::find().ok();
            prw_updates::Updates::of(
                &dir,
                git.as_ref().map(|git| git as &dyn Git),
                github.as_ref().map(|gh| gh as &dyn Branches),
                &HostPrograms,
                &HostNotifier,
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
                prw_cards::summary(&shared.state_dir, &conn, &shared.registry).map_err(Read::from)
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
        let key = PrKey::new(
            ask.get("repo").map_or("", String::as_str),
            ask.get("number").and_then(|n| n.parse().ok()).unwrap_or(0),
        )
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
        let (key, which) = match ask.get("ticket") {
            Some(ticket) => (ticket.clone(), Which::Ticket),
            None => (
                PrKey::new(
                    ask.get("repo").map_or("", String::as_str),
                    ask.get("number").and_then(|n| n.parse().ok()).unwrap_or(0),
                )
                .to_string(),
                which,
            ),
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
            prw_cards::map(&conn, &shared.registry, &key, &which, stopped).map_err(Read::from)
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
