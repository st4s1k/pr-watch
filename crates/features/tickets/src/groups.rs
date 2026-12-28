use std::collections::{HashMap, HashSet};

use prw_answers::tickets::{OwnerLine, TicketGroup, TicketRow};
use prw_types::clock;
use serde_json::{json, Value};

use crate::read::{self, Read};
use crate::typed::Typed;
use crate::{path, statusfolds::Folds};

pub(crate) const WAITING: &str = "waiting";

pub(crate) struct Unit<'a> {
    pub head: &'a Value,
    pub subtasks: Vec<&'a Value>,
}

impl<'a> Unit<'a> {
    pub(crate) fn rows(&self) -> impl Iterator<Item = &'a Value> + '_ {
        std::iter::once(self.head).chain(self.subtasks.iter().copied())
    }

    fn any_of(&self, keys: &HashSet<&str>) -> bool {
        self.rows().any(|row| keys.contains(Groups::key(row)))
    }
}

pub(crate) struct Groups;

impl Groups {
    pub(crate) fn place(row: &Value, began: bool) -> (&'static str, Option<Value>) {
        let state = row["sprint"]["state"].as_str().unwrap_or("");
        if state == "active" {
            ("active", Some(row["sprint"].clone()))
        } else if read::done(row) && row["past"].is_object() {
            ("past", Some(row["past"].clone()))
        } else if read::done(row) {
            ("done", None)
        } else if began {
            ("started", None)
        } else if state == "future" {
            ("future", Some(row["sprint"].clone()))
        } else {
            ("backlog", None)
        }
    }

    fn ident(sprint: &Value) -> String {
        let id = &sprint["id"];
        if id.is_number() {
            id.to_string()
        } else {
            id.as_str()
                .filter(|id| !id.is_empty())
                .or(sprint["name"].as_str())
                .unwrap_or("")
                .to_string()
        }
    }

    pub(crate) fn day(text: &Value) -> Option<String> {
        text.as_str().and_then(clock::weekday)
    }

    fn group(id: &str, title: &str, count: usize, note: &str, rows: Vec<TicketRow>) -> TicketGroup {
        TicketGroup {
            id: id.to_string(),
            title: title.to_string(),
            count: count.to_string(),
            note: note.to_string(),
            fold: true,
            open: false,
            rows,
            sprints: Vec::new(),
        }
    }

    fn opened(mut group: TicketGroup) -> TicketGroup {
        group.open = true;
        group
    }

    fn key(row: &Value) -> &str {
        row["key"].as_str().unwrap_or("")
    }

    fn count(units: &[&Unit], lines: &HashMap<String, TicketRow>, done: bool) -> usize {
        units
            .iter()
            .flat_map(|unit| unit.rows())
            .filter(|row| {
                !lines.get(Self::key(row)).is_some_and(|line| line.theirs)
                    && read::done(row) == done
            })
            .count()
    }

    fn with_lines<'a>(units: &[Unit<'a>], lines: &HashMap<String, TicketRow>) -> Vec<Unit<'a>> {
        let mut left: HashSet<&str> = lines.keys().map(String::as_str).collect();
        units
            .iter()
            .filter_map(|unit| {
                let head = unit.head;
                if !left.remove(Self::key(head)) {
                    return None;
                }
                let subtasks = unit.subtasks.iter().copied();
                Some(Unit {
                    head,
                    subtasks: subtasks.filter(|row| left.remove(Self::key(row))).collect(),
                })
            })
            .collect()
    }

    fn take(lines: &mut HashMap<String, TicketRow>, row: &Value) -> Option<TicketRow> {
        lines.remove(Self::key(row))
    }

    fn drawn(unit: &Unit, lines: &mut HashMap<String, TicketRow>) -> Option<TicketRow> {
        let mut story = Self::take(lines, unit.head)?;
        story.subtasks = unit
            .subtasks
            .iter()
            .filter_map(|row| Self::take(lines, row))
            .collect();
        Some(story)
    }

    fn drawn_all(units: &[&Unit], lines: &mut HashMap<String, TicketRow>) -> Vec<TicketRow> {
        units
            .iter()
            .filter_map(|unit| Self::drawn(unit, lines))
            .collect()
    }

    fn waits(unit: &Unit, lines: &HashMap<String, TicketRow>) -> bool {
        !read::done(unit.head)
            && lines
                .get(Self::key(unit.head))
                .is_some_and(|line| match &line.now {
                    Some(now) => now.tone == "you",
                    None => line.card.as_ref().is_some_and(|card| card.tone == "you"),
                })
    }

    fn split<'a>(
        units: Vec<&'a Unit<'a>>,
        lines: &HashMap<String, TicketRow>,
    ) -> (Vec<&'a Unit<'a>>, Vec<&'a Unit<'a>>) {
        units.into_iter().partition(|unit| Self::waits(unit, lines))
    }

    fn flat_groups(units: &[&Unit], lines: &mut HashMap<String, TicketRow>) -> Vec<TicketGroup> {
        let (left, done): (Vec<&Unit>, Vec<&Unit>) = units
            .iter()
            .copied()
            .partition(|unit| !read::done(unit.head));
        let mut out = Vec::new();
        if !left.is_empty() {
            out.push(TicketGroup {
                id: "open".into(),
                rows: Self::drawn_all(&left, lines),
                ..TicketGroup::default()
            });
        }
        if !done.is_empty() {
            let rows = Self::drawn_all(&done, lines);
            out.push(Self::group("done", "Done", done.len(), "", rows));
        }
        out
    }

    fn sprints_of(
        found: &[(&str, String, Option<Value>, &Unit)],
        kind: &str,
    ) -> Vec<(String, Option<Value>)> {
        let mut ids: Vec<(String, Option<Value>)> = Vec::new();
        for (k, id, sprint, _) in found {
            if *k == kind && !ids.iter().any(|(seen, _)| seen == id) {
                ids.push((id.clone(), sprint.clone()));
            }
        }
        ids.sort_by_key(|(_, sprint)| {
            let by = if kind == "past" { "end" } else { "start" };
            sprint
                .as_ref()
                .and_then(|one| one[by].as_str())
                .unwrap_or("9999")
                .to_string()
        });
        if kind == "past" {
            ids.reverse();
        }
        ids
    }

    fn active_group(
        id: &str,
        sprint: Option<&Value>,
        held: &[&Unit],
        lines: &mut HashMap<String, TicketRow>,
        folds: &Folds,
    ) -> TicketGroup {
        let name = sprint.and_then(|one| one["name"].as_str()).unwrap_or("");
        let open: Vec<&Unit> = held
            .iter()
            .copied()
            .filter(|unit| !read::done(unit.head))
            .collect();
        let when = sprint
            .and_then(|one| Self::day(&one["end"]))
            .map_or(String::new(), |d| format!("ends {d}"));
        let count = Self::count(&open, lines, false);
        let mut statuses = Vec::new();
        let status = |unit: &Unit| unit.head["status"].as_str().unwrap_or("").to_string();
        let seen: Vec<(String, String)> = held
            .iter()
            .map(|unit| {
                let category = unit.head["category"].as_str().unwrap_or("");
                (status(unit), category.to_string())
            })
            .collect();
        for (name, open) in folds.order(id, &seen) {
            let same: Vec<&Unit> = held
                .iter()
                .copied()
                .filter(|unit| path::plain(&status(unit)) == path::plain(&name))
                .collect();
            let mut rows = Self::drawn_all(&same, lines);
            for row in &mut rows {
                row.quiet.status = true;
                for subtask in &mut row.subtasks {
                    if path::plain(&subtask.status) == path::plain(&name) {
                        subtask.quiet.status = true;
                    }
                }
            }
            let mut fold = Self::group(
                &format!("status:{id}:{}", path::plain(&name)),
                &name,
                same.len(),
                "",
                rows,
            );
            fold.open = open;
            statuses.push(fold);
        }
        let mut section = Self::opened(Self::group(
            &format!("active:{id}"),
            name,
            count,
            &when,
            Vec::new(),
        ));
        section.sprints = statuses;
        section
    }

    fn dated_group(
        kind: &str,
        id: &str,
        sprint: Option<&Value>,
        held: &[&Unit],
        lines: &mut HashMap<String, TicketRow>,
    ) -> TicketGroup {
        let name = sprint.and_then(|one| one["name"].as_str()).unwrap_or("");
        let (word, by) = if kind == "future" {
            ("starts", "start")
        } else {
            ("ended", "end")
        };
        let when = sprint
            .and_then(|one| Self::day(&one[by]))
            .map_or(String::new(), |d| format!("{word} {d}"));
        let count = Self::count(held, lines, kind == "past");
        let rows = Self::drawn_all(held, lines);
        Self::group(&format!("{kind}:{id}"), name, count, &when, rows)
    }

    fn unsprinted_group(
        kind: &str,
        held: &[&Unit],
        lines: &mut HashMap<String, TicketRow>,
    ) -> TicketGroup {
        let title = match kind {
            "started" => "Started, outside this sprint",
            "backlog" => "Backlog",
            _ => "Done, no sprint",
        };
        let count = Self::count(held, lines, kind == "done");
        let rows = Self::drawn_all(held, lines);
        let mut section = Self::group(kind, title, count, "", rows);
        section.open = kind == "started";
        section
    }

    fn sprint_groups<'a>(
        units: &'a [Unit<'a>],
        lines: &mut HashMap<String, TicketRow>,
        began: &HashSet<&str>,
        folds: &Folds,
        band: &mut Vec<&'a Unit<'a>>,
    ) -> Vec<TicketGroup> {
        let found: Vec<(&str, String, Option<Value>, &Unit)> = units
            .iter()
            .map(|unit| {
                let (kind, sprint) = Self::place(unit.head, unit.any_of(began));
                let id = sprint.as_ref().map(Self::ident).unwrap_or_default();
                (kind, id, sprint, unit)
            })
            .collect();
        let mut out = Vec::new();
        for kind in ["active", "started", "future", "backlog", "past", "done"] {
            let mut past = Vec::new();
            for (id, sprint) in Self::sprints_of(&found, kind) {
                let in_sprint: Vec<&Unit> = found
                    .iter()
                    .filter(|(k, i, ..)| *k == kind && *i == id)
                    .map(|(.., unit)| *unit)
                    .collect();
                let (waiting, held) = Self::split(in_sprint, lines);
                band.extend(waiting);
                if held.is_empty() {
                    continue;
                }
                match kind {
                    "active" => out.push(Self::active_group(
                        &id,
                        sprint.as_ref(),
                        &held,
                        lines,
                        folds,
                    )),
                    "future" => {
                        out.push(Self::dated_group(kind, &id, sprint.as_ref(), &held, lines));
                    }
                    "past" => {
                        past.push(Self::dated_group(kind, &id, sprint.as_ref(), &held, lines));
                    }
                    _ => out.push(Self::unsprinted_group(kind, &held, lines)),
                }
            }
            if !past.is_empty() {
                let mut iter = past.into_iter();
                if let Some(first) = iter.next() {
                    out.push(first);
                }
                let older: Vec<TicketGroup> = iter.collect();
                if !older.is_empty() {
                    let mut fold = Self::group(
                        "older-sprints",
                        "Older sprints",
                        older.len(),
                        "",
                        Vec::new(),
                    );
                    fold.sprints = older;
                    out.push(fold);
                }
            }
        }
        out
    }

    pub(crate) fn build(
        units: &[Unit],
        mut lines: HashMap<String, TicketRow>,
        began: &HashSet<&str>,
        read: &Value,
        folds: &Folds,
    ) -> Vec<TicketGroup> {
        let units = Self::with_lines(units, &lines);
        let mut band: Vec<&Unit> = Vec::new();
        let mut out = if read["sprints"] == true {
            Self::sprint_groups(&units, &mut lines, began, folds, &mut band)
        } else {
            let (waiting, rest) = Self::split(units.iter().collect(), &lines);
            band = waiting;
            Self::flat_groups(&rest, &mut lines)
        };
        if !band.is_empty() {
            let rows = Self::drawn_all(&band, &mut lines);
            out.insert(
                0,
                Self::opened(Self::group(
                    WAITING,
                    "Waiting for you",
                    band.len(),
                    "",
                    rows,
                )),
            );
        }
        out
    }

    pub(crate) fn waiting(shown: &[TicketGroup]) -> usize {
        shown
            .iter()
            .find(|group| group.id == WAITING)
            .map_or(0, |band| band.rows.len())
    }

    pub(crate) fn lift_owner(units: &[Unit], lines: &mut HashMap<String, TicketRow>) {
        for unit in units.iter().filter(|unit| !unit.subtasks.is_empty()) {
            let said: Vec<(String, OwnerLine)> = unit
                .subtasks
                .iter()
                .filter(|sub| sub["mine"] == true && !read::done(sub) && !Read::blocked(sub))
                .filter_map(|sub| {
                    let key = sub["key"].as_str()?;
                    let line = lines.get(key)?;
                    Self::owner_line(line).map(|one| (key.to_string(), one))
                })
                .collect();
            let found = said
                .iter()
                .find(|(_, one)| one.tone == "you")
                .or(said.first())
                .cloned();
            let mut lifted = None;
            if let Some(head) = lines.get_mut(Self::key(unit.head)) {
                if head.now.is_none() {
                    if let Some((sub_key, line)) = found {
                        head.now = Some(line);
                        lifted = Some(sub_key);
                    }
                }
            }
            if let Some(sub) = lifted.and_then(|sub_key| lines.get_mut(&sub_key)) {
                if let Some(stage) = sub
                    .stage
                    .as_mut()
                    .filter(|stage| stage.state() == "building")
                {
                    stage.text.clear();
                    sub.now = None;
                }
            }
        }
    }

    pub(crate) fn quiet_priority(lines: &mut HashMap<String, TicketRow>) {
        let mut counts: HashMap<String, usize> = HashMap::new();
        for line in lines.values() {
            if !line.priority.is_empty() {
                *counts.entry(line.priority.clone()).or_default() += 1;
            }
        }
        let Some(most) = counts
            .into_iter()
            .find(|(_, many)| many * 2 > lines.len())
            .map(|(word, _)| word)
        else {
            return;
        };
        for line in lines.values_mut().filter(|line| line.priority == most) {
            line.quiet.priority = true;
        }
    }

    fn owner_line(line: &TicketRow) -> Option<OwnerLine> {
        let key = &line.key;
        if let Some(card) = &line.card {
            return Some(Typed::of(
                json!({"kind": "sub", "tone": card.tone, "label": card.owner,
                "text": format!("{key}: {}", card.say)}),
            ));
        }
        let now = line.now.as_ref()?;
        let text = now.word("text");
        let text = text.as_str()?;
        Some(Typed::of(
            json!({"kind": "sub", "tone": now.word("tone"), "label": now.word("label"),
            "text": format!("{key}: {text}"), "href": now.word("href"), "title": now.word("title")}),
        ))
    }

    fn rank(line: &TicketRow) -> usize {
        if line
            .jira
            .as_ref()
            .is_some_and(|jira| jira.ask.is_some() || jira.stuck)
        {
            0
        } else if line.now.as_ref().is_some_and(|now| now.kind == "pr") {
            1
        } else {
            2
        }
    }

    pub(crate) fn sort_group_rows(group: &mut TicketGroup) {
        group.rows.sort_by_key(Self::rank);
    }
}

#[cfg(test)]
#[path = "tests/groups.rs"]
mod tests;
