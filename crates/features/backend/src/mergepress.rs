use std::sync::Arc;

use prw_core::config::Settings;
use prw_merge::branch::Branch;
use prw_merge::hand::Hand;
use prw_merge::waits::Waits;
use prw_pr::engine::Ctx;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::parts::BackendParts;
use crate::runtime::AppRuntime;

type Press = fn(&mut Ctx, &StateDir, &dyn BackendParts, &Value) -> (u16, Value);

const PRESSES: [(&str, Press); 10] = [
    ("/api/approve", |ctx, dir, parts, request| {
        prw_reviews::Approve::of(dir, parts.host_or())
            .with_account(parts.host())
            .press(ctx, request)
    }),
    ("/api/waits/set", |ctx, _, _, request| {
        Waits::press_set(ctx, request)
    }),
    ("/api/waits/clear", |ctx, _, _, request| {
        Waits::press_clear(ctx, request)
    }),
    ("/api/waits/after/clear", |ctx, _, _, request| {
        Waits::press_after_clear(ctx, request)
    }),
    ("/api/waits/met", |ctx, _, _, request| {
        Waits::press_met(ctx, request)
    }),
    ("/api/merged/remove", |ctx, _, _, request| {
        Branch::remove(ctx, request)
    }),
    ("/api/merged/branch", |ctx, _, parts, request| {
        Branch::branch(ctx, request, parts.host_or())
    }),
    ("/api/merged/clear", |ctx, _, _, request| {
        Branch::clear(ctx, request)
    }),
    ("/api/merged/branches", |ctx, _, parts, request| {
        Branch::branches(ctx, request, parts.host_or())
    }),
    ("/api/merged/hand", |ctx, _, _, request| {
        Hand::tick(ctx, request)
    }),
];

pub struct MergePress;

impl MergePress {
    pub fn has_route(path: &str) -> bool {
        PRESSES.iter().any(|(candidate, _)| *candidate == path)
    }

    pub fn handle(runtime: &AppRuntime, path: &str, request: &Value) -> Option<(u16, Value)> {
        let (_, press) = PRESSES.iter().find(|(candidate, _)| *candidate == path)?;
        let reply = Self::run(runtime, request, *press);
        if path == "/api/waits/clear" && reply.0 == 200 && reply.1["ok"] == true {
            runtime.wake_watcher();
        }
        Some(reply)
    }

    fn run(runtime: &AppRuntime, request: &Value, press: Press) -> (u16, Value) {
        let pr = PrKey::pressed(request);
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
        let body = request.clone();
        let outcome = runtime.write_blocking(move |conn| {
            let mut ctx = Ctx::new(conn, &registry, &state_dir, &Settings::of(&state_dir));
            press(&mut ctx, &state_dir, &*parts, &body)
        });
        outcome.unwrap_or_else(|why| (500, json!({"ok": false, "message": why.to_string()})))
    }
}
