//! Your mark on a finding of your own PR's private review, as the card's box sends it (`POST /api/action
//! mark-finding`): done, not relevant, left as is, open again, or a pick of whose fix settles a call. Each is one move
//! of the item by you, through the table; one with no row is refused with its line and nothing changes.
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;

use prw_core::keep;
use prw_core::table::Who;
use prw_pr::engine::Ctx;
use prw_pr::item::ItemEvent;
use prw_pr::items::{PrItem, DETAIL};
use prw_pr::request::PullRequest;

use crate::closes::Close;
use crate::press::{Press, Said};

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

/// Your mark on finding `id` of `pr`, a PR of yours, and `why` you say so. An empty mark opens the finding again.
pub fn finding(
    ctx: &mut Ctx,
    state_dir: &StateDir,
    pr: &PrKey,
    id: &str,
    mark: &str,
    why: &str,
) -> Said {
    let (key, toast) = match Press::named(state_dir, pr) {
        Ok(named) => named,
        Err(said) => return said,
    };
    let yours =
        PullRequest::is_open_at(ctx, &key) && ctx.picture(&key).is_ok_and(|picture| picture.mine);
    if !yours {
        return Said::no(format!("{toast} is not one of your open PRs"));
    }
    let Some(event) = event_of(mark) else {
        return Said::no(format!("{toast}: {mark:?} is not a mark"));
    };
    if keep::note_get(ctx.conn, DETAIL, &format!("{key}/{id}")).is_ok_and(|found| found.is_none()) {
        return Said::no(format!("{toast}: no finding {id}"));
    }
    if let Err(why) = PrItem::of(&key, id).advance(ctx, event, Who::You, "") {
        return Said::no(format!("{toast}: {}", why.line));
    }
    let kept = match (mark.strip_prefix("pick:"), why) {
        (Some(side), _) => keep::note_put(ctx.conn, "picked", &format!("{key}/{id}"), side),
        (None, "") => Ok(()),
        (None, why) => keep::note_put(ctx.conn, "said", &format!("{key}/{id}"), why),
    };
    if let Err(why) = kept {
        return Said::no(format!("{toast}: {}", why.line));
    }
    crate::wrongs::Wrongs(ctx).ended(&key, id, mark);
    let _ = Close::check(ctx, state_dir, &key);
    let word = if mark.is_empty() { "open again" } else { mark };
    Said::new(true, format!("{toast}: {id} marked {word}"))
}
