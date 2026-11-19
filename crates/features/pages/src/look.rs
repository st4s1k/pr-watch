//! What every htmx page shares: the token, the saved theme, the page's tokens, and the way a template becomes a page.
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use axum::extract::State;
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use prw_core::statedir::StateDir;
use prw_core::{keep, store};
use serde_json::{json, Value};

use crate::screen::Screen;
use crate::setup::Setup;
use crate::templates::Templates;
use crate::Error;
use crate::{mine, settings, setup, ui_kit};

const HTMX: &[u8] = include_bytes!("../static/htmx.min.js");
/// Places a "?" tooltip and opens it on a tap (`Templates::tip`).
const TIP: &str = include_str!("../static/tip.js");

/// The dashboard's own style files the pages share, in order: its tokens, fonts, shared rules (header, links, switch),
/// buttons, fold caret and the "?"; then the parts only Settings uses. One link, `/look.css`, so no page copies them.
const STYLE: &[&str] = &[
    "ui/tokens.css",
    "fonts.css",
    "common.css",
    "ui/button/button.css",
    "ui/caret/caret.css",
    "ui/switchhelp/switchhelp.css",
    "ui/settingsframe/settingsframe.css",
    "ui/settingsfoot/settingsfoot.css",
    "ui/settingstools/settingstools.css",
    "ui/automation/automation.css",
    "ui/reviewmodels/reviewmodels.css",
    "ui/rules/rules.css",
    "ui/rulegrid/rulegrid.css",
    "ui/instructions/instructions.css",
    "ui/dropdown/dropdown.css",
    "ui/wordpick/wordpick.css",
    "ui/sessionscreen/sessionscreen.css",
];

#[derive(Clone)]
pub struct Pages {
    pub templates: Arc<Templates>,
    pub token: String,
    pub state_dir: StateDir,
    /// The page's own `dashboard/` folder: its tokens give these pages the same look.
    pub look_dir: PathBuf,
    /// What the first run and the Settings tools need from the server around them.
    pub setup: Setup,
}

impl Pages {
    /// The address the live reload's script listens on, outside the token rule while it exists.
    pub const LIVE_STREAM: &str = "/_tower-livereload/event-stream";

    /// The routes of the htmx pages, ready to merge into the listener's router.
    pub fn router<S: Clone + Send + Sync + 'static>(self) -> Router<S> {
        let live = self.templates.live();
        let first_run = self.setup.clone();
        let router = Router::new()
            .route("/vendor/htmx.js", get(Self::htmx))
            .route("/tip.js", get(Self::tip))
            .route("/look.css", get(Self::look).with_state(self.clone()))
            .merge(settings::routes().with_state(self.clone()))
            .merge(Screen::routes().with_state(self.clone()))
            .merge(mine::routes().with_state(self.clone()))
            .merge(ui_kit::routes(self.clone()))
            .merge(setup::routes(self, first_run));
        match live {
            Some(layer) => router
                .route(Self::LIVE_STREAM, get(|| async { StatusCode::NOT_FOUND }))
                .layer(layer.request_predicate(
                    |request: &axum::http::Request<axum::body::Body>| {
                        !request.headers().contains_key("hx-request")
                    },
                )),
            None => router,
        }
    }

    async fn htmx() -> Response {
        (
            [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
            HTMX,
        )
            .into_response()
    }

    async fn tip() -> Response {
        (
            [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
            TIP,
        )
            .into_response()
    }

    /// The dashboard's style, for every page that wears it.
    async fn look(State(pages): State<Pages>) -> Response {
        (
            [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
            pages.stylesheet(),
        )
            .into_response()
    }

    /// The page's look as it is kept (`{theme, motion, ...}`): an object, empty while none is kept.
    pub fn ui(&self) -> Value {
        let saved = store::open(&self.state_dir.db())
            .ok()
            .and_then(|db| keep::Keep::on(&db).serve_get("ui").ok().flatten())
            .and_then(|text| serde_json::from_str::<Value>(&text).ok());
        saved.filter(Value::is_object).unwrap_or_else(|| json!({}))
    }

    /// Keep the look.
    pub fn keep_ui(&self, ui: &Value) -> Result<(), Error> {
        let db = store::open(&self.state_dir.db())?;
        Ok(keep::Keep::on(&db).serve_put("ui", &ui.to_string())?)
    }

    /// The saved theme, as the page's own look keeps it.
    fn theme(&self) -> String {
        self.ui()["theme"]
            .as_str()
            .map(String::from)
            .filter(|name| {
                (1..=24).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_lowercase())
            })
            .unwrap_or_default()
    }

    /// The dashboard's style files as one sheet; a file that is not there adds nothing.
    pub fn stylesheet(&self) -> String {
        STYLE
            .iter()
            .map(|name| fs::read_to_string(self.look_dir.join(name)).unwrap_or_default())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// `template` rendered with the shared names and `context`'s (an object); a name the template uses that neither
    /// gives is an error.
    pub fn render(&self, template: &str, context: &Value) -> Result<String, Error> {
        let mut all = json!({
            "token": self.token,
            "theme": self.theme(),
            "docs": self.setup.docs,
        });
        if let (Some(all), Some(own)) = (all.as_object_mut(), context.as_object()) {
            all.extend(own.clone());
        }
        self.templates.render(template, &all)
    }

    pub fn html(&self, template: &str, context: Value) -> Response {
        match self.render(template, &context) {
            Ok(html) => {
                ([(header::CONTENT_TYPE, "text/html; charset=utf-8")], html).into_response()
            }
            Err(said) => (StatusCode::INTERNAL_SERVER_ERROR, said.to_string()).into_response(),
        }
    }
}
