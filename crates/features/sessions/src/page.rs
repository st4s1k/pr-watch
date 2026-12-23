use crate::Error;
use std::collections::{HashMap, HashSet};

use prw_action::action::ButtonWord;
use prw_answers::cardsessions::{
    CardSessions, ChainSession, LiveSession, PastSession, SessionProvider, SolveSession,
};
use prw_core::cli::providers::Providers;
use prw_core::cli::Cli;
use prw_core::config::Settings;
use prw_core::log;
use prw_core::session::Kind;
use prw_core::sessions::Sessions;
use prw_core::state::State;
use prw_pr::pr::Pr;
use prw_store::door;
use prw_store::pass::Pass;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::event::Event;
use crate::hostsplit::HostSplit;
use crate::listed::Listed;
use crate::live::Live;
use crate::record::Record;
use crate::view::View;
use crate::waitmarks::WaitMarks;
use crate::watchlog::WatchLog;
use crate::Session;

pub const PER_PAGE: usize = 50;
const SHOWN: usize = 60;
const STOP_TIP: &str = "Ends its pass now: asks first";
const FIX_STOP_TIP: &str =
    "Stops its session now: asks first. Resume on its card goes on in the same conversation.";
const TICKET_STOP_TIP: &str = "Stops its session now: asks first.";
const FIX_STOP_SUB: &str = "Its session closes. Its staged and unsaved files stay. Nothing starts by itself. Resume on its card goes on in the same conversation.";
const CONFLICT_STOP_SUB: &str = "Its session closes. Its rebase stays where it stopped, with the files solved so far. Nothing starts by itself. Resume on its card goes on in the same conversation.";
const END_TIP: &str = "The review is done; this ends its session early. Nothing changes on GitHub.";
const JOB_DONE_END_TIP: &str = "The job is done; this ends its session early. It asks nothing.";
const WATCH_END_TIP: &str = "Ends the watch session. It asks nothing.";
const EXPORT_TIP: &str = "Save this session's whole history as one Markdown file, shown in Finder";
const END_IT_TIP: &str = "Closes its window, or stops its process, now";
const END_IT_SUB: &str =
    "Its window closes, or its process stops, now. Nothing of it is kept. This cannot be undone.";

pub struct Page;

impl Page {
    pub const EXPORT: &'static str = "export";

    fn words(kind: Kind) -> (&'static str, &'static str) {
        match kind {
            Kind::Review => ("review", "Review"),
            Kind::Fix => ("fix session", "Fixing"),
            Kind::Conflict => ("conflict pass", "Solving the conflict"),
            Kind::Check => ("check session", "Fixing the check"),
            Kind::Plan => ("plan session", "Planning"),
            Kind::Build => ("build session", "Implementing"),
            Kind::Local => ("local work session", "Local work"),
            Kind::Chat => ("chat", "Chat"),
            Kind::Watch => ("watch session", "Looking at"),
            Kind::Mine => ("your session", "Yours"),
        }
    }

    fn words_of(word: &str) -> (&str, &str) {
        match Kind::parse(word) {
            Some(kind) => Self::words(kind),
            None => (word, word),
        }
    }

    fn split(pr: &str) -> (Value, Value) {
        match pr.parse::<PrKey>() {
            Ok(pr) => (json!(pr.repo()), json!(pr.number())),
            Err(_) => (json!(PrKey::repo_of(pr)), Value::Null),
        }
    }

    fn repo_of_ticket(record: &Record) -> Value {
        match record.repo() {
            "" => Value::Null,
            repo => json!(repo),
        }
    }

    fn said(record: &Record) -> &str {
        if record.line.doing.is_empty() {
            &record.now
        } else {
            &record.line.doing
        }
    }

    fn doing(record: &Record) -> String {
        [Self::said(record), record.tool.as_str()]
            .iter()
            .filter(|part| !part.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join(" · ")
    }

    fn pr_is(conn: &Db, pr: &str, expected: Pr) -> Result<bool, Error> {
        Ok(
            door::Kept::read(conn, "pr", pr)?.and_then(|kept| Pr::parse(&kept.state))
                == Some(expected),
        )
    }

    pub fn job_open(conn: &Db, record: &Record) -> Result<bool, Error> {
        Ok(match record.kind {
            Kind::Review => {
                let pr_ended = door::Kept::read(conn, "pr", &record.pr)?
                    .is_some_and(|kept| matches!(kept.state.as_str(), "merged" | "closed"));
                if pr_ended {
                    return Ok(false);
                }
                match Pass::kept(conn, &record.pr)? {
                    Some(Pass::Running | Pass::Paused) => true,
                    Some(_) => false,
                    None => record.state != "idle",
                }
            }
            Kind::Fix => Self::pr_is(conn, &record.pr, Pr::Fixing)?,
            Kind::Conflict => Self::pr_is(conn, &record.pr, Pr::ConflictsWithMain)?,
            Kind::Check => Self::pr_is(conn, &record.pr, Pr::CheckFailing)?,
            Kind::Plan | Kind::Build => {
                let Some(ticket) = record.key.ticket() else {
                    return Ok(false);
                };
                door::Kept::read(conn, "step", ticket.as_str())?.is_some_and(|kept| {
                    matches!(kept.state.as_str(), "read" | "plan" | "build" | "test")
                })
            }
            Kind::Local | Kind::Chat | Kind::Watch | Kind::Mine => false,
        })
    }

    fn of_waiting(mut row: Value, words: &str) -> Value {
        row["state"] = json!("running");
        row["until"] = Value::Null;
        row["detail"] = json!(words);
        row
    }

    fn of_record(record: &Record, live: bool, job_open: bool, settings: &Settings) -> Value {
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
            .then(|| Session::closes_at(&record.state, record.last_sign(), clock::now(), settings))
            .flatten();
        let ended = state == "ended" && record.event == "end";
        let has_job = !record.pr.is_empty() || !record.key.is_empty();
        let watch = record.kind == Kind::Watch;
        let end = if !live || matches!(record.kind, Kind::Chat | Kind::Mine) {
            ""
        } else if job_open {
            match record.kind {
                Kind::Review => "review-stop",
                Kind::Fix | Kind::Conflict | Kind::Check => "pr-stop",
                Kind::Plan | Kind::Build => "ticket-stop",
                Kind::Watch | Kind::Local | Kind::Chat | Kind::Mine => "",
            }
        } else {
            match record.kind {
                Kind::Review => "review-close",
                Kind::Fix
                | Kind::Conflict
                | Kind::Check
                | Kind::Plan
                | Kind::Build
                | Kind::Local
                | Kind::Chat
                | Kind::Watch
                | Kind::Mine => "session-end",
            }
        };
        json!({
            "id": record.id, "tmux": record.host.as_ref().map_or("", prw_types::SessionId::as_str), "pid": null,
            "session": record.conversation.as_ref().map_or("", prw_types::ConversationId::as_str),
            "kind": record.kind,
            "cli": record.cli.word(), "cliName": record.cli.name(), "cliWhy": record.cli_why,
            "continuedFrom": record.continued_from.as_ref().map_or("", prw_types::SessionId::as_str),
            "repo": repo, "pr": number, "job": Self::words(record.kind).0, "head": null, "key": record.key,
            "startedAt": clock::stamp(record.began), "endedAt": if ended { View::stamp(record.event_at) } else { Value::Null },
            "why": "", "detail": Self::doing(record), "state": state, "until": closed.map_or(Value::Null, View::stamp), "owes": false,
            "rogue": "", "own": "", "model": null, "actions": null, "units": null,
            "can": {
                "term": live && has_job && !watch,
                "end": end,
                "export": has_job && !watch,
                "endIt": false,
            },
        })
    }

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

    fn text<'a>(row: &'a Value, field: &str) -> &'a str {
        row[field].as_str().unwrap_or_default()
    }

    fn host_of(row: &Value) -> String {
        match (Self::text(row, "tmux"), row["pid"].as_u64()) {
            ("", Some(pid)) => format!("process {pid}"),
            ("", None) => Self::text(row, "id").to_string(),
            (id, _) => format!("session {id}"),
        }
    }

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

    fn facts(row: &Value, when: &dyn Fn(&str) -> String) -> String {
        let (own, rogue) = (Self::text(row, "own"), Self::text(row, "rogue"));
        let mut facts = Vec::new();
        if !rogue.is_empty() {
            facts.push(format!("rogue: {rogue}"));
            if !Self::text(row, "repo").is_empty() && !Self::text(row, "tmux").is_empty() {
                facts.push(format!("session {}", Self::text(row, "tmux")));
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
        if end == Some("review-close") {
            presses.push(press(
                ButtonWord::ReviewClose.as_str(),
                "End session",
                END_TIP,
            ));
        } else if end == Some("session-end") {
            let tip = if Self::text(row, "kind") == "watch" {
                WATCH_END_TIP
            } else {
                JOB_DONE_END_TIP
            };
            presses.push(press(ButtonWord::SessionEnd.as_str(), "End session", tip));
        }
        if can["export"] == true {
            presses.push(press(Self::EXPORT, "Export", EXPORT_TIP));
        }
        match end {
            Some("review-stop") => {
                let (repo, number) = (Self::text(row, "repo"), row["pr"].as_u64().unwrap_or(0));
                presses.push(asks(
                    press(ButtonWord::ReviewStop.as_str(), "Stop", STOP_TIP),
                    format!("Stop the review of {repo} #{number}?"),
                    ButtonWord::REVIEW_STOP_THEIRS,
                ));
            }
            Some("pr-stop") => {
                let (repo, number) = (Self::text(row, "repo"), row["pr"].as_u64().unwrap_or(0));
                let (kind_word, sub) = match Self::text(row, "kind") {
                    "conflict" => ("conflict session", CONFLICT_STOP_SUB),
                    "check" => ("check session", FIX_STOP_SUB),
                    _ => ("fix session", FIX_STOP_SUB),
                };
                presses.push(asks(
                    press(ButtonWord::PrStop.as_str(), "Stop", FIX_STOP_TIP),
                    format!("Stop the {kind_word} of {repo} #{number}?"),
                    sub,
                ));
            }
            Some("ticket-stop") => {
                let key = Self::text(row, "key");
                let ticket = key.split('@').next().unwrap_or(key);
                presses.push(asks(
                    press("ticket-stop", "Stop", TICKET_STOP_TIP),
                    format!("Stop the session on {ticket}?"),
                    ButtonWord::TICKET_STOP_ONE,
                ));
            }
            _ => {}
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

    pub fn word(row: &mut Value, now: i64) {
        let when = |stamp: &str| {
            clock::parse(stamp).map_or_else(|| stamp.to_string(), |secs| clock::when(secs, now))
        };
        row["name"] = json!(Self::name(row));
        row["facts"] = json!(Self::facts(row, &when));
        row["tone"] = json!(Self::tone(row));
        row["presses"] = json!(Self::presses(row));
    }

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

    pub fn sheet(
        state_dir: &StateDir,
        sessions: &dyn Sessions,
        conn: &Db,
        page: usize,
    ) -> Result<Value, Error> {
        let hosts = sessions.list();
        let settings = Settings::of(state_dir);
        let records = Record::all(conn)?;
        let split = HostSplit::of(&hosts, &records);
        let (marks, now) = (WaitMarks::live(state_dir), clock::now());
        let mut unread = None;
        let mut rows: Vec<Value> = records
            .iter()
            .map(|record| {
                let live = split.runs(record);
                let job_open = live
                    && Self::job_open(conn, record).unwrap_or_else(|why| {
                        unread.get_or_insert(why);
                        true
                    });
                let mut row = Self::of_record(record, live, job_open, &settings);
                if live {
                    let log = WatchLog::read(conn, record.id.as_str());
                    row["watchlog"] = json!(log.lines(now));
                    if let Some(words) = marks.build_words(record, now) {
                        row = Self::of_waiting(row, &words);
                    }
                }
                row
            })
            .collect();
        if let Some(why) = unread {
            log::action(&format!(
                "sessions page: a job's state was not read, its row offers Stop: {why}"
            ));
        }
        rows.extend(split.rogues().iter().copied().map(Self::of_rogue));
        if Providers::new(state_dir).used_clis().contains(&Cli::Claude) {
            rows.extend(Listed::yours(&records).iter().map(Self::of_yours));
        }
        Self::order(&mut rows);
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

    pub(crate) fn line_typed(record: &Record) -> LiveSession {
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
        let live = if busy {
            Live::of(record)
        } else {
            Live::default()
        };
        let (now, now_at) =
            if !live.now.is_empty() && (live.now_at >= record.tool_at || record.tool.is_empty()) {
                (
                    Event::cut(&live.now, SHOWN),
                    if live.now_at > 0 {
                        live.now_at
                    } else {
                        record.tool_at
                    },
                )
            } else {
                (Event::cut(&record.tool, SHOWN), record.tool_at)
            };
        LiveSession {
            fix: record.kind != Kind::Review,
            who: record.id.to_string(),
            name: role.to_string(),
            doing: said_short,
            waits: record.line.waits.clone(),
            on: record.line.on.clone(),
            cli: record.cli.word().to_string(),
            cli_name: record.cli.name().to_string(),
            cli_why: record.cli_why.clone(),
            continued_from: record
                .continued_from
                .as_ref()
                .map_or_else(String::new, ToString::to_string),
            busy,
            now,
            now_since: (now_at > 0).then(|| clock::stamp(now_at)),
            said: live.said,
            text,
            title: Self::doing(record),
            watch: Value::Null,
            sessions: Vec::new(),
        }
    }

    #[cfg(test)]
    pub(crate) fn line(record: &Record) -> Value {
        let one = Self::line_typed(record);
        json!({
            "fix": one.fix, "who": one.who, "name": one.name, "doing": one.doing, "waits": one.waits, "on": one.on,
            "cli": one.cli, "cliName": one.cli_name, "cliWhy": one.cli_why, "continuedFrom": one.continued_from,
            "busy": one.busy, "now": one.now, "nowSince": one.now_since, "said": one.said, "text": one.text, "title": one.title,
        })
    }

    fn waiting_line_typed(record: &Record, words: &str) -> LiveSession {
        let mut line = Self::line_typed(record);
        line.busy = true;
        line.doing = words.to_string();
        line.now = String::new();
        line.now_since = None;
        line.text = format!("{} · {words}", Self::words(record.kind).1);
        line.title = words.to_string();
        line
    }

    fn closed_typed(record: &Record) -> PastSession {
        let end = if record.event == "end" {
            record.event_at
        } else {
            record.since
        };
        PastSession {
            at: (end > 0).then(|| clock::stamp(end)),
            started_at: (record.since > 0).then(|| clock::stamp(record.since)),
            queued_at: None,
            head: None,
            session: record
                .conversation
                .as_ref()
                .map_or_else(String::new, ToString::to_string),
            open: false,
            cli: record.cli.word().to_string(),
            cli_name: record.cli.name().to_string(),
            cli_why: record.cli_why.clone(),
            continued_from: record
                .continued_from
                .as_ref()
                .map_or_else(String::new, ToString::to_string),
            why: None,
            ended: None,
            sessions: Vec::new(),
        }
    }

    fn chain_of_typed(records: &[Record], leaf: &Record) -> Vec<ChainSession> {
        let mut chain = Vec::new();
        let mut seen = HashSet::new();
        let mut current = Some(leaf);
        while let Some(record) = current {
            if !seen.insert(record.id.as_str()) {
                break;
            }
            chain.push(ChainSession {
                id: record.id.to_string(),
                cli: record.cli.word().to_string(),
                cli_name: record.cli.name().to_string(),
                cli_why: record.cli_why.clone(),
                state: record.state.clone(),
            });
            current = record
                .continued_from
                .as_ref()
                .and_then(|prior| records.iter().find(|r| &r.id == prior));
        }
        chain.reverse();
        chain
    }

    fn provider_of(records: &[Record], record: &Record) -> SessionProvider {
        let chain = Self::chain_of_typed(records, record);
        SessionProvider {
            cli: record.cli.word().to_string(),
            cli_name: record.cli.name().to_string(),
            cli_why: record.cli_why.clone(),
            continued_from: record
                .continued_from
                .as_ref()
                .map_or_else(String::new, ToString::to_string),
            sessions: if chain.len() > 1 { chain } else { Vec::new() },
        }
    }

    pub fn solving(conn: &Db) -> Result<HashMap<String, (String, i64)>, Error> {
        Ok(Self::solved_by(Record::solving(conn)?))
    }

    fn solved_by(records: impl IntoIterator<Item = Record>) -> HashMap<String, (String, i64)> {
        records
            .into_iter()
            .map(|record| (record.pr, (record.id.to_string(), record.began)))
            .collect()
    }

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

    pub fn session_cards(conn: &Db, marks: &WaitMarks) -> Result<SessionCards, Error> {
        let records = Record::all(conn)?;
        let solving = Self::solved_by(records.iter().filter(|record| record.is_solving()).cloned());
        let mut lines: HashMap<String, Vec<(i64, LiveSession)>> = HashMap::new();
        let mut past: HashMap<String, PastSession> = HashMap::new();
        for record in &records {
            if record.pr.is_empty() || matches!(record.kind, Kind::Chat | Kind::Mine) {
                continue;
            }
            if record.state != "ended" {
                let now = clock::now();
                let mut one = marks.build_words(record, now).map_or_else(
                    || Self::line_typed(record),
                    |words| Self::waiting_line_typed(record, &words),
                );
                one.watch = json!(WatchLog::read(conn, record.id.as_str()).newest(now));
                let chain = Self::chain_of_typed(&records, record);
                if chain.len() > 1 {
                    one.sessions = chain;
                }
                lines
                    .entry(record.pr.clone())
                    .or_default()
                    .push((record.began, one));
            } else if record.kind == Kind::Review {
                past.entry(record.pr.clone()).or_insert_with(|| {
                    let mut closed = Self::closed_typed(record);
                    let chain = Self::chain_of_typed(&records, record);
                    if chain.len() > 1 {
                        closed.sessions = chain;
                    }
                    closed
                });
            }
        }
        for group in lines.values_mut() {
            group.sort_by_key(|(began, _)| *began);
        }
        Ok(SessionCards {
            records,
            lines,
            past,
            solving,
        })
    }

    pub fn on_cards(conn: &Db, marks: &WaitMarks, state: &mut Value) -> Result<(), Error> {
        let cards = Self::session_cards(conn, marks)?;
        for list in state["repos"].as_array_mut().into_iter().flatten() {
            list["prs"]
                .as_array_mut()
                .into_iter()
                .flatten()
                .for_each(|card| cards.apply_json(card));
        }
        cards.on_my_prs(state);
        Ok(())
    }
}

pub struct SessionCards {
    records: Vec<Record>,
    lines: HashMap<String, Vec<(i64, LiveSession)>>,
    past: HashMap<String, PastSession>,
    solving: HashMap<String, (String, i64)>,
}

impl SessionCards {
    pub fn for_pr(&self, key: &str, background_session: Option<&str>) -> CardSessions {
        let live: Vec<LiveSession> = self
            .lines
            .get(key)
            .map(|list| list.iter().map(|(_, one)| one.clone()).collect())
            .unwrap_or_default();
        let past = self
            .past
            .get(key)
            .filter(|_| live.iter().all(|one| one.fix))
            .cloned();
        let provider = background_session.and_then(|session_id| {
            let found = self
                .records
                .iter()
                .find(|record| !session_id.is_empty() && record.id.as_str() == session_id)
                .or_else(|| {
                    self.records.iter().find(|record| {
                        record.pr == key && record.kind == Kind::Review && record.state != "ended"
                    })
                });
            found.map(|record| Page::provider_of(&self.records, record))
        });
        let solve = self.solving.get(key).map(|(who, began)| SolveSession {
            who: who.clone(),
            at: (*began > 0).then(|| clock::stamp(*began)),
        });
        CardSessions {
            past,
            live,
            provider,
            solve,
        }
    }

    pub fn on_my_prs(&self, state: &mut Value) {
        state["myPrs"]
            .as_array_mut()
            .into_iter()
            .flatten()
            .for_each(|card| self.apply_json(card));
    }

    fn apply_json(&self, card: &mut Value) {
        let number = prw_types::PrNumber::new(card["number"].as_u64().unwrap_or(0));
        let key = card["repo"]
            .as_str()
            .unwrap_or_default()
            .parse()
            .map_or_else(|_| PrKey::empty(number), |repo| PrKey::new(repo, number))
            .to_string();
        let background_session = card["background"]
            .is_object()
            .then(|| card["background"]["session"].as_str().unwrap_or_default());
        let found = self.for_pr(&key, background_session);
        card["past"] = found
            .past
            .as_ref()
            .map_or(Value::Null, |past| past.json(&Value::Null));
        card["live"] = json!(found.live.iter().map(LiveSession::json).collect::<Vec<_>>());
        if let Some(provider) = &found.provider {
            provider.write_into(&mut card["background"]);
        }
        if let Some(solve) = &found.solve {
            card["solve"] = json!({"who": solve.who, "at": solve.at});
            Page::name_solver(card, &solve.who);
        }
    }
}

#[cfg(test)]
#[path = "tests/page.rs"]
mod tests;
