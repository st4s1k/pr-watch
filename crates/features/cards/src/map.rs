//! The Stages map's data, GET /api/map?repo=&number=: where a PR stands, what it went through and what is left, from
//! the moves and states prw keeps. A review's (`/api/map/review`) is the same from its pass, with the PR's `review`
//! key, `repo`, `number` and `author` for its head.
use prw_core::door;
use prw_core::table::{Owner, Registry, TableDef};
use prw_core::wire::Failure;
use prw_core::{clock, store::Connection};
use serde_json::{json, Value};

use crate::read::{self, PR};
use crate::rounds;

pub enum Which {
    /// A PR of yours: its own states.
    Pr,
    /// A teammate's PR you review: its review's pass.
    Review,
    /// A ticket: its steps, Reading to Done, with the PRs it has.
    Ticket,
}

/// The kind of owner a state has, as the diagram colours it.
pub fn kind(owner: Owner) -> &'static str {
    match owner {
        Owner::Session(_) | Owner::Itself => "session",
        Owner::App => "app",
        Owner::You => "you",
        Owner::Github => "github",
        Owner::Nobody => "stopped",
    }
}

fn word<'a>(table: &'a TableDef, id: &'a str) -> &'a str {
    table.state(id).map_or(id, |state| state.word)
}

/// The way from `from` to an end state, one state per step, never through a hold.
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

pub fn map(
    conn: &Connection,
    reg: &Registry,
    key: &str,
    which: &Which,
    stopped: bool,
) -> Result<Option<Value>, Failure> {
    let (tbl, part) = match which {
        Which::Pr => (PR, "pr"),
        Which::Review => ("pass", "review"),
        Which::Ticket => ("step", "step"),
    };
    let (Some(table), Some(kept)) = (reg.table(tbl), door::read(conn, tbl, key)?) else {
        return Ok(None);
    };
    let moves: Vec<_> = door::moves(conn, 0)?
        .into_iter()
        .filter(|row| row.tbl == tbl && row.key == key && !row.refused)
        .collect();
    let mut done = Vec::<Value>::new();
    let mut ids = Vec::<&str>::new();
    for row in &moves {
        if !ids.contains(&row.to.as_str()) {
            ids.push(&row.to);
        }
    }
    for id in ids.iter().filter(|id| **id != kept.state) {
        let into: Vec<_> = moves.iter().filter(|row| row.to == **id).collect();
        let (first, last) = (into.first(), into.last());
        let owner = table.state(id).map_or(Owner::Nobody, |state| state.owner);
        let mut row = json!({
            "table": part, "state": word(table, id), "label": word(table, id), "kind": kind(owner),
            "first": first.map(|row| row.at.clone()), "last": last.map(|row| row.at.clone()), "count": into.len(),
            "by": last.map(|row| row.by.clone()), "why": last.map(|row| row.why.clone()),
        });
        if matches!(which, Which::Review) {
            row["rounds"] = json!(if *id == "running" {
                rounds::of(&moves)
            } else {
                Vec::new()
            });
        }
        done.push(row);
    }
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
    let cards = read::all(conn, reg)?;
    let me = cards.iter().find(|card| card.key == key);
    let ticket = match which {
        Which::Ticket => key.to_string(),
        _ => me.map(|card| card.pic.ticket.clone()).unwrap_or_default(),
    };
    let prs: Vec<Value> = cards
        .iter()
        .filter(|card| !ticket.is_empty() && card.pic.ticket == ticket)
        .map(|card| json!({"pr": card.key, "state": card.word, "label": card.say()}))
        .collect();
    let started = moves.first().map(|row| row.to.as_str());
    // A ticket's or PR's history that starts after it began is partial; a pass has no opening to be kept from.
    let whole: &[&str] = match which {
        Which::Ticket => &["read", "plan"],
        _ => &["draft", "in_review"],
    };
    let partial = !matches!(which, Which::Review) && started.is_some_and(|id| !whole.contains(&id));
    let mut answer = json!({
        "ok": true, "pr": key, "title": "", "ticket": (!ticket.is_empty()).then_some(ticket), "story": null, "prs": prs,
        "done": done, "taken": taken, "toGo": going,
        "now": {
            "part": part, "state": word(table, &kept.state), "label": word(table, &kept.state),
            "since": clock::stamp(kept.since),
            "words": me.map_or(String::new(), |card| card.say()),
            "running": !ended && !kept.parked && !stopped && matches!(owner, Owner::Session(_) | Owner::Itself | Owner::App),
        },
        "keptFrom": moves.first().map(|row| row.at.clone()),
        "partial": partial,
    });
    if matches!(which, Which::Review) {
        let (repo, number) = key.split_once('#').unwrap_or((key, ""));
        answer["review"] = json!(key);
        answer["repo"] = json!(repo);
        answer["number"] = json!(number.parse::<u64>().unwrap_or(0));
        answer["author"] = json!(me.map_or("", |card| card.pic.author.as_str()));
    }
    Ok(Some(answer))
}
