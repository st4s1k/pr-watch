//! Settings › Phone: the switch (acts at once), the address with Copy and its QR code, and what blocks it. The state is
//! the server's phone listener's (`Setup.phone_state`); the switch asks the same listener `POST /api/phone` asks, and
//! keeps `phone_access` in config.json as the old page did.
use axum::extract::State;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Form, Router};
use prw_settings::set;
use serde_json::{json, Value};

use crate::look::Pages;
use crate::settings::blocking;

pub fn routes() -> Router<Pages> {
    Router::new()
        .route("/settings/phone/state", get(state))
        .route("/settings/phone/switch", post(switch))
}

/// What the tool lists in Phone: the listener's answer and, under it, why a press did not switch (none at first).
pub fn data(pages: &Pages) -> Value {
    with(pages, (pages.setup.phone_state)(), "")
}

fn with(pages: &Pages, mut phone: Value, message: &str) -> Value {
    if !phone.is_object() {
        phone = (pages.setup.phone_state)();
    }
    phone["message"] = json!(message);
    phone
}

fn shown(pages: &Pages, phone: Value, message: &str) -> Response {
    pages.html(
        "phone_box.html",
        json!({"data": with(pages, phone, message)}),
    )
}

async fn state(State(pages): State<Pages>) -> Response {
    let phone = (pages.setup.phone_state)();
    shown(&pages, phone, "")
}

#[derive(serde::Deserialize)]
struct Switch {
    on: String,
}

/// The switch pressed: on or off now. A refusal (no network) is said under it and nothing changes.
async fn switch(State(pages): State<Pages>, Form(asked): Form<Switch>) -> Response {
    let on = asked.on == "1";
    let (code, answer) = (pages.setup.phone_switch)(on).await;
    if code == 200 {
        let dir = pages.state_dir.clone();
        // config.json keeps the choice too; a config that does not read leaves it to the server's own memory
        let _ = blocking(move || {
            set::key(
                &dir,
                &["phone_access"],
                json!(on),
                &set::by("settings phone"),
            )
        })
        .await;
    }
    let phone = if answer["phone"].is_object() {
        answer["phone"].clone()
    } else {
        (pages.setup.phone_state)()
    };
    let message = if code == 200 {
        ""
    } else {
        answer["message"].as_str().unwrap_or("Not switched.")
    };
    shown(&pages, phone, message)
}
