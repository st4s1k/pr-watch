use prw_answers::refusal::Refusal;
use prw_fix::press::{Press, Said};
use prw_pr::lane::CtxLane;
use prw_types::prkey::PrKey;
use serde_json::{json, Value};

use crate::mergepress::MergePress;
use crate::presslane::PressLane;
use crate::runtime::AppRuntime;

pub struct FixPress;

impl FixPress {
    pub fn post_typed(runtime: &AppRuntime, pr: &PrKey, id: &str) -> Result<String, Refusal> {
        let lane = PressLane::on(runtime);
        let reply = lane.guarded(pr, || Self::posted(&lane, pr, id));
        let message = MergePress::from_reply(reply.0, &reply.1)?;
        runtime.nudge();
        Ok(message)
    }

    pub fn mark_typed(
        runtime: &AppRuntime,
        pr: &PrKey,
        id: &str,
        mark: &str,
    ) -> Result<String, Refusal> {
        let lane = PressLane::on(runtime);
        let (dir, key, owned_id, owned_mark) = (
            runtime.state_dir.clone(),
            pr.clone(),
            id.to_string(),
            mark.to_string(),
        );
        let reply = lane.guarded(pr, || {
            let said = lane.write(move |ctx| Press::mark(ctx, &dir, &key, &owned_id, &owned_mark));
            said.map_or_else(PressLane::crashed, Self::answer)
        });
        let message = MergePress::from_reply(reply.0, &reply.1)?;
        runtime.nudge();
        Ok(message)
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
