//! The cards' addresses: /api/status, /api/summary and the Stages map. They read the kept states; none calls GitHub.
use std::collections::HashMap;

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use prw_cards::{Part, Which};
use prw_core::clock;
use prw_core::prkey::PrKey;
use serde_json::{json, Value};

use crate::app::{App, Shared};
use crate::header;

type Ask = Query<HashMap<String, String>>;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/api/status", get(status))
        .route("/api/summary", get(summary))
        .route(
            "/api/map",
            get(|app: State<App>, ask: Ask| map(app, ask, Which::Pr)),
        )
        .route("/api/map/review", get(reviewed))
        .route("/api/map/diagram", get(parted))
        .route(
            "/api/map/review/diagram",
            get(|app: State<App>| picture(app, Some(Part::Review))),
        )
}

fn failed(why: impl std::fmt::Display) -> Response {
    let said = json!({"error": "failed", "message": why.to_string()});
    (StatusCode::INTERNAL_SERVER_ERROR, Json(said)).into_response()
}

fn answered<E: std::fmt::Display>(read: Result<Value, E>) -> Response {
    read.map_or_else(failed, |value| Json(value).into_response())
}

async fn status(State(app): State<App>) -> Response {
    answered(state(&app).await)
}

/// The whole state the page paints: the cards, the header's parts and what the updates know. A press of the page is
/// answered with it too, which the page puts in place of its own.
pub async fn state(app: &App) -> Result<Value, String> {
    let shared = app.shared.clone();
    let read = tokio::task::spawn_blocking(move || read_state(&shared))
        .await
        .map_err(|why| why.to_string())
        .and_then(|read| read);
    add_update(app, read).await
}

/// The state from the kept records, without `update`: it blocks, so off the async thread.
pub fn read_state(shared: &Shared) -> Result<Value, String> {
    let conn = shared.reader()?;
    let mut answer = prw_cards::status(&shared.state_dir, &conn, &shared.registry, clock::now())
        .map_err(|why| why.line)?;
    header::add(shared, &conn, &mut answer);
    prw_sessions::page::on_cards(&conn, &mut answer)?;
    prw_reviews::runs::on_cards(&conn, &mut answer).map_err(|why| why.line)?;
    prw_fix::thread::on_cards(&conn, &shared.state_dir, clock::now(), &mut answer)
        .map_err(|why| why.to_string())?;
    // last: a card's state reads what the calls above put on it (its thread's owners)
    prw_cards::minestate::on_cards(&mut answer, clock::now());
    Ok(answer)
}

/// `answer["status"]`: the whole state after a press, which the page puts in place of its own. When it cannot be
/// read there is none, and the page keeps what it had.
pub async fn put_state(app: &App, answer: &mut Value) {
    match state(app).await {
        Ok(state) => answer["status"] = state,
        Err(_) => {
            answer.as_object_mut().map(|map| map.remove("status"));
        }
    }
}

/// The answer with `update`: what the updates know now (prw-updates reads git, so off the async thread).
async fn add_update(app: &App, read: Result<Value, String>) -> Result<Value, String> {
    let dir = app.shared.state_dir.clone();
    let update = tokio::task::spawn_blocking(move || prw_updates::status(&dir)).await;
    read.map(|mut answer| {
        answer["update"] = update.unwrap_or(Value::Null);
        answer
    })
}

/// The summary's `update`: the version on offer while one is, else null (the menu bar's badge).
async fn add_offer(app: &App, read: Result<Value, String>) -> Result<Value, String> {
    let dir = app.shared.state_dir.clone();
    let update = tokio::task::spawn_blocking(move || prw_updates::status(&dir)).await;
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
    let shared = &app.shared;
    let read = shared
        .reader()
        .map_err(|why| why.to_string())
        .and_then(|conn| {
            prw_cards::summary(&shared.state_dir, &conn, &shared.registry).map_err(|why| why.line)
        });
    answered(add_offer(&app, read).await)
}

/// A teammate's PR's map: its ten states, read from the card.
async fn reviewed(State(app): State<App>, Query(ask): Ask) -> Response {
    let shared = &app.shared;
    let key = PrKey::new(
        ask.get("repo").map_or("", String::as_str),
        ask.get("number").and_then(|n| n.parse().ok()).unwrap_or(0),
    )
    .to_string();
    let read = shared
        .reader()
        .map_err(|why| why.to_string())
        .and_then(|conn| {
            prw_cards::Card::all_in(&conn, &shared.registry, &shared.state_dir)
                .and_then(|cards| {
                    let card = cards.iter().find(|card| card.key == key);
                    card.map(|card| prw_cards::ReviewMap::new(card).json(&conn, &cards))
                        .transpose()
                })
                .map_err(|why| why.line)
        });
    answered_map(read)
}

async fn map(State(app): State<App>, Query(ask): Ask, which: Which) -> Response {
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
    let read = shared
        .reader()
        .map_err(|why| why.to_string())
        .and_then(|conn| {
            // a story's map lists its subtasks; any other ticket's is its own steps
            if let Some(story) = ask
                .get("ticket")
                .and_then(|ticket| prw_tickets::story_map(&conn, ticket))
            {
                return Ok(Some(story));
            }
            // a ticket the app treats as stopped (its row draws Resume) does not run on its map either
            let stopped = matches!(which, Which::Ticket)
                && prw_tickets::stopped(&shared.state_dir, &conn, &key);
            prw_cards::map(&conn, &shared.registry, &key, &which, stopped).map_err(|why| why.line)
        });
    answered_map(read)
}

/// A map's answer: the map, 404 for a PR nothing is kept for, or the failure.
fn answered_map(read: Result<Option<Value>, String>) -> Response {
    match read {
        Ok(Some(found)) => Json(found).into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({"ok": false, "message": "Nothing is kept for this PR."})),
        )
            .into_response(),
        Err(why) => failed(why),
    }
}

/// One part of the picture, `?part=pr` (the default) or `step`.
async fn parted(app: State<App>, Query(ask): Ask) -> Response {
    picture(
        app,
        Part::named(ask.get("part").map_or("pr", String::as_str)),
    )
    .await
}

async fn picture(State(app): State<App>, part: Option<Part>) -> Response {
    match part.and_then(|part| prw_cards::diagram(&app.shared.registry, &part)) {
        Some((svg, css)) => Json(json!({"ok": true, "svg": svg, "css": css})).into_response(),
        None => (
            StatusCode::BAD_REQUEST,
            Json(json!({"ok": false, "message": "No such part."})),
        )
            .into_response(),
    }
}
