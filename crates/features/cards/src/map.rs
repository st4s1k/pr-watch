use prw_core::door;
use prw_core::table::{Owner, Registry, TableDef};
use prw_core::wire::Failure;
use prw_core::{clock, store::Connection};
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
        Owner::Github => "github",
        Owner::Nobody => "stopped",
    }
}

fn word<'a>(table: &'a TableDef, id: &'a str) -> &'a str {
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
        .filter(|card| !ticket.is_empty() && card.pic.ticket == ticket)
        .map(|card| json!({"pr": card.key, "state": card.word, "label": card.say()}))
        .collect()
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
        Which::Ticket => ("step", "step"),
    };
    let (Some(table), Some(kept)) = (reg.table(tbl), door::Kept::read(conn, tbl, key)?) else {
        return Ok(None);
    };
    let moves: Vec<_> = door::MoveRow::since(conn, 0)?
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
        let row = json!({
            "table": part, "state": word(table, id), "label": word(table, id), "kind": kind(owner),
            "first": first.map(|row| row.at.clone()), "last": last.map(|row| row.at.clone()), "count": into.len(),
            "by": last.map(|row| row.by.clone()), "why": last.map(|row| row.why.clone()),
        });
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
    let cards = Card::all(conn, reg)?;
    let me = cards.iter().find(|card| card.key == key);
    let ticket = match which {
        Which::Ticket => key.to_string(),
        _ => me.map(|card| card.pic.ticket.clone()).unwrap_or_default(),
    };
    let active = match (which, owner) {
        (Which::Pr, Owner::Session(kind)) => prw_sessions::record::Record::live(conn)
            .unwrap_or_default()
            .into_iter()
            .any(|one| {
                one.kind == kind
                    && if kind == prw_core::session::Kind::Build {
                        !ticket.is_empty() && one.key == ticket
                    } else {
                        one.pr == key
                    }
            }),
        (_, Owner::Session(_) | Owner::Itself | Owner::App) => true,
        _ => false,
    };
    let prs = ticket_prs(&cards, &ticket);
    let started = moves.first().map(|row| row.to.as_str());
    let whole: &[&str] = match which {
        Which::Ticket => &["read", "plan"],
        Which::Pr => &["draft", "in_review"],
    };
    let partial = started.is_some_and(|id| !whole.contains(&id));
    Ok(Some(json!({
        "ok": true, "pr": key, "title": "", "ticket": (!ticket.is_empty()).then_some(ticket), "story": null, "prs": prs,
        "done": done, "taken": taken, "toGo": going,
        "now": {
            "part": part, "state": word(table, &kept.state), "label": word(table, &kept.state),
            "since": clock::stamp(kept.since),
            "words": me.map_or(String::new(), |card| card.say()),
            "running": !ended && !kept.parked && !stopped && active,
        },
        "keptFrom": moves.first().map(|row| row.at.clone()),
        "partial": partial,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stages::Stages;

    #[test]
    fn stages_only_marks_session_state_running_while_its_session_lives() {
        let dir = std::env::temp_dir().join(format!("prw-card-map-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let conn = prw_core::store::open(&dir.join("pr-watch.db")).unwrap();
        let mut reg = Registry::default();
        prw_pr::register(&mut reg);
        conn.execute(
            "INSERT INTO states (tbl, key, state, version, since, \"by\", why, owner_job, parked)
             VALUES ('pr', 'orders#167', 'fixing', 9, 1000, 'app', 'findings read in the picture', 'fix-orders#167-9', 0)",
            [],
        )
        .unwrap();
        let got = map(&conn, &reg, "orders#167", &Which::Pr, false)
            .unwrap()
            .unwrap();
        assert_eq!(got["now"]["running"], false, "{got}");
        let stages = Stages::of(&got, &reg, 1000).unwrap();
        assert_eq!(stages["tone"], "waits", "{stages}");

        conn.execute(
            "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, began)
             VALUES ('ORD-5-orders-167-fix', 'fix', 'ORD-5', 'orders#167', 'fix-orders#167-9', 'h', '', 1, 'working', 1)",
            [],
        )
        .unwrap();
        let got = map(&conn, &reg, "orders#167", &Which::Pr, false)
            .unwrap()
            .unwrap();
        assert_eq!(got["now"]["running"], true, "{got}");
        let stages = Stages::of(&got, &reg, 1000).unwrap();
        assert_eq!(stages["tone"], "run", "{stages}");
        drop(conn);
        let _ = std::fs::remove_dir_all(dir);
    }
}
