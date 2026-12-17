use prw_core::config::Settings;
use std::collections::{BTreeSet, HashMap, HashSet};

use prw_core::ticketboard::TicketBoard;
use prw_pr::blockers::Blockers;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::auto::{queued, Auto};
use crate::button::{Button, ButtonFlags};
use crate::card::Card;
use crate::ended::Ended;
use crate::family::{self, Family};
use crate::moves::Moves;
use crate::mysession::MySession;
use crate::newcomment::NewComment;
use crate::order::Needs;
use crate::others::Others;
use crate::prs::{self, Pr};
use crate::read;
use crate::read::Read;
use crate::stage::Stage;
use crate::steps::Steps;
use crate::storystart::StoryStart;
use crate::teammate::TeammateWait;
use crate::ticket::Ticket;
use crate::triage::Triage;
use crate::who::OnTicket;
use crate::workbar::WorkBar;
use crate::{path, statusfolds::Folds};

const NOBODY: &str = "Nobody";
const WAITING: &str = "waiting";
const PRIORITIES: [(&str, &str, &str); 5] = [
    ("highest", "⇈", "highest"),
    ("high", "↑", "high"),
    ("medium", "=", "medium"),
    ("low", "↓", ""),
    ("lowest", "⇊", ""),
];

fn tone(row: &Value) -> &'static str {
    let name = row["status"].as_str().unwrap_or("").to_lowercase();
    match row["category"].as_str().unwrap_or("") {
        read::TODO => "todo",
        read::DONE => "done",
        read::PROGRESS if name.contains("review") => "rev",
        read::PROGRESS if name.contains("block") => "block",
        read::PROGRESS => "prog",
        _ => "",
    }
}

fn points(value: &Value) -> String {
    match value.as_f64() {
        Some(one) if (one - 1.0).abs() < f64::EPSILON => "1 pt".into(),
        Some(many) => format!("{many} pts"),
        None => String::new(),
    }
}

fn priority(name: &str) -> (String, &'static str) {
    PRIORITIES
        .iter()
        .find(|(word, ..)| *word == name.trim().to_lowercase())
        .map_or((name.to_string(), ""), |(_, arrow, tone)| {
            (format!("{arrow} {name}"), tone)
        })
}

fn side(row: &Value, me: &str, decisions: &[Value]) -> Value {
    let parent = row["parent"].as_object().map(|parent| {
        let key = parent["key"].as_str().unwrap_or("");
        let base = row["url"]
            .as_str()
            .unwrap_or("")
            .rsplit_once('/')
            .map_or("", |(base, _)| base);
        json!({"key": key, "title": parent["title"], "url": format!("{base}/{key}")})
    });
    let assignee = if row["mine"] == true {
        json!(me)
    } else {
        json!(row["assignee"]
            .as_str()
            .filter(|n| !n.is_empty())
            .unwrap_or(NOBODY))
    };
    json!({"type": row["type"], "sprint": row["sprint"]["name"].as_str().unwrap_or(""),
        "points": row["points"].as_f64().map_or(String::new(), |one| format!("{one}")),
        "assignee": assignee, "parent": parent, "doc": row["descriptionDoc"], "decisions": decisions})
}

struct Kept<'a> {
    head: bool,
    nested: bool,
    state_dir: &'a StateDir,
    conn: &'a Db,
    me: &'a str,
    prs: &'a [Pr],
    blocker: Option<&'a str>,
    by_itself: bool,
    queued: Option<(usize, usize)>,
    sorted: Option<&'a str>,
    family: Family<'a>,
    stand: Option<String>,
    teammate: Option<&'a TeammateWait>,
}

pub(crate) struct PrRows<'a> {
    pub conn: &'a Db,
    pub prs: &'a [Pr],
}

impl PrRows<'_> {
    pub(crate) fn of(&self, row: &Value) -> Vec<Value> {
        if row["mine"] != true || read::done(row) {
            return Vec::new();
        }
        let (open, shut): (Vec<&Pr>, Vec<&Pr>) = self.prs.iter().partition(|pr| pr.open());
        open.into_iter()
            .chain(shut)
            .map(|pr| self.one(pr))
            .collect()
    }

    fn one(&self, pr: &Pr) -> Value {
        let (tone, word) = if pr.merged {
            ("", "merged".to_string())
        } else if pr.closed {
            ("", "closed".to_string())
        } else {
            ("run", pr.word(self.conn))
        };
        let named = format!("{} #{}", pr.short(), pr.number);
        let text = if word.is_empty() {
            named
        } else {
            format!("{named} · {word}")
        };
        json!({"tone": tone, "text": text})
    }
}

fn on_my_prs(prs: &[Pr]) -> Option<Value> {
    let open = prs::open(prs)?;
    Some(json!({"kind": "pr", "text": format!("PR #{}", open.number),
        "href": format!("#my-prs/{}/{}", open.repo, open.number)}))
}

fn line(row: &Value, said: Option<&Value>, kept: &Kept) -> Value {
    let hover = [
        row["parent"]["key"].as_str().map(|key| {
            format!(
                "Parent {key}: {}",
                row["parent"]["title"].as_str().unwrap_or("")
            )
        }),
        row["type"]
            .as_str()
            .filter(|kind| !kind.is_empty())
            .map(String::from),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ");
    let (shown, ptone) = priority(row["priority"].as_str().unwrap_or(""));
    let theirs = row["mine"] != true;
    let key = row["key"].as_str().unwrap_or("");
    let stage_line = Stage {
        conn: kept.conn,
        key,
    }
    .of(kept.state_dir, kept.blocker, kept.by_itself, kept.teammate);
    let stage_state = stage_line
        .as_ref()
        .and_then(|one| one["state"].as_str().map(String::from));
    let ended = Ended {
        state_dir: kept.state_dir,
    };
    let card = Card {
        state_dir: kept.state_dir,
        family: &kept.family,
        prs: kept.prs,
    }
    .of(kept.conn, kept.teammate);
    let now = if let Some(wait) = kept.teammate.filter(|_| theirs) {
        json!({"kind": "waits", "tone": "", "label": "", "text": wait.text(), "href": wait.url})
    } else if theirs {
        let whose = row["assignee"]
            .as_str()
            .filter(|name| !name.is_empty())
            .or(kept.sorted)
            .unwrap_or(NOBODY);
        json!({"kind": "theirs", "tone": "", "text": whose, "title": "Not yours: PR Watch leaves it alone"})
    } else if let Some(line) = ended.line(kept.conn, key) {
        line
    } else if let Some(line) = Card::asking(&card, key) {
        line
    } else if !read::done(row) && prs::shown(kept.prs).is_some() {
        Stage::pr_line(kept.conn, kept.prs, stage_state.as_deref())
            .or_else(|| on_my_prs(kept.prs))
            .unwrap_or(Value::Null)
    } else if let Some(wait) = kept.teammate.filter(|_| stage_state.is_none()) {
        json!({"kind": "waits", "tone": "", "label": "", "text": wait.text(), "href": wait.url})
    } else if !read::done(row)
        && stage_state.is_none()
        && kept.prs.is_empty()
        && (Button {
            conn: kept.conn,
            key,
        })
        .no_session()
    {
        OnTicket {
            conn: kept.conn,
            key,
        }
        .line()
        .or_else(|| kept.queued.map(|(place, most)| queued(place, most)))
        .unwrap_or(Value::Null)
    } else {
        Value::Null
    };
    let mut drawn = json!({
        "key": row["key"], "title": row["title"], "url": row["url"], "hover": hover, "status": row["status"],
        "tone": tone(row), "points": points(&row["points"]), "priority": shown, "ptone": ptone, "now": now,
        "button": Button { conn: kept.conn, key }.of(kept.state_dir, row, stage_state.as_deref(), kept.prs, ButtonFlags { head: kept.head, nested: kept.nested && row["subtask"] == true, by_itself: kept.by_itself }), "card": card, "menu": MySession::menu(kept.state_dir, kept.conn, row, kept.nested), "jira": said.cloned().unwrap_or(Value::Null), "side": side(row, kept.me, &Others { key: row["parent"]["key"].as_str().unwrap_or(key) }.shown(kept.conn)),
    });
    let waits_for = kept
        .blocker
        .filter(|_| stage_state.as_deref() == Some("waits"));
    if let Some(blocked) = Blockers::of_row(row, waits_for) {
        drawn["blocked"] = blocked;
    }
    if let Some(stage) = kept.family.stage(kept.conn, stage_line, kept.stand.clone()) {
        drawn["stage"] = stage;
    }
    said_once(
        &mut drawn,
        read::done(row),
        kept.family.subtasks().is_empty(),
    );
    let steps = Steps::of(kept.state_dir, kept.conn, key);
    if !steps.list.is_empty() {
        drawn["steps"] = steps.shown(kept.state_dir, kept.conn, key, kept.prs);
    }
    let prs = PrRows {
        conn: kept.conn,
        prs: kept.prs,
    }
    .of(row);
    if !prs.is_empty() {
        drawn["prs"] = json!(prs);
    }
    if theirs {
        drawn["theirs"] = json!(true);
    }
    if !theirs {
        if let Some(line) = NewComment::line(kept.conn, key) {
            drawn["comment"] = line;
        }
    }
    if row["sprint"]["state"] == "future" && row["category"] == read::TODO {
        drawn["later"] = json!(later(&row["sprint"]));
    }
    if kept.family.has_steps(kept.conn) {
        drawn["map"] = json!(true);
    }
    let bar = WorkBar {
        conn: kept.conn,
        state_dir: kept.state_dir,
    };
    bar_of(&mut drawn, &kept.family, bar.of(&kept.family));
    if drawn["card"]["stop"] == true {
        drawn["stop"] = json!(true);
    }
    let story = row["parent"]["key"].as_str().filter(|_| kept.nested);
    if let Some(link) = Card::on_prs(kept.conn, key, story) {
        drawn["onPrs"] = json!(link);
    }
    drawn
}

fn said_once(drawn: &mut Value, done: bool, alone: bool) {
    let stage = &drawn["stage"];
    let word = stage["word"].as_str().unwrap_or("");
    let plain = !word.is_empty()
        && stage["text"]
            .as_str()
            .is_some_and(|text| text.starts_with(word));
    let repeats = match stage["state"].as_str() {
        Some("pr") => alone && drawn["now"]["kind"] == "pr",
        Some("done") => done,
        _ => false,
    };
    if plain && repeats {
        drawn["stage"]["text"] = json!("");
    } else if let (Some(now_text), Some(stage_text)) = (
        drawn["now"]["text"].as_str().filter(|t| !t.is_empty()),
        drawn["stage"]["text"].as_str(),
    ) {
        if now_text == stage_text {
            drawn["stage"]["text"] = json!("");
        }
    }
}

fn bar_of(drawn: &mut Value, family: &Family, work: Option<Value>) {
    let Some(work) = work else {
        return;
    };
    drawn["stopAsk"] = WorkBar::stop_ask(family);
    if family.subtasks().is_empty() {
        drawn["work"] = work;
    }
}

fn later(sprint: &Value) -> String {
    let name = sprint["name"].as_str().unwrap_or("");
    match day(&sprint["start"]) {
        Some(when) => format!(
            "Starts by itself when {name} begins, {when}. Start does it now, the sprint stays."
        ),
        None => {
            format!("Starts by itself when {name} begins. Start does it now, the sprint stays.")
        }
    }
}

fn place(row: &Value, began: bool) -> (&'static str, Option<Value>) {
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

fn day(text: &Value) -> Option<String> {
    text.as_str().and_then(clock::weekday)
}

struct Unit<'a> {
    head: &'a Value,
    subtasks: Vec<&'a Value>,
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
            lines[row["key"].as_str().unwrap_or("")]["theirs"] != true && read::done(row) == done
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
    units.iter().map(|unit| drawn(unit, lines)).collect()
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
    units.into_iter().partition(|unit| waits(unit, lines))
}

fn flat_groups(units: &[&Unit], lines: &HashMap<String, Value>) -> Vec<Value> {
    let (left, done): (Vec<&Unit>, Vec<&Unit>) = units
        .iter()
        .copied()
        .partition(|unit| !read::done(unit.head));
    let mut out = Vec::new();
    if !left.is_empty() {
        out.push(json!({"id": "open", "title": "", "count": "", "note": "",
            "rows": drawn_all(&left, lines), "fold": false, "open": false}));
    }
    if !done.is_empty() {
        out.push(group(
            "done",
            "Done",
            done.len(),
            "",
            &drawn_all(&done, lines),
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
        .and_then(|one| day(&one["end"]))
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
        let mut rows = drawn_all(&same, lines);
        for row in &mut rows {
            row["quiet"]["status"] = json!(true);
            for subtask in row["subtasks"].as_array_mut().into_iter().flatten() {
                let status = subtask["status"].as_str().unwrap_or("");
                if path::plain(status) == path::plain(&name) {
                    subtask["quiet"]["status"] = json!(true);
                }
            }
        }
        let mut fold = group(
            &format!("status:{id}:{}", path::plain(&name)),
            &name,
            same.len(),
            "",
            &rows,
        );
        fold["open"] = json!(open);
        statuses.push(fold);
    }
    let mut section = opened(group(
        &format!("active:{id}"),
        name,
        count(&open, lines, false),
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
        .and_then(|one| day(&one[by]))
        .map_or(String::new(), |d| format!("{word} {d}"));
    group(
        &format!("{kind}:{id}"),
        name,
        count(held, lines, kind == "past"),
        &when,
        &drawn_all(held, lines),
    )
}

fn unsprinted_group(kind: &str, held: &[&Unit], lines: &HashMap<String, Value>) -> Value {
    let title = match kind {
        "started" => "Started, outside this sprint",
        "backlog" => "Backlog",
        _ => "Done, no sprint",
    };
    let mut section = group(
        kind,
        title,
        count(held, lines, kind == "done"),
        "",
        &drawn_all(held, lines),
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
            let (kind, sprint) = place(unit.head, began(unit));
            let id = sprint.as_ref().map(ident).unwrap_or_default();
            (kind, id, sprint, unit)
        })
        .collect();
    let mut out = Vec::new();
    for kind in ["active", "started", "future", "backlog", "past", "done"] {
        let mut past = Vec::new();
        for (id, sprint) in sprints_of(&found, kind) {
            let in_sprint: Vec<&Unit> = found
                .iter()
                .filter(|(k, i, ..)| *k == kind && *i == id)
                .map(|(.., unit)| *unit)
                .collect();
            let (waiting, held) = split(in_sprint, lines);
            band.extend(waiting);
            if held.is_empty() {
                continue;
            }
            match kind {
                "active" => out.push(active_group(&id, sprint.as_ref(), &held, lines, folds)),
                "future" => out.push(dated_group(kind, &id, sprint.as_ref(), &held, lines)),
                "past" => past.push(dated_group(kind, &id, sprint.as_ref(), &held, lines)),
                _ => out.push(unsprinted_group(kind, &held, lines)),
            }
        }
        if !past.is_empty() {
            let mut iter = past.into_iter();
            if let Some(first) = iter.next() {
                out.push(first);
            }
            let older: Vec<Value> = iter.collect();
            if !older.is_empty() {
                let mut fold = group("older-sprints", "Older sprints", older.len(), "", &[]);
                fold["sprints"] = json!(older);
                out.push(fold);
            }
        }
    }
    out
}

fn groups<'a>(
    units: &'a [Unit<'a>],
    lines: &HashMap<String, Value>,
    read: &Value,
    folds: &Folds,
) -> Vec<Value> {
    let mut band: Vec<&Unit> = Vec::new();
    let mut out = if read["sprints"] == true {
        sprint_groups(units, lines, folds, &mut band)
    } else {
        let (waiting, rest) = split(units.iter().collect(), lines);
        band = waiting;
        flat_groups(&rest, lines)
    };
    if !band.is_empty() {
        out.insert(
            0,
            opened(group(
                WAITING,
                "Waiting for you",
                band.len(),
                "",
                &drawn_all(&band, lines),
            )),
        );
    }
    out
}

fn waiting(shown: &[Value]) -> usize {
    shown
        .iter()
        .find(|group| group["id"] == WAITING)
        .and_then(|band| band["rows"].as_array())
        .map_or(0, Vec::len)
}

fn lift_owner(units: &[Unit], lines: &mut HashMap<String, Value>) {
    for unit in units.iter().filter(|unit| !unit.subtasks.is_empty()) {
        let said: Vec<(String, Value)> = unit
            .subtasks
            .iter()
            .filter(|sub| sub["mine"] == true && !read::done(sub))
            .filter_map(|sub| {
                let key = sub["key"].as_str()?;
                let line = lines.get(key)?;
                owner_line(line).map(|one| (key.to_string(), one))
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

fn quiet_priority(lines: &mut HashMap<String, Value>) {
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

fn last_read(read: &Value, signed: bool) -> String {
    let time = |text: &Value| {
        text.as_str().and_then(clock::parse).map(|at| {
            let minutes = clock::local_minutes(at);
            format!("{:02}:{:02}", minutes / 60, minutes % 60)
        })
    };
    let (list, failed) = (time(&read["at"]), time(&read["failedAt"]));
    match (signed && read["refused"] != true, failed, list) {
        (false, ..) => String::new(),
        (true, Some(failed), Some(list)) => format!("Jira did not answer {failed} · as of {list}"),
        (true, Some(failed), None) => format!("Jira did not answer {failed}"),
        (true, None, Some(list)) => format!("as of {list}"),
        (true, None, None) => "Reading Jira…".into(),
    }
}

fn merged(mut answer: Value, more: &Value) -> Value {
    if let (Some(all), Some(extra)) = (answer.as_object_mut(), more.as_object()) {
        all.extend(extra.clone());
    }
    answer
}

fn sort_group_rows(group: &mut Value) {
    let mut rows: Vec<Value> = group["rows"].as_array().cloned().unwrap_or_default();
    rows.sort_by_key(rank);
    group["rows"] = json!(rows);
}

pub struct Tab;

impl Tab {
    fn is_nested(row: &Value, keys: &HashSet<&str>) -> bool {
        row["parent"]["key"]
            .as_str()
            .is_some_and(|parent| keys.contains(parent))
    }

    fn heads_of<'a>(rows: &[&'a Value]) -> HashSet<&'a str> {
        rows.iter()
            .filter_map(|row| row["parent"]["key"].as_str())
            .collect()
    }

    fn units<'a>(rows: &'a [Value], all: &[&'a Value], keys: &HashSet<&str>) -> Vec<Unit<'a>> {
        rows.iter()
            .filter(|row| !Self::is_nested(row, keys))
            .map(|head| Unit {
                head,
                subtasks: all
                    .iter()
                    .copied()
                    .filter(|row| row["parent"]["key"] == head["key"])
                    .collect(),
            })
            .collect()
    }

    pub fn answer(state_dir: &StateDir, conn: &Db, board: &dyn TicketBoard) -> Value {
        let site = board.site();
        let signed = board.signed_in();
        let mut data = Read::kept(conn);
        if data["site"].as_str() != Some(site.as_str()) {
            data = json!({});
        }
        let flow = Settings::of(state_dir).setting("tickets");
        let flow = json!({"plan": flow["auto_plan"] == true, "build": flow["auto_build"] == true, "full": flow["auto_full"] == true});
        let base =
            json!({"flow": flow, "startFull": flow["full"], "versions": {}, "questions": []});
        if !signed {
            let shown = json!({"login": false, "kept": false, "lastRead": "", "note": "Connect Jira to see your tickets.", "stale": false,
                "refused": false, "count": 0, "points": false, "waiting": 0, "groups": []});
            return merged(shown, &base);
        }
        let all = read::all(&data);
        let rows = data["rows"].as_array().cloned().unwrap_or_default();
        let prs = Pr::by_ticket(conn);
        let steps = Ticket::with_steps(conn, &all);
        let needs = Needs::of(conn, &all);
        let keys: Vec<&str> = all.iter().filter_map(|row| row["key"].as_str()).collect();
        let key_set: HashSet<&str> = keys.iter().copied().collect();
        let heads = Self::heads_of(&all);
        let (queue, most) = {
            let auto = Auto { state_dir };
            (auto.queue(conn, &data), auto.most())
        };
        let sorted = Triage::words(conn, &data);
        let families = family::all(&all);
        let teammates = TeammateWait::by_story(&all);
        let mut lines: HashMap<String, Value> = all
            .iter()
            .map(|row| {
                let key = row["key"].as_str().unwrap_or("").to_string();
                let subtasks = families.get(&key).map_or(&[][..], Vec::as_slice);
                let family = Family::new(&key, subtasks);
                let kept = Kept {
                    head: heads.contains(key.as_str()),
                    nested: Self::is_nested(row, &key_set),
                    state_dir,
                    conn,
                    me: data["me"].as_str().unwrap_or(""),
                    prs: prs.get(&key).map_or(&[], Vec::as_slice),
                    blocker: needs.blocker(&all, &steps, &key),
                    by_itself: flow["build"] == true,
                    queued: queue
                        .iter()
                        .position(|one| *one == key)
                        .map(|at| (at + 1, most)),
                    sorted: sorted.get(&key).map(String::as_str),
                    family,
                    stand: family.pr_line(conn, &prs),
                    teammate: teammates.get(&key),
                };
                let said = Moves::line(conn, &key, steps.get(&key).and_then(Ticket::step));
                (key.clone(), line(row, said.as_ref(), &kept))
            })
            .collect();
        let units = Self::units(&rows, &all, &key_set);
        lift_owner(&units, &mut lines);
        quiet_priority(&mut lines);
        for story in &keys {
            if heads.contains(story) {
                StoryStart::shown(conn, &all, &steps, &needs, story, &mut lines);
            }
        }
        let mut shown = groups(&units, &lines, &data, &Folds::kept(state_dir, conn, &data));
        let versions: serde_json::Map<String, Value> = steps
            .iter()
            .map(|(key, ticket)| (key.clone(), json!(ticket.version().to_string())))
            .collect();
        for group in shown.iter_mut().filter(|group| group["id"] != WAITING) {
            sort_group_rows(group);
            for sprint in group["sprints"].as_array_mut().into_iter().flatten() {
                sort_group_rows(sprint);
            }
        }
        let open = rows.iter().filter(|row| !read::done(row)).count();
        let failed = data["failedAt"].is_string();
        let note = if data["refused"] == true {
            "Jira refused your login".to_string()
        } else if data["at"].is_string() && !failed && open == 0 {
            "No open ticket of yours".to_string()
        } else {
            String::new()
        };
        let questions = Others::questions(conn, &keys);
        let answer = json!({"login": true, "kept": data["at"].is_string(), "lastRead": last_read(&data, signed), "note": note,
            "stale": failed && !rows.is_empty(), "refused": data["refused"] == true, "count": open,
            "points": data["points"] == true, "waiting": waiting(&shown), "groups": shown, "versions": versions,
            "questions": questions});
        merged(base, &answer)
    }

    pub fn groups_of(
        state_dir: &StateDir,
        conn: &Db,
        board: &dyn TicketBoard,
        asked: &[&str],
    ) -> Value {
        let site = board.site();
        let signed = board.signed_in();
        let all_steps: HashMap<String, Ticket> =
            prw_store::door::Kept::table(conn, crate::flow::TABLE)
                .unwrap_or_default()
                .into_iter()
                .map(|(key, kept)| (key.clone(), Ticket::from_kept(&key, Some(kept))))
                .filter(|(_, ticket)| ticket.has_step())
                .collect();
        if !signed {
            let carded: BTreeSet<String> = asked
                .iter()
                .filter(|key| all_steps.get(**key).is_some_and(Ticket::on_prs_card))
                .map(std::string::ToString::to_string)
                .collect();
            let mut tickets = serde_json::Map::new();
            for key in asked.iter().map(std::string::ToString::to_string) {
                let group = json!({"key": key, "story": key, "title": "",
                    "url": format!("{site}/browse/{key}"), "now": Value::Null, "card": Value::Null,
                    "running": carded.contains(&key), "version": "0", "listed": false});
                tickets.insert(key, group);
            }
            return json!({"ok": true, "login": false, "tickets": tickets});
        }
        let mut data = Read::kept(conn);
        if data["site"].as_str() != Some(site.as_str()) {
            data = json!({});
        }
        let all = read::all(&data);
        let rows_list = data["rows"].as_array().cloned().unwrap_or_default();
        let all_keys: HashSet<&str> = all.iter().filter_map(|row| row["key"].as_str()).collect();
        let units = Self::units(&rows_list, &all, &all_keys);
        let mut story_of: HashMap<&str, &str> = HashMap::new();
        for unit in &units {
            let story = unit.head["key"].as_str().unwrap_or("");
            story_of.insert(story, story);
            for sub in &unit.subtasks {
                if let Some(key) = sub["key"].as_str() {
                    story_of.insert(key, story);
                }
            }
        }
        let carded: BTreeSet<String> = asked
            .iter()
            .copied()
            .chain(story_of.keys().copied())
            .filter(|key| all_steps.get(*key).is_some_and(Ticket::on_prs_card))
            .map(|key| story_of.get(key).copied().unwrap_or(key).to_string())
            .collect();
        let mut needed_stories: HashSet<&str> = HashSet::new();
        for key in asked {
            if let Some(story) = story_of.get(key) {
                needed_stories.insert(story);
            }
        }
        for story in &carded {
            if let Some(found) = story_of.get(story.as_str()) {
                needed_stories.insert(found);
            }
        }
        let subset_units: Vec<Unit> = units
            .into_iter()
            .filter(|unit| {
                unit.head["key"]
                    .as_str()
                    .is_some_and(|key| needed_stories.contains(key))
            })
            .collect();
        let mut lines: HashMap<String, Value> = HashMap::new();
        if !subset_units.is_empty() {
            let subset_rows: Vec<&Value> = subset_units
                .iter()
                .flat_map(|unit| std::iter::once(unit.head).chain(unit.subtasks.iter().copied()))
                .collect();
            let flow = Settings::of(state_dir).setting("tickets");
            let by_itself = flow["auto_build"] == true;
            let prs = Pr::by_ticket(conn);
            let needs = Needs::of(conn, &subset_rows);
            let heads = Self::heads_of(&subset_rows);
            let (queue, most) = {
                let auto = Auto { state_dir };
                (auto.queue(conn, &data), auto.most())
            };
            let sorted = Triage::words(conn, &data);
            let families = family::all(&subset_rows);
            let teammates = TeammateWait::by_story(&subset_rows);
            for row in &subset_rows {
                let key = row["key"].as_str().unwrap_or("").to_string();
                let subtasks = families.get(&key).map_or(&[][..], Vec::as_slice);
                let family = Family::new(&key, subtasks);
                let kept = Kept {
                    head: heads.contains(key.as_str()),
                    nested: Self::is_nested(row, &all_keys),
                    state_dir,
                    conn,
                    me: data["me"].as_str().unwrap_or(""),
                    prs: prs.get(&key).map_or(&[], Vec::as_slice),
                    blocker: needs.blocker(&subset_rows, &all_steps, &key),
                    by_itself,
                    queued: queue
                        .iter()
                        .position(|one| *one == key)
                        .map(|at| (at + 1, most)),
                    sorted: sorted.get(&key).map(String::as_str),
                    family,
                    stand: family.pr_line(conn, &prs),
                    teammate: teammates.get(&key),
                };
                let said = Moves::line(conn, &key, all_steps.get(&key).and_then(Ticket::step));
                let drawn = line(row, said.as_ref(), &kept);
                lines.insert(key, drawn);
            }
            lift_owner(&subset_units, &mut lines);
            for unit in &subset_units {
                if let Some(story) = unit.head["key"].as_str().filter(|k| heads.contains(k)) {
                    StoryStart::shown(conn, &subset_rows, &all_steps, &needs, story, &mut lines);
                }
            }
        }
        let mut keys: Vec<String> = asked.iter().map(std::string::ToString::to_string).collect();
        keys.extend(
            asked
                .iter()
                .filter_map(|key| story_of.get(key).map(|story| (*story).to_string())),
        );
        keys.extend(carded.iter().cloned());
        let mut tickets = serde_json::Map::new();
        for key in keys {
            let listed = story_of.contains_key(key.as_str());
            let story = story_of
                .get(key.as_str())
                .map_or_else(|| key.clone(), |story| (*story).to_string());
            let head = lines.get(&key).cloned().unwrap_or(Value::Null);
            let version = all_steps
                .get(&key)
                .filter(|_| all_keys.contains(key.as_str()))
                .map_or_else(|| "0".to_string(), |ticket| ticket.version().to_string());
            let group = json!({"key": key, "story": story, "title": head["title"].as_str().unwrap_or(""),
                "url": head["url"].as_str().map_or(format!("{site}/browse/{key}"), String::from),
                "now": head["now"], "card": head["card"], "running": carded.contains(&key),
                "version": version, "listed": listed});
            tickets.insert(key, group);
        }
        json!({"ok": true, "login": true, "tickets": tickets})
    }
}

#[cfg(test)]
#[path = "tests/view.rs"]
mod tests;
