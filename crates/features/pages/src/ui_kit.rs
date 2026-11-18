//! The template parts of the parts catalogue (`/ui-kit`, dashboard/ui-kit.html): a part drawn by a Rust template is
//! shown from the real template, never a copy, drawn as the page draws it (with its own names: token, theme, docs). Each part has a file in `ui-kit/` with its kind, its note and its
//! states, each state a fixture (the names the template reads). The UI kit page gets every part drawn (`drawn`), and a
//! box's change asks `POST /ui-kit/part` for the part's HTML with the typed fixture.
use axum::extract::State;
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Form, Router};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::look::Pages;

/// The template parts: the template's name without `.html`, and its file in `ui-kit/`.
pub const PARTS: &[(&str, &str)] = &[
    ("my_prs", include_str!("../ui-kit/my_prs.json")),
    ("mine_steps", include_str!("../ui-kit/mine_steps.json")),
    ("mine_fold", include_str!("../ui-kit/mine_fold.json")),
    ("mine_body", include_str!("../ui-kit/mine_body.json")),
    ("mine_review", include_str!("../ui-kit/mine_review.json")),
];

/// Each part with its kind, its note and each state's fixture and drawn HTML (or the template's error).
pub fn drawn(pages: &Pages) -> Value {
    let parts = PARTS.iter().map(|(name, file)| {
        let mut part: Value =
            serde_json::from_str(file).unwrap_or_else(|why| json!({"note": why.to_string()}));
        let states = part["states"].as_object().cloned().unwrap_or_default();
        let shown: Vec<Value> = states
            .into_iter()
            .map(
                |(state, fixture)| match pages.render(&format!("{name}.html"), &fixture) {
                    Ok(html) => json!({"state": state, "fixture": fixture, "html": html}),
                    Err(said) => {
                        json!({"state": state, "fixture": fixture, "error": said.to_string()})
                    }
                },
            )
            .collect();
        part["name"] = json!(name);
        part["states"] = json!(shown);
        part
    });
    Value::Array(parts.collect())
}

pub fn routes<S: Clone + Send + Sync + 'static>(pages: Pages) -> Router<S> {
    Router::new()
        .route("/ui-kit/part", post(part))
        .with_state(pages)
}

/// A box's change: the part's name and the typed fixture (JSON).
#[derive(Deserialize)]
struct Asked {
    name: String,
    fixture: String,
}

/// `POST /ui-kit/part`: the part drawn with the fixture. A name that is not a template part is 404, a fixture that is
/// not JSON is 400.
async fn part(State(pages): State<Pages>, Form(asked): Form<Asked>) -> Response {
    if !PARTS.iter().any(|(name, _)| *name == asked.name) {
        return (StatusCode::NOT_FOUND, "No such part.").into_response();
    }
    let Ok(fixture) = serde_json::from_str::<Value>(&asked.fixture) else {
        return (StatusCode::BAD_REQUEST, "The fixture is not JSON.").into_response();
    };
    match pages.render(&format!("{}.html", asked.name), &fixture) {
        Ok(html) => ([(header::CONTENT_TYPE, "text/html; charset=utf-8")], html).into_response(),
        Err(said) => (StatusCode::INTERNAL_SERVER_ERROR, said.to_string()).into_response(),
    }
}
