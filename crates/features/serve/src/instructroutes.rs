use prw_types::statedir::StateDir;
use std::collections::HashMap;

use axum::extract::{Query, State};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{json, Value};

use crate::app::App;
use prw_tickets::{Drafts, Instructions};

type Change = fn(&StateDir, &Value) -> Result<(), prw_tickets::InstructionsError>;

pub struct InstructRoutes;

impl InstructRoutes {
    pub fn routes() -> Router<App> {
        Router::new()
            .route("/api/tickets/instructions", get(Self::list))
            .route(
                "/api/tickets/instructions/add",
                Self::change(|state_dir, asked| Instructions { state_dir }.add(asked)),
            )
            .route(
                "/api/tickets/instructions/edit",
                Self::change(|state_dir, asked| Instructions { state_dir }.edit(asked)),
            )
            .route(
                "/api/tickets/instructions/remove",
                Self::change(|state_dir, asked| Instructions { state_dir }.remove(asked)),
            )
            .route(
                "/api/tickets/instructions/mine",
                Self::change(|state_dir, asked| Instructions { state_dir }.choose_mine(asked)),
            )
            .route("/api/tickets/draft", get(Self::draft))
    }

    fn change(how: Change) -> axum::routing::MethodRouter<App> {
        post(move |app: State<App>, Json(request): Json<Value>| Self::apply(app, request, how))
    }

    async fn list(app: State<App>) -> Response {
        app.0
            .work(|shared| {
                (
                    200,
                    Instructions {
                        state_dir: &shared.state_dir,
                    }
                    .listed(),
                )
            })
            .await
    }

    async fn apply(app: State<App>, request: Value, change: Change) -> Response {
        app.0
            .work(move |shared| {
                let result = change(&shared.state_dir, &request);
                let mut said = Instructions {
                    state_dir: &shared.state_dir,
                }
                .listed();
                said["ok"] = json!(result.is_ok());
                if let Err(message) = &result {
                    said["message"] = json!(message.to_string());
                }
                (if result.is_ok() { 200 } else { 400 }, said)
            })
            .await
    }

    async fn draft(app: State<App>, Query(ask): Query<HashMap<String, String>>) -> Response {
        app.0
            .work(move |shared| {
                let text = |name: &str| ask.get(name).cloned().unwrap_or_default();
                Drafts {
                    state_dir: &shared.state_dir,
                    key: &text("key"),
                }
                .read(&text("name"))
            })
            .await
    }
}
