use prw_core::table::TableDef;
use prw_store::door::{self, MoveRow};
use prw_store::store::Connection;
use prw_types::clock;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use serde_json::{json, Value};

use crate::card::Card;
use crate::map::{kind, ticket_prs};
use crate::place::Place;
use crate::reviewed::{self, Reviewed};

struct Step {
    from: Option<Reviewed>,
    to: Reviewed,
    at: String,
    by: String,
    why: String,
}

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

fn done_row(table: &TableDef, steps: &[Step], state: Reviewed, pass: &[MoveRow]) -> Value {
    let word = table.state(state.id()).map_or("", |def| def.word);
    let into: Vec<&Step> = steps.iter().filter(|step| step.to == state).collect();
    let (first, last) = (into.first(), into.last());
    let owner = table.state(state.id()).map(|def| def.owner);
    json!({
        "table": "review", "state": word, "label": word,
        "kind": owner.map_or("stopped", kind),
        "first": first.map(|step| step.at.clone()), "last": last.map(|step| step.at.clone()), "count": into.len(),
        "by": last.map(|step| step.by.clone()), "why": last.map(|step| step.why.clone()),
        "rounds": if state == Reviewed::ReviewingNow { ReviewMap::rounds(pass) } else { Vec::new() },
    })
}

pub struct ReviewMap<'a> {
    card: &'a Card,
}

impl<'a> ReviewMap<'a> {
    pub fn new(card: &'a Card) -> Self {
        Self { card }
    }

    fn rounds(moves: &[MoveRow]) -> Vec<Value> {
        let mut rounds: Vec<Value> = Vec::new();
        for row in moves {
            match (row.from.as_str(), row.to.as_str()) {
                ("queued" | "ended", "running") => rounds.push(json!({
                    "at": row.at,
                    "kind": if row.from == "ended" { "recheck" } else { "review" },
                    "outcome": "running",
                })),
                ("running" | "paused" | "ending", "ended") => {
                    if let Some(last) = rounds.last_mut() {
                        last["outcome"] = json!(Self::outcome(&row.event));
                    }
                }
                _ => {}
            }
        }
        rounds
    }

    fn outcome(event: &str) -> &'static str {
        match event {
            "done" => "reviewed",
            "stop" => "stopped",
            "hung" => "hung",
            _ => "dropped",
        }
    }

    pub fn json(&self, conn: &Connection, cards: &[Card]) -> Result<Value, Failure> {
        let (card, key) = (self.card, self.card.key.as_str());
        let now = Place::new(card).stage();
        let pass: Vec<MoveRow> = door::MoveRow::since(conn, 0)?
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
        let found_any = card.found_any();
        let table = Reviewed::table_of(found_any);
        let word = |state: Reviewed| state.word_of(found_any);
        let done: Vec<Value> = seen
            .iter()
            .filter(|state| **state != now)
            .map(|state| done_row(&table, &steps, *state, &pass))
            .collect();
        let taken: Vec<String> = steps
            .iter()
            .map(|step| {
                let from = step.from.map_or("", word);
                format!("review:{from}>{}", word(step.to))
            })
            .collect();
        let going: Vec<Value> = now
        .way()
        .iter()
        .map(|state| json!({"part": "review", "state": word(*state), "label": word(*state), "who": state.who()}))
        .collect();
        let ticket = card
            .pic
            .ticket
            .as_ref()
            .map_or("", prw_types::TicketKey::as_str);
        let (repo, number) = PrKey::parts_of(key);
        Ok(json!({
            "ok": true, "pr": key, "title": "", "ticket": (!ticket.is_empty()).then_some(ticket), "story": null,
            "prs": ticket_prs(cards, ticket),
            "done": done, "taken": taken, "toGo": going,
            "now": {
                "part": "review", "state": word(now), "label": word(now),
                "since": steps.last().map(|step| step.at.clone()), "words": now.who(),
                "running": now == Reviewed::ReviewingNow,
            },
            "keptFrom": pass.first().map(|row| row.at.clone()),
            "partial": false, "foundAny": found_any,
            "review": key, "repo": repo, "number": number, "author": card.pic.author,
        }))
    }
}

#[cfg(test)]
#[path = "tests/review_map.rs"]
mod tests;
