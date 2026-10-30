//! What a card says of its review: Queued with its place and what holds it, Reviewing, Paused, or why no pass was
//! started. Written by the owner of the passes (here) and read by the cards, one note per PR.
use std::path::Path;

use prw_core::wire::Failure;
use prw_core::{clock, door, keep};
use prw_pr::engine::Ctx;
use serde_json::{json, Value};

use crate::act::NOT_STARTED;
use crate::{holds, pass, queue, rules};

/// The note the cards read (key: the PR).
pub const CARD: &str = "reviewcard";

pub fn write(ctx: &mut Ctx, state_dir: &Path) -> Result<(), Failure> {
    let queued = pass::keys_in(ctx, "queued")?;
    let entries: Vec<_> = queue::all(ctx.conn)?
        .into_iter()
        .filter(|(key, _)| queued.contains(key))
        .collect();
    let order = queue::in_order(entries.clone(), ctx.now, rules::read(state_dir).max_wait);
    let mut cards: Vec<(String, Value)> = Vec::new();
    for (place, key) in order.iter().enumerate() {
        let Some((_, entry)) = entries.iter().find(|(name, _)| name == key) else {
            continue;
        };
        let (held, all) = holds::card(&holds::kept(ctx.conn, key)?);
        cards.push((
            key.clone(),
            json!({"queued": {
                "why": if entry.asked.is_some() { "asked" } else { "auto" }, "place": place + 1,
                "at": clock::stamp(entry.at), "held": held, "holds": all,
            }}),
        ));
    }
    for (state, phase) in [("running", "reviewing"), ("paused", "paused")] {
        for key in pass::keys_in(ctx, state)? {
            let since = door::read(ctx.conn, pass::PASS, &key)?.map_or(0, |kept| kept.since);
            let (held, all) = holds::card(&holds::kept(ctx.conn, &key)?);
            cards.push((
                key.clone(),
                json!({"background": {
                    "phase": phase, "session": pass::session(ctx, &key)?, "since": clock::stamp(since),
                    "byHand": pass::by_hand(ctx, &key)?, "goesOnNext": pass::goes_on_next(ctx, &key)?,
                    "held": held, "holds": all,
                }}),
            ));
        }
    }
    for (key, why) in keep::notes(ctx.conn, NOT_STARTED)? {
        if !cards.iter().any(|(name, _)| *name == key) {
            cards.push((key, json!({"notStarted": why})));
        }
    }
    for (key, _) in keep::notes(ctx.conn, CARD)? {
        if !cards.iter().any(|(name, _)| *name == key) {
            keep::note_del(ctx.conn, CARD, &key)?;
        }
    }
    for (key, card) in cards {
        keep::note_put(ctx.conn, CARD, &key, &card.to_string())?;
    }
    Ok(())
}
