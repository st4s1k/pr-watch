use prw_fix::press::{Press, Said};
use prw_pr::lane::CtxLane;
use prw_types::prkey::PrKey;
use serde_json::{json, Value};

use crate::presslane::PressLane;
use crate::runtime::AppRuntime;

pub struct FixPress;

impl FixPress {
    pub fn post(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let pr = PrKey::pressed(request);
        let id = Self::text(request, "id").to_string();
        let lane = PressLane::on(runtime);
        lane.guarded(&pr, || Self::posted(&lane, &pr, &id))
    }

    pub fn mark(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let pr = PrKey::pressed(request);
        let id = Self::text(request, "id").to_string();
        let mark = Self::text(request, "mark").to_string();
        let lane = PressLane::on(runtime);
        let (dir, key) = (runtime.state_dir.clone(), pr.clone());
        lane.guarded(&pr, || {
            let said = lane.write(move |ctx| Press::mark(ctx, &dir, &key, &id, &mark));
            said.map_or_else(PressLane::crashed, Self::answer)
        })
    }

    fn text<'a>(request: &'a Value, field: &str) -> &'a str {
        request[field].as_str().unwrap_or_default()
    }

    fn answer((ok, message): Said) -> (u16, Value) {
        let code = if ok { 200 } else { 409 };
        (code, json!({"ok": ok, "message": message}))
    }

    fn posted(lane: &PressLane, pr: &PrKey, id: &str) -> (u16, Value) {
        let runtime = lane.runtime;
        let dir = &runtime.state_dir;
        let opened = lane.read(|ctx| Press::post_open(ctx, dir, pr));
        let watched = match opened {
            Ok(Ok(watched)) => watched,
            Ok(Err(said)) => return Self::answer(said),
            Err(why) => return PressLane::crashed(why),
        };
        let parts = &*runtime.parts;
        let board = parts.board();
        let fixes = match parts.fixes(dir, board.signed_in().then_some(board)) {
            Ok(fixes) => fixes,
            Err(why) => return Self::answer((false, format!("{pr}: not posted: {why}"))),
        };
        let post = fixes.post();
        let (claim_dir, claim_pr, claim_id, repo) = (
            dir.clone(),
            pr.clone(),
            id.to_string(),
            post.resolved(&watched),
        );
        let claimed =
            lane.write(move |ctx| Press::post_claim(ctx, &claim_dir, repo, &claim_pr, &claim_id));
        let posting = match claimed {
            Ok(Ok(posting)) => posting,
            Ok(Err(said)) => return Self::answer(said),
            Err(why) => return PressLane::crashed(why),
        };
        let delivered = post.deliver(&posting.claimed, &posting.reply);
        let (settle_pr, settle_id) = (pr.clone(), id.to_string());
        let said = lane
            .write(move |ctx| Press::post_settle(ctx, &settle_pr, &settle_id, &posting, delivered));
        said.map_or_else(PressLane::crashed, Self::answer)
    }
}
