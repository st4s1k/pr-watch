use prw_merge::branch::{Branch, Verdict};
use prw_merge::hand::Hand;
use prw_merge::waits::Waits;
use prw_pr::engine::Ctx;
use prw_pr::lane::CtxLane;
use prw_reviews::Approve;
use prw_types::prkey::PrKey;
use serde_json::Value;

use crate::presslane::PressLane;
use crate::runtime::AppRuntime;

type Press = fn(&mut Ctx, &Value) -> (u16, Value);

const SAVES: [(&str, Press); 7] = [
    ("/api/waits/set", Waits::press_set),
    ("/api/waits/clear", Waits::press_clear),
    ("/api/waits/after/clear", Waits::press_after_clear),
    ("/api/waits/met", Waits::press_met),
    ("/api/merged/remove", Branch::remove),
    ("/api/merged/clear", Branch::clear),
    ("/api/merged/hand", Hand::tick),
];

const CALLS: [&str; 3] = ["/api/approve", "/api/merged/branch", "/api/merged/branches"];

pub struct MergePress;

impl MergePress {
    pub fn has_route(path: &str) -> bool {
        CALLS.contains(&path) || SAVES.iter().any(|(candidate, _)| *candidate == path)
    }

    pub fn handle(runtime: &AppRuntime, path: &str, request: &Value) -> Option<(u16, Value)> {
        let lane = PressLane::on(runtime);
        let pr = PrKey::pressed(request);
        let reply = match SAVES.iter().find(|(candidate, _)| *candidate == path) {
            Some((_, press)) => lane.guarded(&pr, || Self::save(&lane, *press, request)),
            None if CALLS.contains(&path) => lane.guarded(&pr, || Self::call(&lane, path, request)),
            None => return None,
        };
        if path == "/api/waits/clear" && reply.0 == 200 && reply.1["ok"] == true {
            runtime.wake_watcher();
        }
        Some(reply)
    }

    fn save(lane: &PressLane, press: Press, request: &Value) -> (u16, Value) {
        let body = request.clone();
        let outcome = lane.write(move |ctx| press(ctx, &body));
        outcome.unwrap_or_else(PressLane::crashed)
    }

    fn call(lane: &PressLane, path: &str, request: &Value) -> (u16, Value) {
        match path {
            "/api/approve" => Self::approve(lane, request),
            "/api/merged/branch" => {
                let parts = &*lane.runtime.parts;
                Branch::branch_with(request, parts.host_or(), &mut |branch, key| {
                    Self::delete(lane, branch, key)
                })
            }
            _ => {
                let parts = &*lane.runtime.parts;
                Branch::branches_with(request, parts.host_or(), &mut |branch, key| {
                    Self::delete(lane, branch, key)
                })
            }
        }
    }

    fn approve(lane: &PressLane, request: &Value) -> (u16, Value) {
        let runtime = lane.runtime;
        let parts = &*runtime.parts;
        let approve = Approve::of(&runtime.state_dir, parts.host_or())
            .with_resolve_login(parts.host().is_some());
        let asked = match lane.read(|ctx| approve.ask(ctx, request)) {
            Ok(Ok(asked)) => asked,
            Ok(Err(answer)) => return answer,
            Err(why) => return PressLane::crashed(why),
        };
        if let Some(answer) = approve.land(&asked) {
            return answer;
        }
        lane.write(move |ctx| Approve::keep(ctx, &asked))
            .unwrap_or_else(PressLane::crashed)
    }

    fn delete(lane: &PressLane, branch: &Branch, key: &str) -> (u16, Value) {
        let asked = key.to_string();
        let deleting = match lane.read(|ctx| Branch::plan(ctx, &asked)) {
            Ok(Ok(deleting)) => deleting,
            Ok(Err(answer)) => return answer,
            Err(why) => return PressLane::crashed(why),
        };
        let verdict = match branch.call(&deleting) {
            Verdict::Stop(answer) => return answer,
            verdict => verdict,
        };
        lane.write(move |ctx| Branch::keep_deleted(ctx, &deleting, verdict))
            .unwrap_or_else(PressLane::crashed)
    }
}
