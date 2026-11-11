//! Your mark on a finding of your own PR's private review, as the card's box sends it (`POST /api/action
//! mark-finding`): done, not relevant, left as is, open again, or a pick of whose fix settles a call. Each is one move
//! of the item by you, through the table; one with no row is refused with its line and nothing changes.
use prw_core::prkey::PrKey;
use std::path::Path;

use prw_core::keep;
use prw_core::settings;
use prw_core::table::Who;
use prw_pr::engine::Ctx;
use prw_pr::item::ItemEvent;
use prw_pr::items::{PrItem, DETAIL};
use prw_pr::request::PullRequest;
use serde_json::Value;

use crate::closes;
use crate::press::{no, said, Said};

/// The item move each mark makes.
fn event_of(mark: &str) -> Option<ItemEvent> {
    match mark {
        "done" => Some(ItemEvent::MarkDone),
        "not relevant" => Some(ItemEvent::NotRelevant),
        "left as is" => Some(ItemEvent::Leave),
        "" => Some(ItemEvent::Reopen),
        "pick:review" | "pick:session" => Some(ItemEvent::Pick),
        _ => None,
    }
}

pub fn finding(ctx: &mut Ctx, state_dir: &Path, request: &Value) -> Said {
    let name = request["repo"].as_str().unwrap_or_default();
    let number = request["pr"].as_u64().unwrap_or_default();
    let id = request["id"].as_str().unwrap_or_default();
    let mark = request["mark"].as_str().unwrap_or_default();
    if settings::repo(state_dir, name).is_none() || number == 0 {
        return no("which PR?");
    }
    let (key, toast) = (
        PrKey::new(name, number).to_string(),
        format!("{name} #{number}"),
    );
    let yours =
        PullRequest::is_open_at(ctx, &key) && ctx.picture(&key).is_ok_and(|picture| picture.mine);
    if !yours {
        return no(format!("{toast} is not one of your open PRs"));
    }
    let Some(event) = event_of(mark) else {
        return no(format!("{toast}: {mark:?} is not a mark"));
    };
    if keep::note_get(ctx.conn, DETAIL, &format!("{key}/{id}")).is_ok_and(|found| found.is_none()) {
        return no(format!("{toast}: no finding {id}"));
    }
    if let Err(why) = PrItem::of(&key, id).advance(ctx, event, Who::You, "") {
        return no(format!("{toast}: {}", why.line));
    }
    let why = request["why"].as_str().unwrap_or_default();
    let kept = match (mark.strip_prefix("pick:"), why) {
        (Some(side), _) => keep::note_put(ctx.conn, "picked", &format!("{key}/{id}"), side),
        (None, "") => Ok(()),
        (None, why) => keep::note_put(ctx.conn, "said", &format!("{key}/{id}"), why),
    };
    if let Err(why) = kept {
        return no(format!("{toast}: {}", why.line));
    }
    crate::wrongs::Wrongs(ctx).ended(&key, id, mark);
    let _ = closes::check(ctx, state_dir, &key);
    let word = if mark.is_empty() { "open again" } else { mark };
    said(true, format!("{toast}: {id} marked {word}"))
}
