use std::collections::{BTreeMap, BTreeSet};

use serde_json::{json, Value};

use crate::acceptance::Acceptance;
use crate::board::Board;
use crate::jira::Ticket;
use crate::model::{StepState, Tone};
use crate::sessions::Session;
use crate::stack::Chain;

const STATES: [(&str, &str); 12] = [
    ("met", "met"),
    ("tested", "tested"),
    ("running", "CI running"),
    ("failing", "CI failed"),
    ("missing", "test not found"),
    ("review", "in review"),
    ("drafted", "drafted"),
    ("open", "to do"),
    ("waits", "waiting"),
    ("untested", "untested"),
    ("loose", "untracked"),
    ("ignored", "ignored"),
];

pub struct Counts {
    pub percent: usize,
    pub subtasks: usize,
    pub planned: usize,
    pub open_prs: usize,
    pub busy: usize,
}

impl Counts {
    pub fn of(board: &Board, sessions: &[Session]) -> Counts {
        let keys = board.subtasks.iter().map(|s| s.key.as_str());
        let steps = board.planning.steps.iter();
        Counts {
            percent: percent(board.bar.done, board.bar.total),
            subtasks: subtasks(&board.story.key, keys),
            planned: steps.filter(|s| s.state == StepState::Done).count(),
            open_prs: open_prs(&board.stack),
            busy: sessions.iter().filter(|s| s.status == "busy").count(),
        }
    }

    pub fn to_json(&self) -> Value {
        json!({"percent": self.percent, "subtasks": self.subtasks, "planned": self.planned,
            "open_prs": self.open_prs, "busy": self.busy})
    }
}

pub fn percent(done: usize, total: usize) -> usize {
    let total = total.max(1);
    (200 * done + total) / (2 * total)
}

pub fn subtasks<'a>(story: &str, keys: impl Iterator<Item = &'a str>) -> usize {
    let keys: BTreeSet<&str> = keys.collect();
    match keys.iter().all(|k| *k == story) {
        true => 0,
        false => keys.len(),
    }
}

pub fn open_prs(chains: &[Chain]) -> usize {
    let nodes = chains.iter().flat_map(|c| c.nodes.iter());
    let urls: BTreeSet<&str> = nodes
        .filter(|n| n.number.is_some())
        .map(|n| n.url.as_str())
        .collect();
    urls.len()
}

pub fn jira(tickets: &[Ticket]) -> (usize, usize) {
    let open: Vec<&Ticket> = tickets
        .iter()
        .filter(|t| t.rel != "story" && !t.closed)
        .collect();
    let blocked = open.iter().filter(|t| t.tone() == Some(Tone::Red));
    (open.len(), blocked.count())
}

fn acs_in(acs: &str) -> usize {
    let list = acs.strip_prefix("AC ").unwrap_or(acs);
    let one = |part: &str| match part.split_once('–') {
        Some((from, to)) => match (from.parse::<usize>(), to.parse::<usize>()) {
            (Ok(from), Ok(to)) => (to + 1).saturating_sub(from),
            _ => 1,
        },
        None => 1,
    };
    list.split(", ").map(one).sum()
}

pub fn acceptance(acc: &Acceptance) -> String {
    let nfr: Vec<_> = acc
        .groups
        .iter()
        .filter(|g| g.acs.starts_with("NFR"))
        .collect();
    let met = nfr.iter().filter(|g| g.state == "met").count();
    let apart = match nfr.is_empty() {
        true => String::new(),
        false => format!(" · NFR {met} of {} met", nfr.len()),
    };
    if acc.total > 0 && acc.met == acc.total as usize {
        return format!("{} of {} met{apart}", acc.met, acc.total);
    }
    let mut count: BTreeMap<&str, usize> = BTreeMap::new();
    for g in acc.groups.iter().filter(|g| !g.acs.starts_with("NFR")) {
        *count.entry(g.state.as_str()).or_default() += acs_in(&g.acs);
    }
    let each: Vec<String> = STATES
        .iter()
        .filter_map(|(state, word)| match count.get(state) {
            Some(n) if *n > 0 => Some(format!("{n} {word}")),
            _ => None,
        })
        .collect();
    format!("{}{apart}", each.join(" · "))
}

#[cfg(test)]
#[path = "tests/counts.rs"]
mod tests;
