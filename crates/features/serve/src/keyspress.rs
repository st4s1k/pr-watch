//! The window's changed keys: `GET /api/keys` (`{"keys": {...}}`) and `POST /api/keys` (the whole map, checked by
//! `KeyMap::parse`, then kept in the page's small memory). A look the window keeps through `prw`, not a setting: no Save
//! and no Undo. The guard keeps both addresses on the computer itself.
use axum::extract::State;
use axum::response::Response;
use axum::routing::get;
use axum::{Json, Router};
use prw_core::clock;
use prw_core::keymap::KeyMap;
use prw_core::memory::Memory;
use serde_json::{json, Value};

use crate::app::App;

/// The addresses of the window's keys.
pub struct KeyRoutes;

impl KeyRoutes {
    pub fn routes() -> Router<App> {
        Router::new().route("/api/keys", get(Self::read).post(Self::keep))
    }

    async fn read(app: State<App>) -> Response {
        app.0
            .work(|shared| {
                let kept = shared
                    .reader()
                    .map_err(|why| why.to_string())
                    .and_then(|conn| Memory::on(&conn).kept_keys().map_err(|why| why.line));
                match kept {
                    Ok(keys) => (200, json!({"keys": keys.to_value()})),
                    Err(why) => (500, json!({"ok": false, "message": why})),
                }
            })
            .await
    }

    async fn keep(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .work(move |shared| {
                let keys = match KeyMap::parse(&request["keys"]) {
                    Ok(keys) => keys,
                    Err(rule) => return (400, json!({"ok": false, "message": rule.to_string()})),
                };
                match shared.with_db(|conn| Memory::on(conn).keep_keys(&keys, clock::now())) {
                    Ok(()) => (200, json!({"ok": true, "message": "Kept."})),
                    Err(why) => (500, json!({"ok": false, "message": why.line})),
                }
            })
            .await
    }
}
