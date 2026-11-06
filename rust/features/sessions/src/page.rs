//! The sessions as the page draws them: the Sessions sheet's rows (live first, what each row can do, the hosts nothing
//! owns in red) and, on a card, the line of the session working on its PR (`live`) and its review session once it has
//! closed (`past`). What a session is stays in the records; this only words it.
use std::collections::HashMap;
use std::path::Path;

use prw_core::session::client;
use prw_core::store::Connection;
use prw_core::{clock, paths};
use serde_json::{json, Value};

use crate::event::cut;
use crate::listed::{self, Listed};
use crate::record::{self, Record};

/// Rows on a page of the sheet.
pub const PER_PAGE: usize = 50;
/// The longest a live word is on a card. It lasts until the card moves to htmx: then the card's CSS cuts the cell at the
/// row's width, and this cut goes.
const SHOWN: usize = 60;

/// Per kind of session: its word in the sheet, and the name its line on a card begins with.
const WORDS: [(&str, &str, &str); 8] = [
    ("review", "review", "Review"),
    ("fix", "fix session", "Fixing"),
    ("conflict", "conflict pass", "Solving the conflict"),
    ("check", "check session", "Fixing the check"),
    ("plan", "plan session", "Planning"),
    ("build", "build session", "Implementing"),
    ("chat", "chat", "Chat"),
    (crate::mine::KIND, "your session", "Yours"),
];

/// `(job, role)` of a kind; a kind nobody listed names itself.
fn words(kind: &str) -> (&str, &str) {
    WORDS
        .iter()
        .find(|(name, ..)| *name == kind)
        .map_or((kind, kind), |(_, job, role)| (job, role))
}

/// `(repo, number)` of `<repo>#<number>`; none for a job with no PR yet.
fn split(pr: &str) -> (Value, Value) {
    match pr.split_once('#') {
        Some((repo, number)) => (json!(repo), json!(number.parse::<u64>().ok())),
        None => (Value::Null, Value::Null),
    }
}

fn stamp(at: i64) -> Value {
    if at > 0 {
        json!(clock::stamp(at))
    } else {
        Value::Null
    }
}

/// The repo of a job with no PR yet (a plan or build session): a part's key names it (`<KEY>@<repo>`), else the
/// ticket's folder does (`.../tickets/<repo>-<KEY>`); a build's id can lack it. Null when neither does.
fn repo_of_ticket(record: &Record) -> Value {
    let repo = record.key.split_once('@').map_or_else(
        || crate::launch::repo_of_ticket_folder(&record.folder, &record.key),
        |(_, repo)| repo,
    );
    if repo.is_empty() {
        Value::Null
    } else {
        json!(repo)
    }
}

/// What the session says it does: its own line (`prw now`), else the last thing it said.
fn said(record: &Record) -> &str {
    if record.line.doing.is_empty() {
        &record.now
    } else {
        &record.line.doing
    }
}

/// What the session says it does and its newest tool call, on one line.
fn doing(record: &Record) -> String {
    [said(record), record.tool.as_str()]
        .iter()
        .filter(|part| !part.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(" · ")
}

/// A session's row. `live`: its host answers and its record has not ended.
fn of_record(record: &Record, live: bool) -> Value {
    let (mut repo, number) = split(&record.pr);
    if record.pr.is_empty() {
        repo = repo_of_ticket(record);
    }
    let state = match (live, record.state.as_str()) {
        (false, _) => "ended",
        (true, "idle") => "open",
        (true, _) => "running",
    };
    let closed = (state == "open")
        .then(|| crate::closes_at(&record.state, record.event_at.max(record.began)))
        .flatten();
    let ended = state == "ended" && record.event == "end";
    // a job with a ticket and no PR yet (a plan or build session) opens and exports like a fix session
    let has_job = !record.pr.is_empty() || !record.key.is_empty();
    json!({
        "id": record.id, "tmux": record.host, "pid": null, "session": record.claude, "kind": record.kind,
        "repo": repo, "pr": number, "job": words(&record.kind).0, "head": null, "key": record.key,
        "startedAt": clock::stamp(record.began), "endedAt": if ended { stamp(record.event_at) } else { Value::Null },
        "why": "", "detail": doing(record), "state": state, "until": closed.map_or(Value::Null, stamp), "owes": false,
        "rogue": "", "own": "", "model": null, "actions": null, "units": null,
        "can": {
            "term": live && has_job,
            "end": match (live && record.kind == "review", state) {
                (true, "running") => "review-stop",
                (true, _) => "review-close",
                (false, _) => "",
            },
            "export": has_job, "endIt": false,
        },
    })
}

/// The row of a host no live record knows: red, and End it is the only thing it can do.
fn of_rogue(host: &Value) -> Value {
    let id = host["id"].as_str().unwrap_or_default();
    let (repo, number) = split(host["pr"].as_str().unwrap_or_default());
    json!({
        "id": id, "tmux": id, "pid": null, "session": null, "kind": host["job"], "repo": repo, "pr": number,
        "job": words(host["job"].as_str().unwrap_or_default()).0, "head": null, "key": host["ticket"],
        "startedAt": host["since"], "endedAt": null, "why": "", "detail": "", "state": "running", "until": null,
        "owes": false, "rogue": "no session of PR Watch owns it", "own": "", "model": null, "actions": null,
        "units": null, "can": {"term": false, "end": "", "export": false, "endIt": true},
    })
}

/// The row of a session you opened yourself: its name and folder where the page words a part that is not a job of PR
/// Watch's (`own`), no button: it is yours to open, stop and end. A part of the list is not a session of the count.
fn of_yours(one: &Listed) -> Value {
    let name = if one.name.is_empty() {
        "an unnamed session"
    } else {
        &one.name
    };
    json!({
        "id": format!("claude-{}", one.pid), "tmux": null, "pid": one.pid, "session": one.session, "kind": "yours",
        "repo": null, "pr": null, "job": words(crate::mine::KIND).0, "head": null, "key": "",
        "startedAt": stamp(one.started), "endedAt": null, "why": "", "detail": format!("{name} · {}", one.folder),
        "state": if one.busy { "running" } else { "open" }, "until": null, "owes": false, "rogue": "",
        "own": format!("{name} · {}", one.folder), "model": null, "actions": null, "units": null,
        "can": {"term": false, "end": "", "export": false, "endIt": false},
    })
}

/// Live ones first (a red row too), then the ended ones; each newest first.
fn order(rows: &mut [Value]) {
    let ended = |row: &Value| row["state"] == "ended";
    let time = |row: &Value| {
        row["endedAt"]
            .as_str()
            .or(row["startedAt"].as_str())
            .map(String::from)
    };
    rows.sort_by(|a, b| ended(a).cmp(&ended(b)).then_with(|| time(b).cmp(&time(a))));
}

/// `GET /api/sessions`: one page of rows, with the counts of the whole sheet.
pub fn sheet(state_dir: &Path, conn: &Connection, page: usize) -> Result<Value, String> {
    let hosts = client::list(state_dir);
    let records = record::all(conn)?;
    let mut rows: Vec<Value> = records
        .iter()
        .map(|record| {
            let held = hosts.iter().any(|host| host["id"] == record.host);
            of_record(record, held && record.state != "ended")
        })
        .collect();
    rows.extend(
        hosts
            .iter()
            .filter(|host| {
                !records
                    .iter()
                    .any(|record| record.state != "ended" && host["id"] == record.host)
            })
            .map(of_rogue),
    );
    rows.extend(listed::yours(&records).iter().map(of_yours));
    order(&mut rows);
    let total = rows.len();
    let pages = total.div_ceil(PER_PAGE).max(1);
    let page = page.clamp(1, pages);
    let live = rows
        .iter()
        .filter(|row| row["state"] != "ended" && row["own"] == "")
        .count();
    let rogue = rows.iter().filter(|row| row["rogue"] != "").count();
    let shown: Vec<Value> = rows
        .into_iter()
        .skip((page - 1) * PER_PAGE)
        .take(PER_PAGE)
        .collect();
    Ok(json!({
        "rows": shown, "page": page, "pages": pages, "total": total, "live": live, "rogue": rogue,
        "path": paths::db(state_dir).display().to_string(),
    }))
}

/// The line on a card of the session working on its PR: a fix session's is `fix`; a session of yours has none.
fn line(record: &Record) -> Value {
    let role = words(&record.kind).1;
    let busy = ["starting", "working"].contains(&record.state.as_str());
    let state = if busy { "working" } else { "idle" };
    let said_short = cut(said(record), SHOWN);
    let text = [role, state, &said_short]
        .iter()
        .filter(|part| !part.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(" · ");
    json!({
        "fix": record.kind != "review", "who": record.id, "name": role, "doing": said_short, "waits": record.line.waits, "on": record.line.on,
        "busy": busy, "now": cut(&record.tool, SHOWN), "nowSince": stamp(record.tool_at), "text": text, "title": doing(record),
    })
}

/// The review session of a PR once it has closed: when it ran and its Claude session, to open it again.
fn closed(record: &Record) -> Value {
    json!({
        "at": stamp(if record.event == "end" { record.event_at } else { record.since }),
        "startedAt": stamp(record.since), "queuedAt": null, "head": null, "session": record.claude, "open": false,
        "why": null, "ended": null, "reviewed": null,
    })
}

/// The PRs whose conflict session lives, by `<repo>#<number>`: the session's id and when its host began.
pub fn solving(conn: &Connection) -> Result<HashMap<String, (String, i64)>, String> {
    Ok(record::all(conn)?
        .into_iter()
        .filter(|record| {
            record.kind == "conflict" && record.state != "ended" && !record.pr.is_empty()
        })
        .map(|record| (record.pr, (record.id, record.began)))
        .collect())
}

/// A card's conflict point (in `missing` and in the ready line) names the session that solves it.
fn name_solver(card: &mut Value, who: &str) {
    let name = |list: &mut Value| {
        for point in list.as_array_mut().into_iter().flatten() {
            if point["kind"] != "conflict" {
                continue;
            }
            let say = point["say"].as_str().unwrap_or_default();
            let words = say.rsplit_once(" · ").map_or(say, |(words, _)| words);
            point["say"] = json!(format!("{words} · {who}"));
            point["owner"] = json!(who);
        }
    };
    name(&mut card["ready"]["missing"]);
    name(&mut card["ready"]["line"]["items"]);
}

/// Puts `live` and `past` on every card of the status: the lines of the sessions that work on a PR, and the review
/// session of one that has none now; `solve` and the conflict point's owner while its conflict session lives.
pub fn on_cards(conn: &Connection, state: &mut Value) -> Result<(), String> {
    let solving = solving(conn)?;
    let mut lines: HashMap<String, Vec<Value>> = HashMap::new();
    let mut past: HashMap<String, Value> = HashMap::new();
    for record in record::all(conn)? {
        if record.pr.is_empty() || ["chat", crate::mine::KIND].contains(&record.kind.as_str()) {
            continue;
        }
        if record.state != "ended" {
            lines
                .entry(record.pr.clone())
                .or_default()
                .push(line(&record));
        } else if record.kind == "review" {
            past.entry(record.pr.clone())
                .or_insert_with(|| closed(&record));
        }
    }
    let put = |card: &mut Value| {
        let key = format!(
            "{}#{}",
            card["repo"].as_str().unwrap_or_default(),
            card["number"]
        );
        let held = lines.get(&key).cloned().unwrap_or_default();
        card["past"] = past
            .get(&key)
            .filter(|_| held.iter().all(|one| one["fix"] == true))
            .cloned()
            .unwrap_or(Value::Null);
        card["live"] = json!(held);
        if let Some((who, began)) = solving.get(&key) {
            card["solve"] = json!({"who": who, "at": stamp(*began)});
            name_solver(card, who);
        }
    };
    for list in state["repos"].as_array_mut().into_iter().flatten() {
        list["prs"]
            .as_array_mut()
            .into_iter()
            .flatten()
            .for_each(put);
    }
    state["myPrs"]
        .as_array_mut()
        .into_iter()
        .flatten()
        .for_each(put);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(id: &str, kind: &str, key: &str, pr: &str, folder: &str) -> Record {
        Record {
            id: id.into(),
            kind: kind.into(),
            key: key.into(),
            pr: pr.into(),
            folder: folder.into(),
            host: id.into(),
            since: 1_000_000,
            began: 1_000_000,
            state: "working".into(),
            ..Record::default()
        }
    }

    #[test]
    fn a_restarted_session_row_shows_its_latest_start() {
        let mut review = record("review-payouts-138", "review", "", "payouts#138", "");
        review.began = 1_200_000;
        let row = of_record(&review, true);
        assert_eq!(row["startedAt"], clock::stamp(1_200_000), "{row}");
    }

    #[test]
    fn a_plan_row_names_its_repo_from_its_folder_and_has_both_links() {
        let folder = "/h/.pr-watch/checkouts/tickets/payouts-ABC-5012";
        let plan = record("plan-ABC-5012-payouts", "plan", "ABC-5012", "", folder);
        let row = of_record(&plan, true);
        assert_eq!(
            (
                row["repo"].as_str(),
                row["pr"].as_u64(),
                row["key"].as_str()
            ),
            (Some("payouts"), None, Some("ABC-5012")),
            "{row}"
        );
        assert_eq!(row["job"], "plan session");
        assert_eq!(row["can"]["term"], true, "{row}");
        assert_eq!(row["can"]["export"], true, "{row}");
        let ended = of_record(&plan, false);
        assert_eq!(ended["can"]["term"], false, "an ended one opens no window");
        assert_eq!(ended["can"]["export"], true, "{ended}");
    }

    #[test]
    fn a_build_row_takes_its_repo_from_the_folder_when_its_id_lacks_it() {
        let folder = "/h/.pr-watch/checkouts/tickets/payouts-ABC-5011";
        let build = record("plan-ABC-5011", "build", "ABC-5011", "", folder);
        assert_eq!(of_record(&build, true)["repo"], "payouts");
        let part = record(
            "build-ABC-5011-orders",
            "build",
            "ABC-5011@orders",
            "",
            folder,
        );
        assert_eq!(
            of_record(&part, true)["repo"],
            "orders",
            "a part names its repo"
        );
    }

    #[test]
    fn a_row_with_no_repo_to_find_stays_without_one_and_a_chat_gets_no_links() {
        let plan = record("plan-API-4849", "plan", "API-4849", "", "");
        let row = of_record(&plan, true);
        assert_eq!(
            (&row["repo"], row["can"]["term"].as_bool()),
            (&Value::Null, Some(true))
        );
        let chat = record("chat-1", "chat", "", "", "");
        let row = of_record(&chat, true);
        assert_eq!(
            (row["can"]["term"].as_bool(), row["can"]["export"].as_bool()),
            (Some(false), Some(false))
        );
    }
}
