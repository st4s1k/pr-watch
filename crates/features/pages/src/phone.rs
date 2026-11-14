//! Settings › Phone: the switch (acts at once), the address with Copy and its QR code, and what blocks it. The state is
//! the server's phone listener's (`Setup.phone_state`); the switch asks the same listener `POST /api/phone` asks, and
//! keeps `phone_access` in config.json as the old page did.
use axum::extract::State;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Form as Posted, Router};
use prw_settings::file::ConfigFile;
use serde_json::{json, Value};

use crate::look::Pages;
use crate::settings::blocking;

pub fn routes() -> Router<Pages> {
    Router::new()
        .route("/settings/phone/state", get(state))
        .route("/settings/phone/switch", post(switch))
}

async fn state(State(pages): State<Pages>) -> Response {
    let phone = (pages.setup.phone_state)();
    PhoneSection::new(&pages).shown(phone, "")
}

#[derive(serde::Deserialize)]
struct Switch {
    on: String,
}

/// The switch pressed: on or off now. A refusal (no network) is said under it and nothing changes.
async fn switch(State(pages): State<Pages>, Posted(asked): Posted<Switch>) -> Response {
    let on = asked.on == "1";
    let (code, answer) = (pages.setup.phone_switch)(on).await;
    if code == 200 {
        let dir = pages.state_dir.clone();
        // config.json keeps the choice too; a config that does not read leaves it to the server's own memory
        let _ = blocking(move || {
            ConfigFile::of(&dir).key(
                &["phone_access"],
                json!(on),
                &ConfigFile::by("settings phone"),
            )
        })
        .await;
    }
    let message = if code == 200 {
        ""
    } else {
        answer["message"].as_str().unwrap_or("Not switched.")
    };
    PhoneSection::new(&pages).shown(answer["phone"].clone(), message)
}

/// The Phone section, read from the server's listener.
pub(crate) struct PhoneSection<'a> {
    pages: &'a Pages,
}

impl<'a> PhoneSection<'a> {
    pub(crate) fn new(pages: &'a Pages) -> Self {
        Self { pages }
    }

    /// What the tool lists in Phone: the listener's answer and, under it, why a press did not switch (none at first).
    pub(crate) fn data(&self) -> Value {
        self.with((self.pages.setup.phone_state)(), "")
    }

    fn with(&self, mut phone: Value, message: &str) -> Value {
        if !phone.is_object() {
            phone = (self.pages.setup.phone_state)();
        }
        phone["message"] = json!(message);
        phone
    }

    fn shown(&self, phone: Value, message: &str) -> Response {
        self.pages
            .html("phone_box.html", json!({"data": self.with(phone, message)}))
    }
}
