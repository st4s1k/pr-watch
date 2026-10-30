//! Approve and Approve again on a card (`POST /api/approve {"repo", "pr", "head"}`): your approval, once, at the head
//! the last pass offered. A pass at Comments only offers none, a new head takes the offer away.
use std::path::Path;

use prw_core::settings;
use prw_pr::engine::Ctx;
use prw_push::key_of;
use serde_json::{json, Value};

use crate::{claim, github};

pub fn press(ctx: &mut Ctx, state_dir: &Path, request: &Value) -> (u16, Value) {
    let (name, head) = (
        request["repo"].as_str().unwrap_or_default(),
        request["head"].as_str().unwrap_or_default(),
    );
    let number = request["pr"].as_u64().unwrap_or(0);
    let said = |code: u16, ok: bool, message: String| (code, json!({"ok": ok, "message": message}));
    let Some(repo) = settings::repo(state_dir, name).filter(|_| number > 0) else {
        return said(
            400,
            false,
            format!("{name} #{number} is not a PR of a repo prw watches"),
        );
    };
    let key = key_of(&repo.name, number);
    match claim::offered(ctx.conn, &key) {
        Ok(Some(offered)) if offered == head => {}
        Ok(Some(offered)) => {
            return said(
                409,
                false,
                format!("{key} was offered for approval at {offered}, not {head}: it changed"),
            )
        }
        Ok(None) => {
            return said(
                409,
                false,
                format!("{key} has no approval offered: no pass found it ready"),
            )
        }
        Err(why) => return said(500, false, why.line),
    }
    if let Err(line) = github::review(&repo, number, "APPROVE", head, "", &[]) {
        return said(
            502,
            false,
            format!("GitHub did not take the approval: {line}"),
        );
    }
    match claim::offer(ctx.conn, &key, None) {
        Ok(()) => said(200, true, format!("Approved {key} at {head}")),
        Err(why) => said(500, false, why.line),
    }
}
