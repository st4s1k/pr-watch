use prw_pr::engine::{Ctx, HAND_TICKED};
use prw_store::keep;
use serde_json::Value;

use crate::branch::Branch;

type Answer = (u16, Value);

pub struct Hand;

impl Hand {
    fn kept(ctx: &Ctx, key: &str) -> Result<Vec<String>, String> {
        match keep::Keep::on(ctx.conn).note_get(HAND_TICKED, key) {
            Ok(None) => Ok(Vec::new()),
            Ok(Some(kept)) => serde_json::from_str(&kept)
                .map_err(|_| format!("the steps ticked by hand on {key} could not be read")),
            Err(why) => Err(why.line),
        }
    }

    pub fn tick(ctx: &mut Ctx, request: &Value) -> Answer {
        let (Some(key), Some(step), Some(ticked)) = (
            Branch::asked(request),
            request["step"].as_str().filter(|step| !step.is_empty()),
            request["ticked"].as_bool(),
        ) else {
            return Branch::said(
                400,
                false,
                "send {\"repo\": <name>, \"pr\": <number>, \"step\": <text>, \"ticked\": <true|false>}",
            );
        };
        if let Err(answer) = Branch::merged(ctx, &key) {
            return answer;
        }
        let mut kept = match Self::kept(ctx, &key) {
            Ok(kept) => kept,
            Err(why) => return Branch::said(500, false, why),
        };
        kept.retain(|one| one != step);
        if ticked {
            kept.push(step.to_string());
        }
        match keep::Keep::on(ctx.conn).note_put(
            HAND_TICKED,
            &key,
            &serde_json::json!(kept).to_string(),
        ) {
            Ok(()) => Branch::said(
                200,
                true,
                format!("{step}: {}", if ticked { "checked" } else { "not checked" }),
            ),
            Err(why) => Branch::said(500, false, why.line),
        }
    }
}

#[cfg(test)]
#[path = "tests/hand.rs"]
mod tests;
