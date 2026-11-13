//! A teammate's PR's Stages map, GET /api/map/review: the ten states it went through and is in. Nothing is kept for
//! it: Now is the card's band (`Turn::stage`), Done is walked from the kept pass moves, and the rounds are the ones the
//! card already reads (`rounds.rs`).
use prw_core::door::{self, MoveRow};
use prw_core::prkey::PrKey;
use prw_core::table::TableDef;
use prw_core::wire::Failure;
use prw_core::{clock, store::Connection};
use serde_json::{json, Value};

use crate::card::Card;
use crate::map::{kind, ticket_prs};
use crate::reviewed::{self, Reviewed};
use crate::rounds;
use crate::turn::Turn;

/// One step of the walk: the state it went to, from where, and the move's own facts.
struct Step {
    from: Option<Reviewed>,
    to: Reviewed,
    at: String,
    by: String,
    why: String,
}

/// The states the pass moves went through, as the ten-state table says them. A pass that ended by `done` is the
/// card's own state (`now`) when it is the last move and `now` is one a review leaves; any other ended pass the author's.
fn walk(pass: &[MoveRow], now: Reviewed) -> Vec<Step> {
    let mut steps: Vec<Step> = Vec::new();
    for (number, row) in pass.iter().enumerate() {
        let last = number + 1 == pass.len();
        let to = match row.to.as_str() {
            "queued" => Reviewed::Queued,
            "running" => Reviewed::ReviewingNow,
            "ended" if row.event == "done" => {
                if last && reviewed::AFTER.contains(&now) {
                    now
                } else {
                    Reviewed::AuthorsTurn
                }
            }
            "ended" => Reviewed::YourTurn,
            _ => continue,
        };
        let from = steps.last().map(|step| step.to);
        if from != Some(to) {
            steps.push(Step {
                from,
                to,
                at: row.at.clone(),
                by: row.by.clone(),
                why: row.why.clone(),
            });
        }
    }
    steps
}

/// The row of a state the PR went through: when it first and last came, how often, and by what.
fn done_row(table: &TableDef, steps: &[Step], state: Reviewed, pass: &[MoveRow]) -> Value {
    let into: Vec<&Step> = steps.iter().filter(|step| step.to == state).collect();
    let (first, last) = (into.first(), into.last());
    let owner = table.state(state.id()).map(|def| def.owner);
    json!({
        "table": "review", "state": state.word(), "label": state.word(),
        "kind": owner.map_or("stopped", kind),
        "first": first.map(|step| step.at.clone()), "last": last.map(|step| step.at.clone()), "count": into.len(),
        "by": last.map(|step| step.by.clone()), "why": last.map(|step| step.why.clone()),
        "rounds": if state == Reviewed::ReviewingNow { rounds::of(pass) } else { Vec::new() },
    })
}

/// A teammate's PR's map.
pub struct ReviewMap<'a> {
    card: &'a Card,
}

impl<'a> ReviewMap<'a> {
    pub fn new(card: &'a Card) -> Self {
        Self { card }
    }

    /// The map; `cards` are all the cards, for the ticket's other PRs.
    pub fn json(&self, conn: &Connection, cards: &[Card]) -> Result<Value, Failure> {
        let (card, key) = (self.card, self.card.key.as_str());
        let now = Turn::new(card).stage();
        let pass: Vec<MoveRow> = door::moves(conn, 0)?
            .into_iter()
            .filter(|row| row.tbl == "pass" && row.key == key && !row.refused)
            .collect();
        let mut steps = walk(&pass, now);
        if steps.last().map(|step| step.to) != Some(now) {
            let after = steps
                .last()
                .map_or(0, |step| clock::parse(&step.at).unwrap_or(0));
            let at = clock::stamp(after.max(card.since));
            steps.push(Step {
                from: steps.last().map(|step| step.to),
                to: now,
                at,
                by: "check".into(),
                why: String::new(),
            });
        }
        let mut seen: Vec<Reviewed> = Vec::new();
        for step in &steps {
            if !seen.contains(&step.to) {
                seen.push(step.to);
            }
        }
        let table = reviewed::table();
        let done: Vec<Value> = seen
            .iter()
            .filter(|state| **state != now)
            .map(|state| done_row(&table, &steps, *state, &pass))
            .collect();
        let taken: Vec<String> = steps
            .iter()
            .map(|step| {
                let from = step.from.map_or("", Reviewed::word);
                format!("review:{from}>{}", step.to.word())
            })
            .collect();
        let going: Vec<Value> = now
        .way()
        .iter()
        .map(|state| json!({"part": "review", "state": state.word(), "label": state.word(), "who": state.who()}))
        .collect();
        let ticket = card.pic.ticket.clone();
        let (repo, number) = PrKey::parts_of(key);
        Ok(json!({
            "ok": true, "pr": key, "title": "", "ticket": (!ticket.is_empty()).then_some(&ticket), "story": null,
            "prs": ticket_prs(cards, &ticket),
            "done": done, "taken": taken, "toGo": going,
            "now": {
                "part": "review", "state": now.word(), "label": now.word(),
                "since": steps.last().map(|step| step.at.clone()), "words": now.who(),
                "running": now == Reviewed::ReviewingNow,
            },
            "keptFrom": pass.first().map(|row| row.at.clone()),
            "partial": false,
            "review": key, "repo": repo, "number": number, "author": card.pic.author,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(event: &str, from: &str, to: &str) -> MoveRow {
        MoveRow {
            id: 0,
            tbl: "pass".into(),
            key: "orders#1".into(),
            event: event.into(),
            from: from.into(),
            to: to.into(),
            by: "app".into(),
            at: "2026-11-02T10:00:00Z".into(),
            why: String::new(),
            version: 1,
            refused: false,
        }
    }

    fn states(steps: &[Step]) -> Vec<Reviewed> {
        steps.iter().map(|step| step.to).collect()
    }

    #[test]
    fn a_pass_that_ended_by_done_is_the_cards_state_when_it_is_the_last_move() {
        let pass = [
            row("queue", "", "queued"),
            row("start", "queued", "running"),
            row("done", "running", "ended"),
        ];
        let kept = walk(&pass, Reviewed::Ready);
        assert_eq!(
            states(&kept),
            [Reviewed::Queued, Reviewed::ReviewingNow, Reviewed::Ready]
        );
        let merged = walk(&pass, Reviewed::Merged);
        assert_eq!(
            merged.last().map(|step| step.to),
            Some(Reviewed::AuthorsTurn)
        );
    }

    #[test]
    fn a_stopped_pass_and_a_pause_walk_to_your_turn_and_nowhere() {
        let pass = [
            row("queue", "", "queued"),
            row("start", "queued", "running"),
            row("pause", "running", "paused"),
            row("resume", "paused", "running"),
            row("stop", "running", "ended"),
        ];
        assert_eq!(
            states(&walk(&pass, Reviewed::YourTurn)),
            [Reviewed::Queued, Reviewed::ReviewingNow, Reviewed::YourTurn]
        );
    }
}
