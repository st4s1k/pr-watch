use prw_core::table::{Owner, TableDef};
use prw_store::door;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::failure::Failure;
use serde_json::{json, Value};

use crate::card::{Card, PR};

pub enum Which {
    Pr,
    Ticket,
}

pub fn kind(owner: Owner) -> &'static str {
    match owner {
        Owner::Session(_) | Owner::Itself => "session",
        Owner::App => "app",
        Owner::You => "you",
        Owner::Github | Owner::Teammates => "github",
        Owner::Nobody => "stopped",
    }
}

fn word<'a>(table: &'a TableDef, id: &'a str) -> &'a str {
    if id == prw_pr::pr::LEGACY_WAITS_FOR_GITHUB {
        return "Waits for GitHub";
    }
    table.state(id).map_or(id, |state| state.word)
}

fn way(table: &TableDef, from: &str) -> Vec<String> {
    let mut seen = vec![from.to_string()];
    let mut queue = vec![vec![from.to_string()]];
    while !queue.is_empty() {
        let path = queue.remove(0);
        let last = path.last().cloned().unwrap_or_default();
        if table.state(&last).is_some_and(|state| state.end) && path.len() > 1 {
            return path;
        }
        for row in table.next_from(&last).filter(|row| row.event != "hold") {
            if !seen.iter().any(|id| id == row.to) {
                seen.push(row.to.to_string());
                queue.push([path.clone(), vec![row.to.to_string()]].concat());
            }
        }
    }
    Vec::new()
}

pub fn ticket_prs(cards: &[Card], ticket: &str) -> Vec<Value> {
    cards
        .iter()
        .filter(|card| {
            !ticket.is_empty()
                && card
                    .pic
                    .ticket
                    .as_ref()
                    .is_some_and(|one| one.as_str() == ticket)
        })
        .map(|card| json!({"pr": card.key, "state": card.word, "label": card.say()}))
        .collect()
}

impl Which {
    fn done_rows(
        table: &TableDef,
        part: &str,
        moves: &[door::MoveRow],
        current: &str,
    ) -> Vec<Value> {
        let mut ids = Vec::<&str>::new();
        for row in moves {
            if !ids.contains(&row.to.as_str()) {
                ids.push(&row.to);
            }
        }
        ids.iter()
            .filter(|id| **id != current)
            .map(|id| {
                let into: Vec<_> = moves.iter().filter(|row| row.to == **id).collect();
                let (first, last) = (into.first(), into.last());
                let owner = table.state(id).map_or_else(
                    || {
                        if *id == prw_pr::pr::LEGACY_WAITS_FOR_GITHUB {
                            Owner::Github
                        } else {
                            Owner::Nobody
                        }
                    },
                    |state| state.owner,
                );
                json!({
                    "table": part, "state": word(table, id), "label": word(table, id), "kind": kind(owner),
                    "first": first.map(|row| row.at.clone()), "last": last.map(|row| row.at.clone()), "count": into.len(),
                    "by": last.map(|row| row.by.clone()), "why": last.map(|row| row.why.clone()),
                })
            })
            .collect()
    }

    fn gate_now(
        &self,
        conn: &Db,
        key: &str,
        state: &str,
    ) -> Result<(String, Option<String>), Failure> {
        if state != "waiting_for_gate" {
            return Ok((String::new(), None));
        }
        let note_kind = match self {
            Which::Ticket => "ticket-gate",
            Which::Pr => prw_pr::engine::GATE_NOTE,
        };
        let parsed = prw_store::keep::Keep::on(conn)
            .note_get(note_kind, key)?
            .and_then(|text| serde_json::from_str::<Value>(&text).ok());
        let limit = parsed
            .as_ref()
            .and_then(|one| one["limit"].as_str())
            .unwrap_or("")
            .to_string();
        let until = parsed
            .as_ref()
            .and_then(|one| one["until"].as_i64())
            .map(clock::stamp);
        Ok((limit, until))
    }

    pub fn map(
        &self,
        conn: &Db,
        reg: &Registry,
        key: &str,
        stopped: bool,
    ) -> Result<Option<Value>, Failure> {
        let (tbl, part) = match self {
            Which::Pr => (PR, "pr"),
            Which::Ticket => ("step", "step"),
        };
        let (Some(table), Some(kept)) = (reg.table(tbl), door::Kept::read(conn, tbl, key)?) else {
            return Ok(None);
        };
        let moves = door::MoveRow::of_key(conn, tbl, key)?;
        let done = Self::done_rows(table, part, &moves, &kept.state);
        let taken: Vec<String> = moves
            .iter()
            .filter(|row| !row.from.is_empty())
            .map(|row| format!("{part}:{}>{}", word(table, &row.from), word(table, &row.to)))
            .collect();
        let def = table.state(&kept.state);
        let owner = def.map_or(Owner::Nobody, |state| state.owner);
        let ended = def.is_some_and(|state| state.end);
        let going: Vec<Value> = way(table, &kept.state)
            .iter()
            .skip(1)
            .map(|id| json!({"part": part, "state": word(table, id), "label": word(table, id), "who": ""}))
            .collect();
        let cards = Card::all(conn, reg)?;
        let me = cards.iter().find(|card| card.key == key);
        let ticket = match self {
            Which::Ticket => key.to_string(),
            Which::Pr => me
                .and_then(|card| card.pic.ticket.as_ref())
                .map_or_else(String::new, ToString::to_string),
        };
        let active = if kept.state == "waiting_for_gate" {
            false
        } else {
            match (self, owner) {
                (Which::Pr, Owner::Session(kind)) => prw_store::keep::Keep::on(conn)
                    .session_lives(kind.word(), &ticket, key)
                    .unwrap_or_default(),
                (_, Owner::Session(_) | Owner::Itself | Owner::App) => true,
                _ => false,
            }
        };
        let (gate_words, gate_until) = self.gate_now(conn, key, &kept.state)?;
        let prs = ticket_prs(&cards, &ticket);
        let started = moves.first().map(|row| row.to.as_str());
        let whole: &[&str] = match self {
            Which::Ticket => &["read", "plan"],
            Which::Pr => &["draft", "in_review"],
        };
        let partial = started.is_some_and(|id| !whole.contains(&id));
        let now_words = if gate_words.is_empty() {
            me.map_or(String::new(), Card::stage_words)
        } else {
            gate_words
        };
        let mut now_obj = json!({
            "part": part, "state": word(table, &kept.state), "label": word(table, &kept.state),
            "since": clock::stamp(kept.since),
            "words": now_words,
            "running": !ended && !kept.parked && !stopped && active,
        });
        if let Some(until) = gate_until {
            now_obj["until"] = json!(until);
        }
        Ok(Some(json!({
            "ok": true, "pr": key, "title": "", "ticket": (!ticket.is_empty()).then_some(ticket), "story": null, "prs": prs,
            "done": done, "taken": taken, "toGo": going,
            "now": now_obj,
            "keptFrom": moves.first().map(|row| row.at.clone()),
            "partial": partial,
        })))
    }
}

#[cfg(test)]
#[path = "tests/map.rs"]
mod tests;
