use std::sync::Arc;

use prw_core::config::Settings;
use prw_fix::press::{Press, Said};
use prw_pr::engine::Ctx;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::parts::BackendParts;
use crate::runtime::AppRuntime;

pub struct FixPress;

impl FixPress {
    pub fn post(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let pr = PrKey::pressed(request);
        let check_pr = pr.clone();
        let id = Self::text(request, "id").to_string();
        Self::run(runtime, &check_pr, move |ctx, dir, parts| {
            let board = parts.board();
            let fixes = parts.fixes(dir, board.signed_in().then_some(board));
            Press::post(ctx, dir, fixes, &pr, &id)
        })
    }

    pub fn mark(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let pr = PrKey::pressed(request);
        let check_pr = pr.clone();
        let id = Self::text(request, "id").to_string();
        let mark = Self::text(request, "mark").to_string();
        Self::run(runtime, &check_pr, move |ctx, dir, _| {
            Press::mark(ctx, dir, &pr, &id, &mark)
        })
    }

    fn text<'a>(request: &'a Value, field: &str) -> &'a str {
        request[field].as_str().unwrap_or_default()
    }

    fn run(
        runtime: &AppRuntime,
        pr: &PrKey,
        press: impl FnOnce(&mut Ctx, &StateDir, &dyn BackendParts) -> Said + Send + 'static,
    ) -> (u16, Value) {
        let key = pr.to_string();
        let _guard = if pr.number().get() > 0 {
            match runtime.inflight.try_enter(&key) {
                Some(guard) => Some(guard),
                None => {
                    return (
                        409,
                        json!({"ok": false, "message": format!("{key}: already running")}),
                    );
                }
            }
        } else {
            None
        };
        let state_dir = runtime.state_dir.clone();
        let registry = Arc::clone(&runtime.registry);
        let parts = Arc::clone(&runtime.parts);
        let outcome = runtime.write_blocking(move |conn| {
            let mut ctx = Ctx::new(conn, &registry, &state_dir, &Settings::of(&state_dir));
            press(&mut ctx, &state_dir, &*parts)
        });
        match outcome {
            Ok((ok, message)) => {
                let code = if ok { 200 } else { 409 };
                (code, json!({"ok": ok, "message": message}))
            }
            Err(why) => (500, json!({"ok": false, "message": why.to_string()})),
        }
    }
}
