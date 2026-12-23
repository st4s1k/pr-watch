use prw_core::cli::models::Models;
use prw_core::config::Settings;
use prw_pr::engine::Ctx;
use prw_pr::lane::{CtxLane, DirectCtx};
use prw_sessions::modelnote::ModelNote;
use prw_store::pass::PassEvent;
use prw_store::{door, keep};
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use prw_types::{clock, uncounted};
use serde_json::{json, Value};

use crate::act::NOT_STARTED;
use crate::closes::Close;
use crate::holds::{Hold, Reason};
use crate::pass;
use crate::pass::ReviewPass;
use crate::queue::Entry;
use crate::reviewrules::Rules;
use crate::reviewrules::{self, QUEUES};
use crate::short::Kind;
use crate::start::Start;
use crate::start::MINE;

pub const CARD: &str = "reviewcard";
const RUNNING: &str = "reviewrunning";
const PROMPT: &str = "Use the prw-pr-review skill on {repo} PR {number}";
const PRIVATE_PROMPT: &str =
    "Use the prw-pr-review skill in private mode on my own PR {repo} PR {number}";

struct Queued<'a> {
    key: &'a str,
    entry: &'a Entry,
    held: &'a [Hold],
    mine: bool,
    place: Option<usize>,
    order: Option<usize>,
    waits: bool,
    goes_ahead_since: Option<i64>,
    blocker: Option<Value>,
}

struct QueuedDraft {
    key: String,
    note: Value,
    needs_blocker: bool,
}

struct Drafts {
    queued: Vec<QueuedDraft>,
    cards: Vec<(String, Value)>,
}

pub struct View;

impl View {
    fn queued(card: Queued) -> Value {
        let Queued {
            key,
            entry,
            held,
            mine,
            place,
            order,
            waits,
            goes_ahead_since,
            blocker,
        } = card;
        let (winner, all) = Hold::card(held);
        let by_hours =
            entry.asked.is_none() && held.iter().any(|hold| hold.reason == Reason::Hours);
        let mut fields = serde_json::Map::new();
        fields.insert("why".into(), json!(if by_hours { "hours" } else { "auto" }));
        fields.insert("at".into(), json!(clock::stamp(entry.at)));
        fields.insert("held".into(), json!(winner));
        fields.insert("holds".into(), json!(all));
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
        if let Some(since) = goes_ahead_since {
            fields.insert("waitingSince".into(), json!(clock::stamp(since)));
        }
        if let Some(until) = held
            .iter()
            .find(|hold| hold.reason == Reason::Quiet)
            .and_then(|hold| hold.until)
        {
            fields.insert("quietUntil".into(), json!(clock::stamp(until)));
            fields.insert("pushes".into(), json!(entry.waiting.pushes));
        }
        if let Some(order) = order {
            fields.insert("order".into(), json!(order));
        }
        if mine {
            fields.insert("private".into(), json!(true));
        }
        if let Some(reset) = held
            .iter()
            .find(|hold| hold.reason == Reason::Plan)
            .and_then(|hold| hold.until)
        {
            fields.insert("planUntil".into(), json!(clock::stamp(reset)));
        }
        if let Some(hold) = held.iter().find(|hold| hold.reason == Reason::Usage) {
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
        Value::Object(fields)
    }

    fn with_short(ctx: &Ctx, key: &str, mut note: Value) -> Value {
        if let Some((kind, _)) = Kind::of(ctx.conn, key) {
            note[kind.key] = json!(true);
        }
        note
    }

    fn session_into(ctx: &Ctx, state_dir: &StateDir, session: Option<&str>, phase: &mut Value) {
        let Some(id) = session else {
            return;
        };
        phase["attach"] = json!(format!("ticket-workflow attach {id}"));
        let record = id.parse().ok().and_then(|id| {
            prw_sessions::record::Record::get(ctx.conn, &id)
                .ok()
                .flatten()
        });
        let Some(record) = record else {
            return;
        };
        phase["cli"] = json!(record.cli.word());
        phase["cliName"] = json!(record.cli.name());
        phase["cliWhy"] = json!(record.cli_why);
        phase["continuedFrom"] = json!(record
            .continued_from
            .as_ref()
            .map_or("", prw_types::SessionId::as_str));
        if let Some(model) = ModelNote::of(ctx.conn, record.id.as_str()) {
            phase["model"] = json!(Models::face(state_dir, record.cli, &model));
        }
    }

    fn read_drafts(ctx: &Ctx, state_dir: &StateDir, working: &[String]) -> Result<Drafts, Failure> {
        let waiting = ReviewPass::keys_in(ctx, "queued")?;
        let entries: Vec<_> = Entry::all(ctx.conn)?
            .into_iter()
            .filter(|(key, _)| waiting.contains(key))
            .collect();
        let rules = Rules::read(state_dir);
        let order = Entry::in_order(entries.clone(), &rules, ctx.now);
        let ordered = entries.iter().any(|(_, entry)| entry.placed.is_some());
        let mut free_by_queue = std::collections::HashMap::<&str, usize>::new();
        for (name, _) in QUEUES {
            let busy = working
                .iter()
                .filter(|key| Start::queue_of(ctx, key) == name)
                .count();
            free_by_queue.insert(name, Rules::at_once(state_dir, name).saturating_sub(busy));
        }
        let mut places = std::collections::HashMap::<&str, usize>::new();
        let mut drafts = Vec::new();
        for (index, key) in order.iter().enumerate() {
            let Some((_, entry)) = entries.iter().find(|(name, _)| name == key) else {
                continue;
            };
            if !entry.may_start(rules.background) {
                continue;
            }
            let held = Hold::kept(ctx.conn, key)?;
            let queue = Start::queue_of(ctx, key);
            let free = free_by_queue.get(queue).copied().unwrap_or(0);
            let waits = held.is_empty() && !working.contains(key) && free == 0;
            let place = held.is_empty().then(|| {
                let count = places.entry(queue).or_default();
                *count += 1;
                *count
            });
            let note = Self::queued(Queued {
                key,
                entry,
                held: &held,
                mine: queue == MINE,
                place,
                order: ordered.then_some(index),
                waits,
                goes_ahead_since: entry.goes_ahead_since(&rules, ctx.now),
                blocker: None,
            });
            drafts.push(QueuedDraft {
                key: key.clone(),
                note: Self::with_short(ctx, key, note),
                needs_blocker: held.is_empty() && !waits,
            });
        }
        let cards = Self::read_active(ctx, state_dir, working)?;
        Ok(Drafts {
            queued: drafts,
            cards,
        })
    }

    fn read_active(
        ctx: &Ctx,
        state_dir: &StateDir,
        working: &[String],
    ) -> Result<Vec<(String, Value)>, Failure> {
        let mut cards = Vec::new();
        let mut running = Vec::new();
        let session_minutes = Settings::of(state_dir).session_minutes();
        for (state, paused) in [("running", false), ("ending", false), ("paused", true)] {
            for key in ReviewPass::keys_in(ctx, state)? {
                let since_secs =
                    door::Kept::read(ctx.conn, pass::PASS, &key)?.map_or(0, |kept| kept.since);
                let since = clock::stamp(since_secs);
                let (held, all) = Hold::card(&Hold::kept(ctx.conn, &key)?);
                let review = ReviewPass::of(&key);
                let session_name = review.session(ctx)?;
                let mut phase = json!({
                    "phase": "reviewing", "name": session_name, "session": session_name,
                    "startedAt": since, "since": since, "byHand": review.by_hand(ctx)?,
                    "goesOnNext": review.goes_on_next(ctx)?, "held": held, "holds": all,
                });
                Self::session_into(ctx, state_dir, session_name.as_deref(), &mut phase);
                if let Some((kind, _)) = Kind::of(ctx.conn, &key) {
                    phase[kind.key] = json!(true);
                }
                for (field, event) in [
                    ("queuedAt", PassEvent::Queue),
                    ("begunAt", PassEvent::Start),
                ] {
                    if let Some(moved) =
                        door::MoveRow::newest(ctx.conn, pass::PASS, &key, event.as_str())?
                    {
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
                    let left = session_minutes * 60 + uncounted::since(since_secs, ctx.now);
                    phase["endsAt"] = json!(clock::stamp(since_secs + left));
                    running.push(key.clone());
                }
                cards.push((key, json!({"background": phase})));
            }
        }
        running.sort();
        let mut runs = serde_json::Map::new();
        for (name, _) in QUEUES {
            let keys: Vec<&String> = working
                .iter()
                .filter(|key| Start::queue_of(ctx, key) == name)
                .collect();
            runs.insert(name.into(), json!(keys));
        }
        cards.push((RUNNING.into(), json!({"running": running, "runs": runs})));
        Ok(cards)
    }

    pub(crate) fn write(ctx: &mut Ctx, state_dir: &StateDir, close: &Close) -> Result<(), Failure> {
        Self::write_in(&DirectCtx::on(ctx), state_dir, close)
    }

    pub(crate) fn write_in(
        lane: &impl CtxLane,
        state_dir: &StateDir,
        close: &Close,
    ) -> Result<(), Failure> {
        let working = close.workers_in_lane(lane)?.prs;
        let (running_before, Drafts { queued: drafts, .. }) = lane.read(|ctx| {
            let running = ReviewPass::keys_in(ctx, "running")?;
            let drafts = Self::read_drafts(ctx, state_dir, &working)?;
            Ok::<_, Failure>((running, drafts))
        })??;
        let extra_working: Vec<String> = working
            .into_iter()
            .filter(|key| !running_before.contains(key))
            .collect();
        let mut blockers = std::collections::HashMap::new();
        for draft in drafts {
            if draft.needs_blocker {
                match close.holder_in(lane, &draft.key) {
                    Ok(Some(holder)) => {
                        blockers.insert(draft.key, holder.card());
                    }
                    Ok(None) => {}
                    Err(why) => prw_core::log::action(&format!(
                        "{}: its review card names no session: {}",
                        draft.key, why.line
                    )),
                }
            }
        }
        let dir = state_dir.clone();
        lane.write(move |ctx| {
            prw_store::store::Db::write_step_in(
                ctx,
                |ctx| ctx.conn,
                |ctx| {
                    let mut working = ReviewPass::keys_in(ctx, "running")?;
                    let paused = ReviewPass::keys_in(ctx, "paused")?;
                    for key in extra_working {
                        if !working.contains(&key) && !paused.contains(&key) {
                            working.push(key);
                        }
                    }
                    working.sort();
                    let Drafts {
                        queued: drafts,
                        cards: mut rest,
                    } = Self::read_drafts(ctx, &dir, &working)?;
                    let running_val = rest.pop().map_or_else(|| json!({}), |(_, v)| v);
                    let mut cards = Vec::new();
                    for mut draft in drafts {
                        if draft.needs_blocker {
                            if let Some(holder) = blockers.get(&draft.key) {
                                draft.note["blockedBy"] = holder.clone();
                            }
                        }
                        cards.push((draft.key, json!({"queued": draft.note})));
                    }
                    cards.extend(rest);
                    keep::Keep::on(ctx.conn).note_put(RUNNING, "all", &running_val.to_string())?;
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
                    Ok::<_, Failure>(())
                },
            )
        })?
    }

    pub fn held_prompt(conn: &prw_store::store::Db, key: &str) -> Option<String> {
        let raw = keep::Keep::on(conn).note_get(CARD, key).ok()??;
        let card: prw_answers::reviewnote::ReviewCardNote = match serde_json::from_str(&raw) {
            Ok(note) => note,
            Err(why) => {
                prw_core::log::action(&format!("review note for {key} did not parse: {why}"));
                return None;
            }
        };
        card.queued
            .and_then(|queued| queued.usage_wait)
            .map(|wait| wait.prompt)
            .filter(|prompt| !prompt.is_empty())
    }

    pub fn background(
        conn: &prw_store::store::Db,
        state_dir: &StateDir,
    ) -> prw_answers::background::BackgroundState {
        let kept: Value = keep::Keep::on(conn)
            .note_get(RUNNING, "all")
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_else(|| json!({}));
        let wanted = Settings::of(state_dir).reviews_start_by_themselves();
        let strings = |value: &Value| -> Vec<String> {
            value
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        };
        prw_answers::background::BackgroundState {
            active: wanted,
            asks: true,
            why: (!wanted).then(|| "automatic review is off".to_string()),
            running: strings(&kept["running"]),
            runs: prw_answers::background::BackgroundRuns {
                prs: strings(&kept["runs"]["prs"]),
                mine: strings(&kept["runs"]["mine"]),
            },
            at_once: prw_answers::background::BackgroundAtOnce {
                prs: u32::try_from(Rules::at_once(state_dir, "prs")).unwrap_or(1),
                mine: u32::try_from(Rules::at_once(state_dir, "mine")).unwrap_or(1),
            },
            at_once_most: u32::try_from(reviewrules::MOST).unwrap_or(u32::MAX),
        }
    }
}

#[cfg(test)]
#[path = "tests/view.rs"]
mod tests;
