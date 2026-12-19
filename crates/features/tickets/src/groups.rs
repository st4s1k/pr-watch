use std::collections::HashMap;

use prw_types::clock;
use serde_json::{json, Value};

use crate::read;
use crate::{path, statusfolds::Folds};

pub(crate) const WAITING: &str = "waiting";

pub(crate) struct Unit<'a> {
    pub head: &'a Value,
    pub subtasks: Vec<&'a Value>,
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

    fn group(id: &str, title: &str, count: usize, note: &str, rows: &[Value]) -> Value {
        json!({"id": id, "title": title, "count": count.to_string(), "note": note, "rows": rows,
            "fold": true, "open": false})
    }

    fn opened(mut group: Value) -> Value {
        group["open"] = json!(true);
        group
    }

    fn count(units: &[&Unit], lines: &HashMap<String, Value>, done: bool) -> usize {
        units
            .iter()
            .flat_map(|unit| std::iter::once(unit.head).chain(unit.subtasks.iter().copied()))
            .filter(|row| {
                lines[row["key"].as_str().unwrap_or("")]["theirs"] != true
                    && read::done(row) == done
            })
            .count()
    }

    fn drawn(unit: &Unit, lines: &HashMap<String, Value>) -> Value {
        let mut story = lines[unit.head["key"].as_str().unwrap_or("")].clone();
        if !unit.subtasks.is_empty() {
            let subs: Vec<Value> = unit
                .subtasks
                .iter()
                .map(|row| lines[row["key"].as_str().unwrap_or("")].clone())
                .collect();
            story["subtasks"] = json!(subs);
        }
        story
    }

    fn drawn_all(units: &[&Unit], lines: &HashMap<String, Value>) -> Vec<Value> {
        units.iter().map(|unit| Self::drawn(unit, lines)).collect()
    }

    fn waits(unit: &Unit, lines: &HashMap<String, Value>) -> bool {
        lines
            .get(unit.head["key"].as_str().unwrap_or(""))
            .is_some_and(|line| match line["now"].as_object() {
                Some(now) if !now.is_empty() => now.get("tone").is_some_and(|tone| tone == "you"),
                _ => line["card"]["tone"] == "you",
            })
    }

    fn split<'a>(
        units: Vec<&'a Unit<'a>>,
        lines: &HashMap<String, Value>,
    ) -> (Vec<&'a Unit<'a>>, Vec<&'a Unit<'a>>) {
        units.into_iter().partition(|unit| Self::waits(unit, lines))
    }

    fn flat_groups(units: &[&Unit], lines: &HashMap<String, Value>) -> Vec<Value> {
        let (left, done): (Vec<&Unit>, Vec<&Unit>) = units
            .iter()
            .copied()
            .partition(|unit| !read::done(unit.head));
        let mut out = Vec::new();
        if !left.is_empty() {
            out.push(json!({"id": "open", "title": "", "count": "", "note": "",
                "rows": Self::drawn_all(&left, lines), "fold": false, "open": false}));
        }
        if !done.is_empty() {
            out.push(Self::group(
                "done",
                "Done",
                done.len(),
                "",
                &Self::drawn_all(&done, lines),
            ));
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
        lines: &HashMap<String, Value>,
        folds: &Folds,
    ) -> Value {
        let name = sprint.and_then(|one| one["name"].as_str()).unwrap_or("");
        let open: Vec<&Unit> = held
            .iter()
            .copied()
            .filter(|unit| !read::done(unit.head))
            .collect();
        let when = sprint
            .and_then(|one| Self::day(&one["end"]))
            .map_or(String::new(), |d| format!("ends {d}"));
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
                row["quiet"]["status"] = json!(true);
                for subtask in row["subtasks"].as_array_mut().into_iter().flatten() {
                    let status = subtask["status"].as_str().unwrap_or("");
                    if path::plain(status) == path::plain(&name) {
                        subtask["quiet"]["status"] = json!(true);
                    }
                }
            }
            let mut fold = Self::group(
                &format!("status:{id}:{}", path::plain(&name)),
                &name,
                same.len(),
                "",
                &rows,
            );
            fold["open"] = json!(open);
            statuses.push(fold);
        }
        let mut section = Self::opened(Self::group(
            &format!("active:{id}"),
            name,
            Self::count(&open, lines, false),
            &when,
            &[],
        ));
        section["sprints"] = json!(statuses);
        section
    }

    fn dated_group(
        kind: &str,
        id: &str,
        sprint: Option<&Value>,
        held: &[&Unit],
        lines: &HashMap<String, Value>,
    ) -> Value {
        let name = sprint.and_then(|one| one["name"].as_str()).unwrap_or("");
        let (word, by) = if kind == "future" {
            ("starts", "start")
        } else {
            ("ended", "end")
        };
        let when = sprint
            .and_then(|one| Self::day(&one[by]))
            .map_or(String::new(), |d| format!("{word} {d}"));
        Self::group(
            &format!("{kind}:{id}"),
            name,
            Self::count(held, lines, kind == "past"),
            &when,
            &Self::drawn_all(held, lines),
        )
    }

    fn unsprinted_group(kind: &str, held: &[&Unit], lines: &HashMap<String, Value>) -> Value {
        let title = match kind {
            "started" => "Started, outside this sprint",
            "backlog" => "Backlog",
            _ => "Done, no sprint",
        };
        let mut section = Self::group(
            kind,
            title,
            Self::count(held, lines, kind == "done"),
            "",
            &Self::drawn_all(held, lines),
        );
        section["open"] = json!(kind == "started");
        section
    }

    fn sprint_groups<'a>(
        units: &'a [Unit<'a>],
        lines: &HashMap<String, Value>,
        folds: &Folds,
        band: &mut Vec<&'a Unit<'a>>,
    ) -> Vec<Value> {
        let began = |unit: &Unit| {
            std::iter::once(unit.head)
                .chain(unit.subtasks.iter().copied())
                .any(|row| row["category"] == read::PROGRESS && row["mine"] == true)
        };
        let found: Vec<(&str, String, Option<Value>, &Unit)> = units
            .iter()
            .map(|unit| {
                let (kind, sprint) = Self::place(unit.head, began(unit));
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
                let older: Vec<Value> = iter.collect();
                if !older.is_empty() {
                    let mut fold =
                        Self::group("older-sprints", "Older sprints", older.len(), "", &[]);
                    fold["sprints"] = json!(older);
                    out.push(fold);
                }
            }
        }
        out
    }

    pub(crate) fn build<'a>(
        units: &'a [Unit<'a>],
        lines: &HashMap<String, Value>,
        read: &Value,
        folds: &Folds,
    ) -> Vec<Value> {
        let mut band: Vec<&Unit> = Vec::new();
        let mut out = if read["sprints"] == true {
            Self::sprint_groups(units, lines, folds, &mut band)
        } else {
            let (waiting, rest) = Self::split(units.iter().collect(), lines);
            band = waiting;
            Self::flat_groups(&rest, lines)
        };
        if !band.is_empty() {
            out.insert(
                0,
                Self::opened(Self::group(
                    WAITING,
                    "Waiting for you",
                    band.len(),
                    "",
                    &Self::drawn_all(&band, lines),
                )),
            );
        }
        out
    }

    pub(crate) fn waiting(shown: &[Value]) -> usize {
        shown
            .iter()
            .find(|group| group["id"] == WAITING)
            .and_then(|band| band["rows"].as_array())
            .map_or(0, Vec::len)
    }

    pub(crate) fn lift_owner(units: &[Unit], lines: &mut HashMap<String, Value>) {
        for unit in units.iter().filter(|unit| !unit.subtasks.is_empty()) {
            let said: Vec<(String, Value)> = unit
                .subtasks
                .iter()
                .filter(|sub| sub["mine"] == true && !read::done(sub))
                .filter_map(|sub| {
                    let key = sub["key"].as_str()?;
                    let line = lines.get(key)?;
                    Self::owner_line(line).map(|one| (key.to_string(), one))
                })
                .collect();
            let found = said
                .iter()
                .find(|(_, one)| one["tone"] == "you")
                .or(said.first())
                .cloned();
            let mut lifted = None;
            if let Some(head) = lines.get_mut(unit.head["key"].as_str().unwrap_or("")) {
                if head["now"].is_null() {
                    if let Some((sub_key, line)) = found {
                        head["now"] = line;
                        lifted = Some(sub_key);
                    }
                }
            }
            if let Some(sub_key) = lifted {
                if let Some(sub) = lines.get_mut(&sub_key) {
                    if sub["stage"]["state"] == "building" {
                        sub["stage"]["text"] = json!("");
                        sub["now"] = Value::Null;
                    }
                }
            }
        }
    }

    pub(crate) fn quiet_priority(lines: &mut HashMap<String, Value>) {
        let mut counts: HashMap<String, usize> = HashMap::new();
        for line in lines.values() {
            if let Some(word) = line["priority"].as_str().filter(|word| !word.is_empty()) {
                *counts.entry(word.to_string()).or_default() += 1;
            }
        }
        let Some(most) = counts
            .into_iter()
            .find(|(_, many)| many * 2 > lines.len())
            .map(|(word, _)| word)
        else {
            return;
        };
        for line in lines
            .values_mut()
            .filter(|line| line["priority"] == most.as_str())
        {
            line["quiet"]["priority"] = json!(true);
        }
    }

    fn owner_line(line: &Value) -> Option<Value> {
        let key = line["key"].as_str()?;
        if let Some(say) = line["card"]["say"].as_str() {
            return Some(
                json!({"kind": "sub", "tone": line["card"]["tone"], "label": line["card"]["owner"],
                "text": format!("{key}: {say}")}),
            );
        }
        let now = line["now"].as_object().filter(|now| !now.is_empty())?;
        let text = now.get("text")?.as_str()?;
        Some(
            json!({"kind": "sub", "tone": now.get("tone"), "label": now.get("label"),
            "text": format!("{key}: {text}"), "href": now.get("href"), "title": now.get("title")}),
        )
    }

    fn rank(line: &Value) -> usize {
        if line["jira"]["ask"].is_object() || line["jira"]["stuck"] == true {
            0
        } else if line["now"]["kind"] == "pr" {
            1
        } else {
            2
        }
    }

    pub(crate) fn sort_group_rows(group: &mut Value) {
        let mut rows: Vec<Value> = group["rows"].as_array().cloned().unwrap_or_default();
        rows.sort_by_key(Self::rank);
        group["rows"] = json!(rows);
    }
}

#[cfg(test)]
#[path = "tests/groups.rs"]
mod tests;
