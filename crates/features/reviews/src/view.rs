//! What a card says of its review, in the words the page reads: Queued with its place in its own queue, your order and
//! what holds it, Reviewing (a pause is the same phase with the time it paused), or why no pass was started. Written by
//! the owner of the passes (here) and read by the cards, one note per PR; the passes that run, by queue, are one note of
//! their own, which `View::background` turns into the status's part.

use prw_core::config::Settings;
use prw_core::pass::PassEvent;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use prw_core::wire::Failure;
use prw_core::{clock, door, keep, uncounted};
use prw_pr::engine::Ctx;
use serde_json::{json, Value};

use crate::act::NOT_STARTED;
use crate::closes::Close;
use crate::holds::Hold;
use crate::pass;
use crate::pass::ReviewPass;
use crate::queue::Entry;
use crate::rules::Rules;
use crate::rules::{self, QUEUES};
use crate::short::Kind;
use crate::start::Start;
use crate::start::MINE;

/// The note the cards read (key: the PR).
pub const CARD: &str = "reviewcard";
/// The passes that run, by queue (key: `all`).
const RUNNING: &str = "reviewrunning";
/// The line a session of yours runs for a pass a limit holds.
const PROMPT: &str = "Use the prw-pr-review skill on {repo} PR {number}";
const PRIVATE_PROMPT: &str =
    "Use the prw-pr-review skill in private mode on my own PR {repo} PR {number}";

/// What a queued entry's card is made of.
struct Queued<'a> {
    key: &'a str,
    entry: &'a Entry,
    held: &'a [Hold],
    mine: bool,
    place: Option<usize>,
    order: Option<usize>,
    waits: bool,
    late: bool,
    blocker: Option<Value>,
}

/// The review card notes the owner of the passes writes.
pub struct View;

impl View {
    /// A queued entry as the page reads it: `place` only while nothing holds it (it counts in its own queue), `why` hours
    /// while the working hours do, `usageWait` while a limit of Settings › Usage does, `blockedBy` while a live session of
    /// the PR that the review cannot close holds it (`Close::blocker`).
    fn queued(card: Queued) -> Value {
        let Queued {
            key,
            entry,
            held,
            mine,
            place,
            order,
            waits,
            late,
            blocker,
        } = card;
        let (winner, all) = Hold::card(held);
        let by_hours = entry.asked.is_none() && held.iter().any(|hold| hold.reason == "hours");
        let mut card = json!({
            "why": if by_hours { "hours" } else { "auto" }, "at": clock::stamp(entry.at), "held": winner, "holds": all,
        });
        let fields = card.as_object_mut().expect("an object");
        if let Some(place) = place {
            fields.insert("place".into(), json!(place));
        }
        if waits {
            fields.insert("waitsForWorker".into(), json!(true));
        }
        if let Some(blocker) = blocker {
            fields.insert("blockedBy".into(), blocker);
        }
        if entry.asked.is_some() {
            fields.insert("asked".into(), json!(true));
        }
        if entry.placed.is_some() {
            fields.insert("placed".into(), json!(true));
        }
        if entry.retry {
            fields.insert("retried".into(), json!(true));
        }
        // it waited long enough to go ahead of the smaller ones
        if late && entry.asked.is_none() && entry.placed.is_none() && !entry.retry {
            fields.insert("waitingSince".into(), json!(clock::stamp(entry.at)));
        }
        if let Some(until) = held
            .iter()
            .find(|hold| hold.reason == "quiet")
            .and_then(|hold| hold.until)
        {
            fields.insert("quietUntil".into(), json!(clock::stamp(until)));
            fields.insert("pushes".into(), json!(entry.pushes));
        }
        if let Some(order) = order {
            fields.insert("order".into(), json!(order));
        }
        if mine {
            fields.insert("private".into(), json!(true));
        }
        if let Some(reset) = held
            .iter()
            .find(|hold| hold.reason == "plan")
            .and_then(|hold| hold.until)
        {
            fields.insert("planUntil".into(), json!(clock::stamp(reset)));
        }
        if let Some(hold) = held.iter().find(|hold| hold.reason == "usage") {
            let prompt = if mine { PRIVATE_PROMPT } else { PROMPT };
            let (repo, number) = PrKey::parts_of(key);
            fields.insert(
            "usageWait".into(),
            json!({
                "limit": hold.limit, "until": hold.until.map(clock::stamp),
                "prompt": prompt.replace("{repo}", repo).replace("{number}", &number.to_string()),
            }),
        );
        }
        card
    }

    /// A short pass is no review: its queued note carries its kind (`checks`, `conflict`), as the page reads it.
    fn with_short(ctx: &Ctx, key: &str, mut note: Value) -> Value {
        if let Some((kind, _)) = Kind::of(ctx.conn, key) {
            note[kind.key] = json!(true);
        }
        note
    }

    pub(crate) fn write(ctx: &mut Ctx, state_dir: &StateDir) -> Result<(), Failure> {
        let waiting = ReviewPass::keys_in(ctx, "queued")?;
        let entries: Vec<_> = Entry::all(ctx.conn)?
            .into_iter()
            .filter(|(key, _)| waiting.contains(key))
            .collect();
        let rules = Rules::read(state_dir);
        let order = Entry::in_order(entries.clone(), ctx.now, rules.max_wait);
        let ordered = entries.iter().any(|(_, entry)| entry.placed.is_some());
        let working = Start::workers(ctx)?;
        let mut places = std::collections::HashMap::<&str, usize>::new();
        let mut cards: Vec<(String, Value)> = Vec::new();
        for (index, key) in order.iter().enumerate() {
            let Some((_, entry)) = entries.iter().find(|(name, _)| name == key) else {
                continue;
            };
            // background off: the pass waits unseen, as the old app's card shows nothing of it
            if !rules.background && entry.asked.is_none() {
                continue;
            }
            let held = Hold::kept(ctx.conn, key)?;
            let queue = Start::queue_of(ctx, key);
            // every worker of its queue is busy with other PRs, and nothing else holds it
            let waits = held.is_empty()
                && !working.contains(key)
                && Start::free(ctx, state_dir, queue)? == 0;
            let place = held.is_empty().then(|| {
                let count = places.entry(queue).or_default();
                *count += 1;
                *count
            });
            // a session of the PR that the review cannot close for itself: the card says whose and since when
            let blocker = if held.is_empty() && !waits {
                Close::blocker(ctx, state_dir, key)?
            } else {
                None
            };
            let note = Self::queued(Queued {
                key,
                entry,
                held: &held,
                mine: queue == MINE,
                place,
                order: ordered.then_some(index),
                waits,
                late: entry.late(ctx.now, rules.max_wait),
                blocker,
            });
            cards.push((
                key.clone(),
                json!({"queued": Self::with_short(ctx, key, note)}),
            ));
        }
        let mut running: Vec<String> = Vec::new();
        let session_minutes = Settings::of(state_dir).session_minutes();
        for (state, paused) in [("running", false), ("ending", false), ("paused", true)] {
            for key in ReviewPass::keys_in(ctx, state)? {
                let since_secs =
                    door::Kept::read(ctx.conn, pass::PASS, &key)?.map_or(0, |kept| kept.since);
                let since = clock::stamp(since_secs);
                let (held, all) = Hold::card(&Hold::kept(ctx.conn, &key)?);
                let review = ReviewPass::of(&key);
                let mut phase = json!({
                    "phase": "reviewing", "name": review.session(ctx)?, "session": review.session(ctx)?,
                    "startedAt": since, "since": since, "byHand": review.by_hand(ctx)?,
                    "goesOnNext": review.goes_on_next(ctx)?, "held": held, "holds": all,
                });
                if let Some((kind, _)) = Kind::of(ctx.conn, &key) {
                    phase[kind.key] = json!(true);
                }
                for (field, event) in [
                    ("queuedAt", PassEvent::Queue),
                    ("begunAt", PassEvent::Start),
                ] {
                    let moved = door::MoveRow::newest(ctx.conn, pass::PASS, &key, event.as_str())?;
                    if let Some(moved) = moved {
                        phase[field] = json!(moved.at);
                    }
                }
                if state == "ending" {
                    phase["ending"] = json!(true);
                }
                if paused {
                    phase["paused"] = json!(since);
                    phase["resume"] = phase["goesOnNext"].clone();
                } else {
                    // the time limit stops it by itself, the time the Mac slept not counted
                    let left = session_minutes * 60 + uncounted::since(since_secs, ctx.now);
                    phase["endsAt"] = json!(clock::stamp(since_secs + left));
                    running.push(key.clone());
                }
                cards.push((key, json!({"background": phase})));
            }
        }
        running.sort();
        // the PRs that hold a worker, by queue: the box's "N busy"
        let mut runs = serde_json::Map::new();
        for (name, _) in QUEUES {
            let keys: Vec<&String> = working
                .iter()
                .filter(|key| Start::queue_of(ctx, key) == name)
                .collect();
            runs.insert(name.into(), json!(keys));
        }
        keep::Keep::on(ctx.conn).note_put(
            RUNNING,
            "all",
            &json!({"running": running, "runs": runs}).to_string(),
        )?;
        for (key, why) in keep::Keep::on(ctx.conn).notes(NOT_STARTED)? {
            if !cards.iter().any(|(name, _)| *name == key) {
                cards.push((key, json!({"notStarted": why})));
            }
        }
        for (key, _) in keep::Keep::on(ctx.conn).notes(CARD)? {
            if !cards.iter().any(|(name, _)| *name == key) {
                keep::Keep::on(ctx.conn).note_del(CARD, &key)?;
            }
        }
        for (key, card) in cards {
            keep::Keep::on(ctx.conn).note_put(CARD, &key, &card.to_string())?;
        }
        Ok(())
    }

    /// The line a session of yours runs for the pass a limit of Settings › Usage holds on `key`; none when no limit holds it.
    pub fn held_prompt(conn: &prw_core::store::Connection, key: &str) -> Option<String> {
        let card: Value =
            serde_json::from_str(&keep::Keep::on(conn).note_get(CARD, key).ok()??).ok()?;
        card["queued"]["usageWait"]["prompt"]
            .as_str()
            .map(String::from)
    }

    /// The status's `background`: whether reviews start by themselves, the passes that run (and by queue), and how many of
    /// each queue run at once and at most. The workers are read from the settings, so a press shows at once.
    pub fn background(conn: &prw_core::store::Connection, state_dir: &StateDir) -> Value {
        let kept: Value = keep::Keep::on(conn)
            .note_get(RUNNING, "all")
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_else(|| json!({}));
        let rules = Rules::read(state_dir);
        let wanted = rules.on || Rules::mine_on(state_dir);
        let at_once: serde_json::Map<String, Value> = QUEUES
            .iter()
            .map(|(name, _)| ((*name).into(), json!(Rules::at_once(state_dir, name))))
            .collect();
        json!({
            "active": wanted, "asks": true, "wanted": wanted, "failing": null, "held": {},
            "why": if wanted { Value::Null } else { json!("automatic review is off") },
            "running": kept.get("running").cloned().unwrap_or_else(|| json!([])),
            "runs": kept.get("runs").cloned().unwrap_or_else(|| json!({"prs": [], "mine": []})),
            "atOnce": at_once, "atOnceMost": rules::MOST, "raiseQuiet": null,
        })
    }
}

#[cfg(test)]
#[path = "tests/view.rs"]
mod tests;
