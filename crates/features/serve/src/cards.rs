//! The cards' addresses: /api/status, /api/summary and the Stages map. They read the kept states; none calls GitHub.
use std::collections::HashMap;

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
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
use prw_core::memory::Memory;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::wire::Failure;
use prw_loop::Timing;
use prw_settings::fields;
use prw_settings::file::ConfigFile;
use serde_json::{json, Value};

use crate::app::{App, Shared};
use crate::error::Read;
use crate::errorslice::ErrorSlice;
use crate::routes::Routes;

type Ask = Query<HashMap<String, String>>;

/// The cards' addresses and the kept states they read.
pub struct CardRoutes;

impl CardRoutes {
    pub fn routes() -> Router<App> {
        Router::new()
            .route("/api/status", get(Self::status))
            .route("/api/summary", get(Self::summary))
            .route("/api/my-prs", get(Self::my_prs))
            .route("/api/my-prs/fold", post(Self::keep_fold))
            .route("/api/my-prs/group", post(Self::keep_group))
            .route("/api/reviews", get(Self::reviews))
            .route("/api/reviews/band", post(Self::keep_band))
            .route("/api/queue", get(Self::queue))
            .route("/api/panel", get(Self::panel))
            .route("/api/merged", get(Self::merged))
            .route("/api/recent", get(Self::recent))
            .route(
                "/api/map",
                get(|app: State<App>, ask: Ask| Self::map(app, ask, Which::Pr)),
            )
            .route("/api/stages", get(Self::stages))
            .route("/api/map/review", get(Self::reviewed))
            .route("/api/map/diagram", get(Self::parted))
            .route(
                "/api/map/review/diagram",
                get(|app: State<App>| Self::picture(app, Some(Part::Review))),
            )
    }

    fn failed(why: impl std::fmt::Display) -> Response {
        let said = json!({"error": "failed", "message": why.to_string()});
        (StatusCode::INTERNAL_SERVER_ERROR, Json(said)).into_response()
    }

    fn answered<E: std::fmt::Display>(read: Result<Value, E>) -> Response {
        read.map_or_else(Self::failed, |value| Json(value).into_response())
    }

    /// The answer to a press that keeps a fold: done, or why it could not be kept.
    fn kept(kept: Result<(), Failure>) -> Response {
        match kept {
            Ok(()) => Json(json!({"ok": true, "message": ""})).into_response(),
            Err(why) => Self::failed(Read::from(why)),
        }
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
            let kept = |card: &str| Memory::on(&conn).kept_mine_fold(card);
            let mut band = MineBand::window(&answer, &kept, now);
            if let Some(cards) = band["cards"].as_array_mut() {
                for card in cards.iter_mut() {
                    if let Some(ticket) = card["ticket"].as_str().filter(|t| !t.is_empty()) {
                        card["plan"] = json!(prw_tickets::Card::plan_criteria(&state_dir, ticket));
                    }
                }
            }
            let asked = Self::asked(&state_dir, &conn, &band);
            MineGroups::stops(&mut band, &asked);
            band["groups"] = Self::groups(&conn, &band, &asked);
            Ok(json!({
                "band": band,
                "cover": prw_cards::cover::Cover::of(&answer, now),
                "watched": prw_cards::watched::Watched::of(&answer),
                "jiraSignedIn": prw_core::jira::Jira::signed_in(&state_dir),
            }))
        });
        Self::answered(read)
    }

    /// `POST /api/my-prs/fold`: keeps a part of a card's fold, open or closed, in the page's small memory: the row the
    /// web card keeps it in (`Memory::keep_mine_fold`, the web card's own write), so the window and the web card show
    /// the fold as you left it. The body names the card's `key`, the `part` (`ready`, `soft`, `row f1`, `review`,
    /// `plan`) and the state the press gives it, `open`. A card the status lacks keeps nothing, as on the web.
    async fn keep_fold(State(app): State<App>, Json(press): Json<Value>) -> Response {
        let text = |name: &str| press[name].as_str().filter(|text| !text.is_empty());
        let (Some(card), Some(part), Some(open)) =
            (text("key"), text("part"), press["open"].as_bool())
        else {
            let said =
                json!({"ok": false, "message": "A fold press names its card, its part and open."});
            return (StatusCode::BAD_REQUEST, Json(said)).into_response();
        };
        let answer = match Self::state(&app).await {
            Ok(answer) => answer,
            Err(why) => return Self::failed(why),
        };
        if !MineBand::has(&answer, card) {
            let said = json!({"ok": false, "message": "No such card."});
            return (StatusCode::NOT_FOUND, Json(said)).into_response();
        }
        let kept = app
            .shared
            .with_db(|conn| Memory::on(conn).keep_mine_fold(card, Some(part), open, clock::now()));
        Self::kept(kept)
    }

    /// The band's groups by ticket, each card named by its key, with the folds as `prw` kept them. The tickets (their
    /// story, title and address) are the My tickets read's, as the web page asks for them; while Jira is signed out there
    /// are no groups and every card is plain.
    fn groups(conn: &Connection, band: &Value, asked: &Value) -> Value {
        let cards = band["cards"].as_array().map_or(&[][..], Vec::as_slice);
        let kept = |group: &str| Memory::on(conn).kept_group_fold(group);
        MineGroups::of(cards, asked, &kept)
    }

    /// The tickets of the band's cards, as `GET /api/tickets/groups` reads them.
    fn asked(state_dir: &StateDir, conn: &Connection, band: &Value) -> Value {
        let cards = band["cards"].as_array().map_or(&[][..], Vec::as_slice);
        let tickets: Vec<&str> = cards
            .iter()
            .filter_map(|card| card["ticket"].as_str())
            .filter(|ticket| !ticket.is_empty())
            .collect();
        prw_tickets::Tab::groups_of(state_dir, conn, &tickets)
    }

    /// `POST /api/my-prs/group`: keeps a group's fold, open or closed, in the page's small memory
    /// (`Memory::keep_group_fold`), so the window shows it as you left it. The body names the `group` (a ticket or
    /// story key, or `none` for "No ticket") and the state the press gives it, `open`. A group the band lacks, or one that
    /// has no title line to fold at, keeps nothing.
    async fn keep_group(State(app): State<App>, Json(press): Json<Value>) -> Response {
        let group = press["group"].as_str().filter(|group| !group.is_empty());
        let (Some(group), Some(open)) = (group, press["open"].as_bool()) else {
            let said = json!({"ok": false, "message": "A group press names its group and open."});
            return (StatusCode::BAD_REQUEST, Json(said)).into_response();
        };
        let answer = match Self::state(&app).await {
            Ok(answer) => answer,
            Err(why) => return Self::failed(why),
        };
        let folds = app.shared.reader().map(|conn| {
            let band = MineBand::band(&answer, &|_| None, clock::now());
            let asked = Self::asked(&app.shared.state_dir, &conn, &band);
            let groups = Self::groups(&conn, &band, &asked);
            MineGroups::has(&groups, group)
        });
        match folds {
            Err(why) => return Self::failed(why),
            Ok(false) => {
                let said = json!({"ok": false, "message": "No such group."});
                return (StatusCode::NOT_FOUND, Json(said)).into_response();
            }
            Ok(true) => {}
        }
        let kept = app
            .shared
            .with_db(|conn| Memory::on(conn).keep_group_fold(group, open, clock::now()));
        Self::kept(kept)
    }

    /// `GET /api/reviews`: the PR reviews bands (the open PRs of others by whose turn it is, each as a row, each band
    /// with its kept fold) and the offline cover, as the window draws them.
    async fn reviews(State(app): State<App>) -> Response {
        let now = clock::now();
        let memory = app.shared.reader();
        let read = Self::state(&app).await.and_then(|answer| {
            let conn = memory?;
            let kept = |band: &str| Memory::on(&conn).kept_band_fold(band);
            Ok(json!({
                "band": ReviewBand::window(&answer, &kept, now),
                "cover": prw_cards::cover::Cover::of(&answer, now),
            }))
        });
        Self::answered(read)
    }

    /// `GET /api/queue`: the Review queue's two queues (the reviews that run, then the PRs that wait, each with its workers)
    /// and the notes under them, as the window draws them.
    async fn queue(State(app): State<App>) -> Response {
        let now = clock::now();
        let read = Self::state(&app)
            .await
            .map(|answer| ReviewQueue::window(&answer, now));
        Self::answered(read)
    }

    /// `GET /api/panel`: the menu-bar icon (its count, its badges and its hover) and the panel under it (the state in full,
    /// the four tiles with their first rows, the switches and the check interval's choices), as the window draws them.
    async fn panel(State(app): State<App>) -> Response {
        let now = clock::now();
        Self::answered(
            Self::state(&app)
                .await
                .map(|answer| prw_cards::panel::Panel::of(&answer, now)),
        )
    }

    /// `GET /api/merged`: the merged PRs of others (`prs`) and yours (`mine`) that stay on the page, as the window draws them
    /// (`MergedLists`); `?repo=` narrows both to one repo.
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

    /// `GET /api/recent`: what happened, five a page, newest first (`Recent`); `?page=` counts from 1 and a page past the last
    /// gives the last, `?repo=` narrows it to one repo.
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

    /// `POST /api/reviews/band`: keeps a band's fold, open or closed, in the page's small memory
    /// (`Memory::keep_band_fold`), so the window shows it as you left it. The body names the `band` (`me`, `ready`,
    /// `reviewing`, `queued`, `author`, `done` or `skipped`) and the state the press gives it, `open`.
    async fn keep_band(State(app): State<App>, Json(press): Json<Value>) -> Response {
        let band = press["band"].as_str().filter(|band| !band.is_empty());
        let (Some(band), Some(open)) = (band, press["open"].as_bool()) else {
            let said = json!({"ok": false, "message": "A band press names its band and open."});
            return (StatusCode::BAD_REQUEST, Json(said)).into_response();
        };
        if !ReviewBand::has(band) {
            let said = json!({"ok": false, "message": "No such band."});
            return (StatusCode::BAD_REQUEST, Json(said)).into_response();
        }
        let kept = app
            .shared
            .with_db(|conn| Memory::on(conn).keep_band_fold(band, open, clock::now()));
        Self::kept(kept)
    }

    /// The whole state the page paints: the cards, the header's parts and what the updates know. A press of the page is
    /// answered with it too, which the page puts in place of its own.
    pub async fn state(app: &App) -> Result<Value, Read> {
        let shared = app.shared.clone();
        let read = tokio::task::spawn_blocking(move || Self::read_state(&shared))
            .await
            .map_err(Read::from)
            .and_then(|read| read);
        Self::add_update(app, read).await
    }

    /// The state from the kept records, without `update`: it blocks, so off the async thread.
    pub fn read_state(shared: &Shared) -> Result<Value, Read> {
        let started = LastStatus::start();
        let conn = shared.reader()?;
        let mut answer =
            prw_cards::status(&shared.state_dir, &conn, &shared.registry, clock::now())?;
        Self::add_header(shared, &conn, &mut answer);
        prw_sessions::page::Page::on_cards(&conn, &mut answer)?;
        prw_reviews::Runs::on_cards(&conn, &mut answer)?;
        prw_fix::thread::Lines::on_cards(&conn, &shared.state_dir, clock::now(), &mut answer)?;
        // last: a card's state reads what the calls above put on it (its thread's owners)
        prw_cards::minestate::on_cards(&mut answer, clock::now());
        shared.last.keep(started, &answer);
        Ok(answer)
    }

    /// The header's parts of /api/status: the watcher and its chip, Auto review's switch with its limits and hours,
    /// Auto-rebase, the Errors and Sessions badges, the toasts of new errors, the look and What's new. A part that cannot
    /// be read is left out, never shown as nothing: the page keeps what it had.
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
        if let Ok(badge) = prw_sessions::view::View::of(state_dir, conn).badge() {
            answer["sessions"] = badge;
        }
        let ui = Routes::look_on(conn);
        answer["whatsNewSeen"] = ui["whatsNewSeen"].clone();
        answer["ui"] = ui;
    }

    /// `answer["status"]`: the whole state after a press, which the page puts in place of its own. When it cannot be
    /// read there is none, and the page keeps what it had.
    pub async fn put_state(app: &App, answer: &mut Value) {
        match Self::state(app).await {
            Ok(state) => answer["status"] = state,
            Err(_) => {
                answer.as_object_mut().map(|map| map.remove("status"));
            }
        }
    }

    /// The answer with `update`: what the updates know now (prw-updates reads git, so off the async thread).
    async fn add_update(app: &App, read: Result<Value, Read>) -> Result<Value, Read> {
        let dir = app.shared.state_dir.clone();
        let update =
            tokio::task::spawn_blocking(move || prw_updates::Look::of(&dir).status()).await;
        read.map(|mut answer| {
            answer["update"] = update.unwrap_or(Value::Null);
            answer
        })
    }

    /// The summary's `update`: the version on offer while one is, else null (the menu bar's badge).
    async fn add_offer(app: &App, read: Result<Value, Read>) -> Result<Value, Read> {
        let dir = app.shared.state_dir.clone();
        let update =
            tokio::task::spawn_blocking(move || prw_updates::Look::of(&dir).status()).await;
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
        let shared = app.shared.clone();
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

    /// A teammate's PR's map: its ten states, read from the card.
    async fn reviewed(State(app): State<App>, Query(ask): Ask) -> Response {
        Self::answered_map(Self::review_read(&app, &ask))
    }

    /// The map of a teammate's PR (`?repo=&number=`), none when no card is kept for it.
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

    async fn map(State(app): State<App>, Query(ask): Ask, which: Which) -> Response {
        Self::answered_map(Self::map_read(&app, &ask, which))
    }

    /// `GET /api/stages?ticket=KEY`, `?repo=&number=` or, for a teammate's PR you review, `?repo=&number=&review=1`: the same
    /// map, worded for the native window with its picture lit.
    async fn stages(State(app): State<App>, Query(ask): Ask) -> Response {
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

    /// The map `/api/map` answers: a story's, a ticket's or a PR's, none when nothing is kept for it.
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
            // a story's map lists its subtasks; any other ticket's is its own steps
            if let Some(story) = ask
                .get("ticket")
                .and_then(|ticket| (prw_tickets::StoryMap { story: ticket }).of(&conn))
            {
                return Ok(Some(story));
            }
            // a ticket the app treats as stopped (its row draws Resume) does not run on its map either
            let stopped = matches!(which, Which::Ticket)
                && prw_tickets::Button {
                    conn: &conn,
                    key: &key,
                }
                .stopped(&shared.state_dir);
            prw_cards::map(&conn, &shared.registry, &key, &which, stopped).map_err(Read::from)
        })
    }

    /// A map's answer: the map, 404 for a PR nothing is kept for, or the failure.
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

    /// One part of the picture, `?part=pr` (the default) or `step`.
    async fn parted(app: State<App>, Query(ask): Ask) -> Response {
        Self::picture(
            app,
            Part::named(ask.get("part").map_or("pr", String::as_str)),
        )
        .await
    }

    async fn picture(State(app): State<App>, part: Option<Part>) -> Response {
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
