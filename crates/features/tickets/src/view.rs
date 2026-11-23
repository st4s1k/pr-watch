//! My tickets' words: the kept read as the tab draws it. The groups go by where the work is, top to bottom: a band of
//! the rows that wait for you (when there are any: a row there is in no sprint), each active
//! sprint open (its tickets in a fold per Jira status under it, in the board's order), "Started, outside this sprint", a fold per future sprint,
//! "Backlog", a fold per past sprint, "Done, no sprint". A story goes as one unit with its subtasks under it, placed
//! by the story's row. A row that is someone else's is grey and says whose it is.
use prw_core::config::Settings;
use std::collections::{BTreeSet, HashMap, HashSet};

use chrono::DateTime;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::{clock, jira};
use serde_json::{json, Value};

use crate::auto::{queued, Auto};
use crate::button::Button;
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
use crate::storystart::StoryStart;
use crate::ticket::Ticket;
use crate::triage::Triage;
use crate::who::OnTicket;
use crate::workbar::WorkBar;
use crate::{path, statusfolds::Folds};

const NOBODY: &str = "Nobody";
/// The id of the band of rows that wait for you, above the first sprint.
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

fn side(row: &Value, me: &str, decisions: Vec<Value>) -> Value {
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

/// What a row knows beyond the Jira read: its PRs and the kept step.
struct Kept<'a> {
    head: bool,
    /// A subtask whose story is in the read: the story's row has its ⋯ menu.
    nested: bool,
    state_dir: &'a StateDir,
    conn: &'a Connection,
    /// Your Jira name: the assignee of your own rows.
    me: &'a str,
    prs: &'a [Pr],
    blocker: Option<&'a str>,
    /// Build by itself is on.
    by_itself: bool,
    /// Its place (from 1) in the line Plan by itself starts from, and Sessions at once.
    queued: Option<(usize, usize)>,
    /// What the sorting of its story's subtasks says of it ("For devops"), in place of "Nobody".
    sorted: Option<&'a str>,
    /// The row's ticket with its subtasks (none for any other row than a story) and the line of where their PRs stand.
    family: Family<'a>,
    stand: Option<String>,
}

/// The row's link to its card on My PRs: only an open PR has a card there.
fn on_my_prs(prs: &[Pr]) -> Option<Value> {
    let open = prs::open(prs)?;
    Some(
        json!({"kind": "pr", "text": format!("PR #{} · on My PRs", open.number),
        "href": format!("#my-prs/{}/{}", open.repo, open.number)}),
    )
}

/// One row as the tab draws it.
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
    .of(kept.state_dir, kept.blocker, kept.by_itself);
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
    .of(kept.conn);
    let now = if theirs {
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
        "button": Button { conn: kept.conn, key }.of(kept.state_dir, row, stage_state.as_deref(), kept.prs, kept.head, kept.nested && row["subtask"] == true, kept.by_itself), "card": card, "menu": MySession { state_dir: kept.state_dir }.menu(kept.conn, row, kept.nested), "jira": said.cloned().unwrap_or(Value::Null), "side": side(row, kept.me, Others { key: row["parent"]["key"].as_str().unwrap_or(key) }.shown(kept.conn)),
    });
    if let Some(stage) = kept.family.stage(kept.conn, stage_line, kept.stand.clone()) {
        drawn["stage"] = stage;
    }
    if theirs {
        drawn["theirs"] = json!(true);
    }
    // a new comment is a line of its own: it turns the row amber and leaves `now` to the session or PR line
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
    // the five-step bar of the work started, and the one flag for Stop: a story's own comes after (`StoryStart::shown`)
    let bar = WorkBar {
        conn: kept.conn,
        state_dir: kept.state_dir,
    };
    if let Some(work) = bar.of(&kept.family) {
        drawn["work"] = work;
        drawn["stopAsk"] = WorkBar::stop_ask(&kept.family);
    }
    if drawn["card"]["stop"] == true {
        drawn["stop"] = json!(true);
    }
    // My PRs files a row under its parent only when the list draws it there (`nested`), as the groups' `story` does
    let story = row["parent"]["key"].as_str().filter(|_| kept.nested);
    if let Some(link) = Card::on_prs(kept.conn, key, story) {
        drawn["onPrs"] = json!(link);
    }
    drawn
}

/// The card's muted line for a To Do ticket of a future sprint: Plan takes only an active sprint's, and Start does it now
/// with the sprint left as it is.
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

/// Where a ticket shows: (kind, its sprint).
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

/// A sprint's id, its name when Jira gives none.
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
    DateTime::parse_from_rfc3339(text.as_str()?)
        .ok()
        .map(|when| when.format("%a %-d %b").to_string())
}

struct Unit<'a> {
    head: &'a Value,
    subtasks: Vec<&'a Value>,
}

fn group(id: &str, title: &str, note: String, rows: Vec<Value>, fold: bool) -> Value {
    json!({"id": id, "title": title, "note": note, "rows": rows, "fold": fold, "open": false})
}

/// How many of your tickets, stories and subtasks, the units hold: the Done ones (`done`) or those not done.
fn count(units: &[&Unit], lines: &HashMap<String, Value>, done: bool) -> usize {
    units
        .iter()
        .flat_map(|unit| std::iter::once(unit.head).chain(unit.subtasks.iter().copied()))
        .filter(|row| {
            lines[row["key"].as_str().unwrap_or("")]["theirs"] != true && read::done(row) == done
        })
        .count()
}

/// One unit drawn as a story row, with its subtasks under it.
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

/// Whether the unit waits for you: its head's owner line has the tone "you". The owner line is the row's `now`, and the
/// card's when a started ticket with no PR leaves `now` empty. It is read after `lift_owner`, so a story whose subtask
/// waits for you goes whole.
fn waits(unit: &Unit, lines: &HashMap<String, Value>) -> bool {
    lines
        .get(unit.head["key"].as_str().unwrap_or(""))
        .is_some_and(|line| match line["now"].as_object() {
            Some(now) if !now.is_empty() => now.get("tone").is_some_and(|tone| tone == "you"),
            _ => line["card"]["tone"] == "you",
        })
}

/// The units that wait for you, then the rest, each in the order given.
fn split<'a>(
    units: Vec<&'a Unit<'a>>,
    lines: &HashMap<String, Value>,
) -> (Vec<&'a Unit<'a>>, Vec<&'a Unit<'a>>) {
    units.into_iter().partition(|unit| waits(unit, lines))
}

/// A project without sprints: the open units, then the Done ones folded.
fn flat_groups(units: &[&Unit], lines: &HashMap<String, Value>) -> Vec<Value> {
    let (left, done): (Vec<&Unit>, Vec<&Unit>) = units
        .iter()
        .copied()
        .partition(|unit| !read::done(unit.head));
    let mut out = Vec::new();
    if !left.is_empty() {
        out.push(group(
            "open",
            "",
            String::new(),
            drawn_all(&left, lines),
            false,
        ));
    }
    if !done.is_empty() {
        out.push(group(
            "done",
            "Done",
            done.len().to_string(),
            drawn_all(&done, lines),
            true,
        ));
    }
    out
}

/// The sprints of one kind, in the order they show: by start, the past ones latest end first.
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

/// The active sprint: its header, then one fold per status.
fn active_groups(
    id: &str,
    sprint: &Option<Value>,
    held: &[&Unit],
    lines: &HashMap<String, Value>,
    folds: &Folds,
) -> Vec<Value> {
    let name = sprint
        .as_ref()
        .and_then(|one| one["name"].as_str())
        .unwrap_or("");
    let open: Vec<&Unit> = held
        .iter()
        .copied()
        .filter(|unit| !read::done(unit.head))
        .collect();
    let when = sprint
        .as_ref()
        .and_then(|one| day(&one["end"]))
        .map_or(String::new(), |d| format!("ends {d} · "));
    let mut out = vec![group(
        &format!("active:{id}"),
        name,
        format!("{when}{}", count(&open, lines, false)),
        Vec::new(),
        false,
    )];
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
        let mut fold = group(
            &format!("status:{id}:{}", path::plain(&name)),
            &name,
            same.len().to_string(),
            drawn_all(&same, lines),
            true,
        );
        fold["open"] = json!(open);
        out.push(fold);
    }
    out
}

/// A future or past sprint: one fold with its start or end day.
fn dated_group(
    kind: &str,
    id: &str,
    sprint: &Option<Value>,
    held: &[&Unit],
    lines: &HashMap<String, Value>,
) -> Value {
    let name = sprint
        .as_ref()
        .and_then(|one| one["name"].as_str())
        .unwrap_or("");
    let (word, by) = if kind == "future" {
        ("starts", "start")
    } else {
        ("ended", "end")
    };
    let when = sprint
        .as_ref()
        .and_then(|one| day(&one[by]))
        .map_or(String::new(), |d| format!("{word} {d} · "));
    group(
        &format!("{kind}:{id}"),
        name,
        format!("{when}{}", count(held, lines, kind == "past")),
        drawn_all(held, lines),
        true,
    )
}

/// The units outside any listed sprint: started, backlog, done.
fn unsprinted_group(kind: &str, held: &[&Unit], lines: &HashMap<String, Value>) -> Value {
    let (title, fold) = match kind {
        "started" => ("Started, outside this sprint", false),
        "backlog" => ("Backlog", true),
        _ => ("Done, no sprint", true),
    };
    group(
        kind,
        title,
        count(held, lines, kind == "done").to_string(),
        drawn_all(held, lines),
        fold,
    )
}

/// The groups of a project with sprints, in the order they show. The units that wait for you go to `band` in that order,
/// out of the sprint that holds them: a sprint left with none is not drawn.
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
                "active" => out.extend(active_groups(&id, &sprint, &held, lines, folds)),
                "future" | "past" => out.push(dated_group(kind, &id, &sprint, &held, lines)),
                _ => out.push(unsprinted_group(kind, &held, lines)),
            }
        }
    }
    out
}

/// The tab's groups: the "Waiting for you" band first, only when a row waits, then the sprints (or, with none, the open
/// rows and the Done ones). A row in the band is in no other group, so every count is of the rest.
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
            group(
                WAITING,
                "Waiting for you",
                band.len().to_string(),
                drawn_all(&band, lines),
                false,
            ),
        );
    }
    out
}

/// How many rows wait for you: the band's, or none when there is no band.
fn waiting(shown: &[Value]) -> usize {
    shown
        .iter()
        .find(|group| group["id"] == WAITING)
        .and_then(|band| band["rows"].as_array())
        .map_or(0, Vec::len)
}

/// A story's header shows the owner line of its subtask in work, with the key (the one that waits for you first), and
/// nothing when none is open: a story has no session of its own (dev/specs/ticket-states.md, "A story's row shows the
/// state of the subtask in work"). A story with an owner line of its own keeps it.
fn lift_owner(units: &[Unit], lines: &mut HashMap<String, Value>) {
    for unit in units.iter().filter(|unit| !unit.subtasks.is_empty()) {
        let said: Vec<Value> = unit
            .subtasks
            .iter()
            .filter(|sub| sub["mine"] == true && !read::done(sub))
            .filter_map(|sub| lines.get(sub["key"].as_str()?).and_then(owner_line))
            .collect();
        let found = said
            .iter()
            .find(|one| one["tone"] == "you")
            .or(said.first())
            .cloned();
        if let Some(head) = lines.get_mut(unit.head["key"].as_str().unwrap_or("")) {
            if head["now"].is_null() {
                head["now"] = found.unwrap_or(Value::Null);
            }
        }
    }
}

/// The owner line of a subtask's row as the story's header says it: its card's words, else its row's, with its key.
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

/// A rank for the lines of a group: a move asked of you or one Jira has no path for first, then a PR, then the rest.
fn rank(line: &Value) -> usize {
    if line["jira"]["ask"].is_object() || line["jira"]["stuck"] == true {
        0
    } else if line["now"]["kind"] == "pr" {
        1
    } else {
        2
    }
}

/// The band's words for a read: "as of HH:MM" for the kept list, and after a failed check "Jira did not answer HH:MM"
/// with the list's own time behind it.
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

/// `answer` with the fields of `more` added.
fn merged(mut answer: Value, more: &Value) -> Value {
    if let (Some(all), Some(extra)) = (answer.as_object_mut(), more.as_object()) {
        all.extend(extra.clone());
    }
    answer
}

/// The My tickets tab's answer, as the page and `prw` read it.
pub struct Tab;

impl Tab {
    fn site_of(state_dir: &StateDir) -> String {
        Settings::of(state_dir)
            .setting("jira_site")
            .as_str()
            .unwrap_or("")
            .trim()
            .trim_end_matches('/')
            .to_string()
    }

    /// The tab's answer: {"login", "kept" (a read was ever kept), "lastRead", "note", "stale", "refused", "count", "points",
    /// "waiting" (how many rows wait for you: the band's count and the tab's badge), "groups"}, and the flow's
    /// switches, versions and questions the page reads (their owners are the ticket work part).
    pub fn answer(state_dir: &StateDir, conn: &Connection) -> Value {
        let site = Self::site_of(state_dir);
        let signed = jira::Jira::signed_in(state_dir);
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
        let heads: HashSet<&str> = all
            .iter()
            .filter_map(|row| row["parent"]["key"].as_str())
            .collect();
        let (queue, most) = {
            let auto = Auto { state_dir };
            (auto.queue(conn, &data), auto.most())
        };
        let sorted = Triage::words(conn, &data);
        let families = family::all(&all);
        let mut lines: HashMap<String, Value> = all
            .iter()
            .map(|row| {
                let key = row["key"].as_str().unwrap_or("").to_string();
                let subtasks = families.get(&key).map_or(&[][..], Vec::as_slice);
                let family = Family::new(&key, subtasks);
                let kept = Kept {
                    head: heads.contains(key.as_str()),
                    nested: row["parent"]["key"]
                        .as_str()
                        .is_some_and(|parent| keys.contains(&parent)),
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
                };
                let said = Moves::line(conn, &key, steps.get(&key).and_then(Ticket::step));
                (key.clone(), line(row, said.as_ref(), &kept))
            })
            .collect();
        let nested = |row: &Value| {
            row["parent"]["key"]
                .as_str()
                .is_some_and(|parent| keys.contains(&parent))
        };
        let units: Vec<Unit> = rows
            .iter()
            .filter(|row| !nested(row))
            .map(|head| Unit {
                head,
                subtasks: all
                    .iter()
                    .copied()
                    .filter(|row| row["parent"]["key"] == head["key"])
                    .collect(),
            })
            .collect();
        lift_owner(&units, &mut lines);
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
        // the band keeps the sprints' order: it is the rows that wait, as the sprints stand
        for group in shown.iter_mut().filter(|group| group["id"] != WAITING) {
            let mut rows: Vec<Value> = group["rows"].as_array().cloned().unwrap_or_default();
            rows.sort_by_key(rank);
            group["rows"] = json!(rows);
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
        let questions = Others::questions(conn, &keys, &site);
        let answer = json!({"login": true, "kept": data["at"].is_string(), "lastRead": last_read(&data, signed), "note": note,
            "stale": failed && !rows.is_empty(), "refused": data["refused"] == true, "count": open,
            "points": data["points"] == true, "waiting": waiting(&shown), "groups": shown, "versions": versions,
            "questions": questions});
        merged(base, &answer)
    }

    /// GET /api/tickets/groups?keys=A-1,B-2: {"ok", "login", "tickets"}, `tickets` a map by key: one group per key asked,
    /// the story of each, and each story whose step is on, from the kept read.
    pub fn groups_of(state_dir: &StateDir, conn: &Connection, asked: &[&str]) -> Value {
        let site = Self::site_of(state_dir);
        let shown = Self::answer(state_dir, conn);
        let mut rows: HashMap<String, (Value, String)> = HashMap::new();
        for head in shown["groups"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|g| g["rows"].as_array().into_iter().flatten())
        {
            let story = head["key"].as_str().unwrap_or("").to_string();
            rows.insert(story.clone(), (head.clone(), story.clone()));
            for one in head["subtasks"].as_array().into_iter().flatten() {
                rows.insert(
                    one["key"].as_str().unwrap_or("").to_string(),
                    (one.clone(), story.clone()),
                );
            }
        }
        // the stories whose step is on, on the story or on one of its subtasks
        let carded: BTreeSet<String> = asked
            .iter()
            .map(|key| key.to_string())
            .chain(rows.keys().cloned())
            .filter(|key| Ticket::of(conn, key).on_prs_card())
            .map(|key| {
                rows.get(&key)
                    .map_or(key.clone(), |(_, story)| story.clone())
            })
            .collect();
        let mut keys: Vec<String> = asked.iter().map(|key| key.to_string()).collect();
        keys.extend(
            asked
                .iter()
                .filter_map(|key| rows.get(*key).map(|(_, story)| story.clone())),
        );
        keys.extend(carded.iter().cloned());
        let mut tickets = serde_json::Map::new();
        for key in keys {
            let (head, story) = rows
                .get(&key)
                .cloned()
                .unwrap_or((Value::Null, key.clone()));
            let group = json!({"key": key, "story": story, "title": head["title"].as_str().unwrap_or(""),
                "url": head["url"].as_str().map_or(format!("{site}/browse/{key}"), String::from),
                "now": head["now"], "card": head["card"], "running": carded.contains(&key),
                "version": shown["versions"][&key].as_str().unwrap_or("0.0"), "listed": rows.contains_key(&key)});
            tickets.insert(key, group);
        }
        json!({"ok": true, "login": shown["login"], "tickets": tickets})
    }
}

#[cfg(test)]
#[path = "tests/view.rs"]
mod tests;
