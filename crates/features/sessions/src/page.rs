//! The sessions as the page draws them: the Sessions sheet's rows (live first, what each row can do, the hosts nothing
//! owns in red) and, on a card, the line of the session working on its PR (`live`) and its review session once it has
//! closed (`past`). What a session is stays in the records; this only words it.
use crate::Error;
use std::collections::HashMap;

use prw_core::action::ButtonWord;
use prw_core::clock;
use prw_core::config::Settings;
use prw_core::prkey::PrKey;
use prw_core::session::client::Client;
use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use serde_json::{json, Value};

use crate::event::Event;
use crate::listed::Listed;
use crate::record::Record;
use crate::view::View;
use crate::watchlog::WatchLog;
use crate::Session;

/// Rows on a page of the sheet.
pub const PER_PAGE: usize = 50;
/// The longest a live word is on a card. It lasts until the card moves to htmx: then the card's CSS cuts the cell at the
/// row's width, and this cut goes.
const SHOWN: usize = 60;
/// What a row's Stop says under the pointer.
const STOP_TIP: &str = "Ends its pass now: asks first";
/// What a done review's End session says under the pointer.
const END_TIP: &str = "The review is done; this ends its session early. Nothing changes on GitHub.";
const EXPORT_TIP: &str = "Save this session's whole history as one Markdown file, shown in Finder";
const END_IT_TIP: &str = "Closes its window, or stops its process, now";
const END_IT_SUB: &str =
    "Its window closes, or its process stops, now. Nothing of it is kept. This cannot be undone.";

/// The page's words for sessions.
pub struct Page;

impl Page {
    /// The word of a row's Export: it is no button of the page's `/api/action`, but a request of its own
    /// (`POST /api/terminal/export`).
    pub const EXPORT: &'static str = "export";

    /// Per kind of session: its word in the sheet, and the name its line on a card begins with.
    fn words(kind: Kind) -> (&'static str, &'static str) {
        match kind {
            Kind::Review => ("review", "Review"),
            Kind::Fix => ("fix session", "Fixing"),
            Kind::Conflict => ("conflict pass", "Solving the conflict"),
            Kind::Check => ("check session", "Fixing the check"),
            Kind::Plan => ("plan session", "Planning"),
            Kind::Build => ("build session", "Implementing"),
            Kind::Chat => ("chat", "Chat"),
            Kind::Watch => ("watch session", "Looking at"),
            Kind::Mine => ("your session", "Yours"),
        }
    }

    /// `words` of a kind's word; a word that is no kind names itself.
    fn words_of(word: &str) -> (&str, &str) {
        match Kind::parse(word) {
            Some(kind) => Self::words(kind),
            None => (word, word),
        }
    }

    /// `(repo, number)` of `<repo>#<number>`; none for a job with no PR yet.
    fn split(pr: &str) -> (Value, Value) {
        match pr.parse::<PrKey>() {
            Ok(pr) => (json!(pr.repo()), json!(pr.number())),
            Err(_) => (json!(PrKey::repo_of(pr)), Value::Null),
        }
    }

    /// The repo of a job with no PR yet (a plan or build session), from the record. Null when it has none.
    fn repo_of_ticket(record: &Record) -> Value {
        match record.repo() {
            "" => Value::Null,
            repo => json!(repo),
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
        [Self::said(record), record.tool.as_str()]
            .iter()
            .filter(|part| !part.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join(" · ")
    }

    /// A session's row. `live`: its host answers and its record has not ended.
    fn of_record(record: &Record, live: bool, settings: &Settings) -> Value {
        let (mut repo, number) = Self::split(&record.pr);
        if record.pr.is_empty() {
            repo = Self::repo_of_ticket(record);
        }
        let state = match (live, record.state.as_str()) {
            (false, _) => "ended",
            (true, "idle") => "open",
            (true, _) => "running",
        };
        let closed = (state == "open")
            .then(|| {
                Session::closes_at(
                    &record.state,
                    record.event_at.max(record.began),
                    clock::now(),
                    settings,
                )
            })
            .flatten();
        let ended = state == "ended" && record.event == "end";
        // a job with a ticket and no PR yet (a plan or build session) opens and exports like a fix session
        let has_job = !record.pr.is_empty() || !record.key.is_empty();
        json!({
            "id": record.id, "tmux": record.host, "pid": null, "session": record.claude, "kind": record.kind,
            "repo": repo, "pr": number, "job": Self::words(record.kind).0, "head": null, "key": record.key,
            "startedAt": clock::stamp(record.began), "endedAt": if ended { View::stamp(record.event_at) } else { Value::Null },
            "why": "", "detail": Self::doing(record), "state": state, "until": closed.map_or(Value::Null, View::stamp), "owes": false,
            "rogue": "", "own": "", "model": null, "actions": null, "units": null,
            "can": {
                "term": live && has_job,
                "end": match (live && record.kind == Kind::Review, state) {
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
        let (repo, number) = Self::split(host["pr"].as_str().unwrap_or_default());
        json!({
            "id": id, "tmux": id, "pid": null, "session": null, "kind": host["job"], "repo": repo, "pr": number,
            "job": Self::words_of(host["job"].as_str().unwrap_or_default()).0, "head": null, "key": host["ticket"],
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
            "repo": null, "pr": null, "job": Self::words(Kind::Mine).0, "head": null, "key": "",
            "startedAt": View::stamp(one.started), "endedAt": null, "why": "", "detail": format!("{name} · {}", one.folder),
            "state": if one.busy { "running" } else { "open" }, "until": null, "owes": false, "rogue": "",
            "own": format!("{name} · {}", one.folder), "model": null, "actions": null, "units": null,
            "can": {"term": false, "end": "", "export": false, "endIt": false},
        })
    }

    /// A text field of a row; empty when it is null.
    fn text<'a>(row: &'a Value, field: &str) -> &'a str {
        row[field].as_str().unwrap_or_default()
    }

    /// The window a row lives in, else its process.
    fn host_of(row: &Value) -> String {
        match (Self::text(row, "tmux"), row["pid"].as_u64()) {
            ("", Some(pid)) => format!("process {pid}"),
            ("", None) => Self::text(row, "id").to_string(),
            (tmux, _) => format!("tmux {tmux}"),
        }
    }

    /// Where a row is: its PR, else its ticket (a plan or build session has no PR yet), else its window or its process.
    fn where_is(row: &Value) -> String {
        let repo = Self::text(row, "repo");
        if let (false, Some(pr)) = (repo.is_empty(), row["pr"].as_u64()) {
            return format!("{repo} #{pr}");
        }
        let key = Self::text(row, "key");
        if Self::text(row, "rogue").is_empty() && !key.is_empty() {
            let ticket = key.split('@').next().unwrap_or(key);
            return [repo, ticket]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
        }
        Self::host_of(row)
    }

    /// A row's name: where it is and its job; a session of yours has its own name, then its window or its process.
    fn name(row: &Value) -> String {
        let own = Self::text(row, "own");
        if !own.is_empty() {
            return format!("{own} · {}", Self::host_of(row));
        }
        let (place, job) = (Self::where_is(row), Self::text(row, "job"));
        if job.is_empty() {
            place
        } else {
            format!("{place} · {job}")
        }
    }

    /// A row's state now, in words; `when` words one of its stamps.
    fn state_words(row: &Value, when: &dyn Fn(&str) -> String) -> String {
        match (Self::text(row, "state"), Self::text(row, "until")) {
            ("open", _) if row["owes"] == true => "idle, open until it answers your session".into(),
            ("open", "") => "idle, open for questions".into(),
            ("open", until) => format!("idle, open for questions until {}", when(until)),
            ("ended", _) => {
                let ended = match Self::text(row, "endedAt") {
                    "" => "ended".to_string(),
                    at => format!("ended {}", when(at)),
                };
                match Self::text(row, "why") {
                    "" => ended,
                    why => format!("{ended}: {why}"),
                }
            }
            _ => "running".into(),
        }
    }

    /// What a row is now and since when. A rogue host's reason and its window come first; a session of yours has no state.
    fn facts(row: &Value, when: &dyn Fn(&str) -> String) -> String {
        let (own, rogue) = (Self::text(row, "own"), Self::text(row, "rogue"));
        let mut facts = Vec::new();
        if !rogue.is_empty() {
            facts.push(format!("rogue: {rogue}"));
            if !Self::text(row, "repo").is_empty() && !Self::text(row, "tmux").is_empty() {
                facts.push(format!("tmux {}", Self::text(row, "tmux")));
            }
        }
        if own.is_empty() {
            facts.push(Self::state_words(row, when));
        }
        let started = Self::text(row, "startedAt");
        if !started.is_empty() {
            let since = if own.is_empty() && rogue.is_empty() {
                "started"
            } else {
                "since"
            };
            facts.push(format!("{since} {}", when(started)));
        }
        facts.join(" · ")
    }

    /// The tone of a row's dot: red for a rogue host, grey for one of yours or an ended one, blue while it works, else green.
    fn tone(row: &Value) -> &'static str {
        if !Self::text(row, "rogue").is_empty() {
            "red"
        } else if !Self::text(row, "own").is_empty() || Self::text(row, "state") == "ended" {
            "grey"
        } else if Self::text(row, "state") == "running" {
            "blue"
        } else {
            "green"
        }
    }

    /// What a row can be pressed to do, `{do, words, tip, ask?}`, in the order the page draws them: Stop (which asks first)
    /// or End session, Export, End it (which asks first). The page's `can` says which; Open terminal is the row's own click.
    fn presses(row: &Value) -> Vec<Value> {
        let can = &row["can"];
        let press =
            |word: &str, words: &str, tip: &str| json!({"do": word, "words": words, "tip": tip});
        let asks = |mut press: Value, title: String, sub: &str| {
            press["ask"] = json!({"title": title, "sub": sub});
            press
        };
        let mut presses = Vec::new();
        let end = can["end"].as_str();
        if end == Some("review-stop") {
            let (repo, number) = (Self::text(row, "repo"), row["pr"].as_u64().unwrap_or(0));
            presses.push(asks(
                press(ButtonWord::ReviewStop.as_str(), "Stop", STOP_TIP),
                format!("Stop the review of {repo} #{number}?"),
                ButtonWord::REVIEW_STOP_THEIRS,
            ));
        } else if end == Some("review-close") {
            presses.push(press(
                ButtonWord::ReviewClose.as_str(),
                "End session",
                END_TIP,
            ));
        }
        if can["export"] == true {
            presses.push(press(Self::EXPORT, "Export", EXPORT_TIP));
        }
        if can["endIt"] == true {
            presses.push(asks(
                press(ButtonWord::EndRogue.as_str(), "End it", END_IT_TIP),
                format!("End {}?", Self::name(row)),
                END_IT_SUB,
            ));
        }
        presses
    }

    /// Puts a row's `name`, `facts` (its times worded as `now` sees them), `tone` and `presses` on it: what the window draws
    /// of it.
    pub fn word(row: &mut Value, now: i64) {
        let when = |stamp: &str| {
            clock::parse(stamp).map_or_else(|| stamp.to_string(), |secs| clock::when(secs, now))
        };
        row["name"] = json!(Self::name(row));
        row["facts"] = json!(Self::facts(row, &when));
        row["tone"] = json!(Self::tone(row));
        row["presses"] = json!(Self::presses(row));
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
    pub fn sheet(state_dir: &StateDir, conn: &Connection, page: usize) -> Result<Value, Error> {
        let hosts = Client::new(state_dir).list();
        let settings = Settings::of(state_dir);
        let records = Record::all(conn)?;
        let mut rows: Vec<Value> = records
            .iter()
            .map(|record| {
                let held = hosts.iter().any(|host| host["id"] == record.host);
                let live = held && record.state != "ended";
                let mut row = Self::of_record(record, live, &settings);
                if live {
                    row["watchlog"] = json!(WatchLog::read(conn, &record.id).lines());
                }
                row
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
                .map(Self::of_rogue),
        );
        rows.extend(Listed::yours(&records).iter().map(Self::of_yours));
        Self::order(&mut rows);
        let total = rows.len();
        let pages = total.div_ceil(PER_PAGE).max(1);
        let page = page.clamp(1, pages);
        let live = rows
            .iter()
            .filter(|row| row["state"] != "ended" && row["own"] == "")
            .count();
        let rogue = rows.iter().filter(|row| row["rogue"] != "").count();
        let now = clock::now();
        let shown: Vec<Value> = rows
            .into_iter()
            .skip((page - 1) * PER_PAGE)
            .take(PER_PAGE)
            .map(|mut row| {
                Self::word(&mut row, now);
                row
            })
            .collect();
        Ok(json!({
            "rows": shown, "page": page, "pages": pages, "total": total, "live": live, "rogue": rogue,
            "path": state_dir.db().display().to_string(),
        }))
    }

    /// The line on a card of the session working on its PR: a fix session's is `fix`; a session of yours has none.
    fn line(record: &Record) -> Value {
        let role = Self::words(record.kind).1;
        let busy = ["starting", "working"].contains(&record.state.as_str());
        let state = if busy { "working" } else { "idle" };
        let said_short = Event::cut(Self::said(record), SHOWN);
        let text = [role, state, &said_short]
            .iter()
            .filter(|part| !part.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join(" · ");
        json!({
            "fix": record.kind != Kind::Review, "who": record.id, "name": role, "doing": said_short, "waits": record.line.waits, "on": record.line.on,
            "busy": busy, "now": Event::cut(&record.tool, SHOWN), "nowSince": View::stamp(record.tool_at), "text": text, "title": Self::doing(record),
        })
    }

    /// The review session of a PR once it has closed: when it ran and its Claude session, to open it again.
    fn closed(record: &Record) -> Value {
        json!({
            "at": View::stamp(if record.event == "end" { record.event_at } else { record.since }),
            "startedAt": View::stamp(record.since), "queuedAt": null, "head": null, "session": record.claude, "open": false,
            "why": null, "ended": null, "reviewed": null,
        })
    }

    /// The PRs whose conflict session lives, by `<repo>#<number>`: the session's id and when its host began.
    pub fn solving(conn: &Connection) -> Result<HashMap<String, (String, i64)>, Error> {
        Ok(Record::all(conn)?
            .into_iter()
            .filter(|record| {
                record.kind == Kind::Conflict && record.state != "ended" && !record.pr.is_empty()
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
    pub fn on_cards(conn: &Connection, state: &mut Value) -> Result<(), Error> {
        let solving = Self::solving(conn)?;
        let mut lines: HashMap<String, Vec<Value>> = HashMap::new();
        let mut past: HashMap<String, Value> = HashMap::new();
        for record in Record::all(conn)? {
            if record.pr.is_empty() || matches!(record.kind, Kind::Chat | Kind::Mine) {
                continue;
            }
            if record.state != "ended" {
                let mut one = Self::line(&record);
                one["watch"] = json!(WatchLog::read(conn, &record.id).newest());
                lines.entry(record.pr.clone()).or_default().push(one);
            } else if record.kind == Kind::Review {
                past.entry(record.pr.clone())
                    .or_insert_with(|| Self::closed(&record));
            }
        }
        let put = |card: &mut Value| {
            let key = PrKey::new(
                card["repo"].as_str().unwrap_or_default(),
                card["number"].as_u64().unwrap_or(0),
            )
            .to_string();
            let held = lines.get(&key).cloned().unwrap_or_default();
            card["past"] = past
                .get(&key)
                .filter(|_| held.iter().all(|one| one["fix"] == true))
                .cloned()
                .unwrap_or(Value::Null);
            card["live"] = json!(held);
            if let Some((who, began)) = solving.get(&key) {
                card["solve"] = json!({"who": who, "at": View::stamp(*began)});
                Self::name_solver(card, who);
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
}

#[cfg(test)]
#[path = "tests/page.rs"]
mod tests;
