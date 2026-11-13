// /progress's "Running now" (specs/progress-format.txt): a row for each runner, its label in a fixed column and what it does in one
// line, a second line only for what more there is. A stop or a pause first, then Build (the feature runner), Tests (the tests
// job), Tools (the tools runner), Bugs (the bug runner), Fixes (the tests runner), Refactor (the Refactor runner), and Errors when an
// error came back after its fix shipped. The words of the TypeScript reader's running.ts, stop.ts and testsjob.ts, made from the
// typed read; a part that could not be read says "unknown <what>: <why>" in its row.
use super::extra::Extra;
use super::holdwords::{own_pauses, pause, stop_words};
use super::jobwords::tests_words;
use super::lines::{cut, fit, short, width, LINE};
use crate::read;
use crate::reader::building::Building;
use crate::reader::errors::Kind;
use crate::reader::flight::{Flight, InFlight};
use crate::reader::lanes::{GatePause, Stopped};
use crate::reader::queue::QueueRow;
use crate::reader::runner::{Runner, State};
use crate::reader::shipping::StageState;
use crate::reader::stages::{Stage, StageName};
use serde_json::Value;

const LABEL: usize = 9; // the label column
const ROOM: usize = LINE - 2 - LABEL; // what a line has after it

/// One stage after the build, in a few words: "scripts parse", "pushed 00:31", "release: v1.76.3 · being cut, 2 of ~4 min"
fn ship_words(x: &Stage) -> String {
    let name = x.name.word().to_lowercase();
    match x.state {
        StageState::Done => match name.as_str() {
            "push" => format!("pushed {}", x.value),
            "release" => format!("released {}", x.value),
            _ => x.detail.clone(),
        },
        StageState::Running => format!("{name}: {}, {} {}", x.detail, x.value, x.unit).trim_end().to_string(),
        StageState::Failed => format!("{name} failed: {}", x.detail),
        _ => format!("{name} {}", x.detail),
    }
}

/// An item being shipped at the stage it is in (the last one once all are done), and when it is released
fn shipping(f: &Flight, before: &str) -> String {
    let Some(at) = f.stages.iter().skip(1).find(|x| x.state != StageState::Done).or(f.stages.last()) else { return String::new() };
    let eta = if !f.release_eta.is_empty() && at.name != StageName::Release { format!(" · release about {}", f.release_eta) } else { String::new() };
    fit(before, &f.item, &format!(" ({}) · {}{eta}", f.commit, ship_words(at)), ROOM)
}

/// What a runner does: the item it builds (its builder's note after, as far as it goes), the one it ships, the one built and next
/// to ship. `expected`: how long its build usually takes, minutes
fn doing(b: Option<&Building>, expected: Option<f64>, f: Option<&Flight>, waiting: Option<&str>) -> Vec<String> {
    let mut out = vec![];
    if let Some(b) = b {
        let of = expected.filter(|m| *m != 0.0).map_or(String::new(), |m| format!(" of ~{m}"));
        let line = fit("", &b.item, &format!(" · {}{of} min", b.minutes), ROOM);
        out.push(if b.note.is_empty() { line } else { format!("{line} · {}", b.note) });
    }
    if let Some(f) = f.filter(|f| !f.commit.is_empty()) {
        out.push(shipping(f, if b.is_some() { "shipping " } else { "" }));
    }
    if let Some(w) = waiting {
        out.push(format!("built, next to ship: {}", short(w)));
    }
    out
}

/// A runner's stop: since when, why, on which item
fn stopped_words(s: &Stopped) -> String {
    let why = format!("stopped since {}: {}", s.time, s.why);
    if !s.item.is_empty() && width(&why) < ROOM - 30 { fit(&format!("{why} (on \""), &s.item, "\")", ROOM) } else { why }
}

/// A runner's wait at the gate in words: "waits for room · about 02:10"
fn room_wait(p: Option<&GatePause>) -> String {
    format!("waits for room{}", p.filter(|p| !p.until.is_empty()).map_or(String::new(), |p| format!(" · about {}", p.until)))
}

/// A runner as a row needs it: its state, what it does, what waits in its list and inbox, its words when it waits for work
/// (`idle`) and the lines only it has (`more`)
struct Lane<'a> {
    state: &'a str,
    stopped: Option<&'a Stopped>,
    paused: Option<&'a GatePause>,
    doing: Vec<String>,
    count: usize,
    inbox: usize,
    idle: Option<String>,
    more: Vec<String>,
}

/// A runner's lines: what it does and then a state worth saying, else its state and what waits ("11 in its list, 9 more in the
/// inbox"); then its own lines. `by_you`: the board's Stop stopped everything
fn lane(l: Lane, by_you: bool) -> Vec<String> {
    let mut state = match l.state {
        "off" => "not running (start it with prw-dev run start)".to_string(),
        "waiting" => "waiting for an item".to_string(),
        "stopping" => "stops after this item".to_string(),
        "restarting" => "restarts after this item".to_string(),
        _ => String::new(),
    };
    match (l.state, l.stopped, &l.idle) {
        ("stopped", Some(s), _) => state = stopped_words(s),
        ("off", _, _) if by_you => state = "stopped by you".into(),
        ("waiting", _, Some(idle)) => state = idle.clone(),
        ("paused", _, _) => state = room_wait(l.paused),
        _ => {}
    }
    let waits = if l.count > 0 || l.inbox > 0 {
        let list = if l.count > 0 { format!("{} in its list", l.count) } else { "nothing in its list".to_string() };
        let inbox = if l.inbox > 0 { format!(", {}{} in the inbox", l.inbox, if l.count > 0 { " more" } else { "" }) } else { String::new() };
        vec![format!("{list}{inbox}")]
    } else {
        vec![]
    };
    let mut lines = if !l.doing.is_empty() {
        let mut lines = l.doing;
        if !state.is_empty() && l.state != "waiting" {
            lines.push(state);
        }
        lines
    } else {
        std::iter::once(if state.is_empty() { "running".to_string() } else { state }).chain(waits).collect()
    };
    lines.extend(l.more);
    lines
}

/// A runner's state as the lines name it
fn state_word(s: State) -> &'static str {
    match s {
        State::Restarting => "restarting",
        State::Stopped => "stopped",
        State::Off => "off",
        State::Stopping => "stopping",
        State::Paused => "paused",
        State::Building => "building",
        State::Shipping => "shipping",
        State::Running => "running",
        State::Waiting => "waiting",
    }
}

/// The inbox files a runner could not apply ('' the feature runner, 'bugs')
fn not_applied(ex: &Extra, lane: &str) -> Vec<String> {
    ex.not_applied.iter().filter(|n| n.lane == lane).map(|n| format!("inbox at {}: {}", n.time.get(11..).unwrap_or(""), n.text)).collect()
}

/// How long the build of the row being built is expected to take, minutes
fn expected(rows: &[QueueRow]) -> Option<f64> {
    rows.iter().find(|r| r.building).and_then(|r| r.minutes)
}

/// The in-flight item of a lane that is being shipped, if it is
fn flight_of(r: &Value, key: &str) -> Option<Flight> {
    match read::flight(r, key) {
        Ok(InFlight::Item(f)) => Some(f),
        _ => None,
    }
}

/// A runner that could not be read: one line in its row
fn unknown(what: &str, why: &str) -> Vec<String> {
    vec![format!("unknown {what}: {why}")]
}

/// Build: the feature runner, with the tests its builds failed, what shipped past a flaky test and the watchdog
fn build(r: &Value, ex: &Extra, by_you: bool) -> Vec<String> {
    let runner = match read::runner(r, "queue") {
        Ok(runner) => runner,
        Err(why) => return unknown("the feature runner", &why.to_string()),
    };
    let queue = read::queue(r, "queue");
    let now = doing(runner.building.as_ref(), expected(&queue.rows), flight_of(r, "queue").as_ref(), ex.waiting_for("queue"));
    let state = if !runner.running {
        if runner.stopped.is_some() { "stopped" } else { "off" }
    } else if runner.state == State::Restarting {
        "restarting"
    } else if runner.state == State::Stopping {
        "stopping"
    } else if runner.paused.is_some() {
        "paused"
    } else if !now.is_empty() {
        "building"
    } else {
        "waiting"
    };
    let dog = read::watchdog(r);
    let mut more = vec![];
    if let Some(said) = runner.stopped.as_ref().map(|s| &s.said).filter(|s| !s.is_empty()) {
        more.push(format!("its session's last words: {said}"));
    }
    if !runner.running && runner.stopped.is_none() && !by_you && !ex.last.is_empty() {
        more.push(format!("last line: {}", ex.last));
    }
    more.extend(ex.failing.iter().map(|(test, error)| format!("failed: {test}: {error}")));
    more.extend(ex.settled.iter().filter(|l| !l.contains("parked")).cloned()); // a parked one is under Needs your answer
    more.extend(not_applied(ex, ""));
    more.extend(ex.watchdog_since.iter().map(|l| format!("watchdog: {l}")));
    match &dog.running {
        Ok(false) if !by_you => more.push("watchdog: not running (start it with prw-dev run start)".into()),
        Err(why) => more.push(format!("unknown watchdog: {why}")),
        _ => {}
    }
    let idle = format!("{}{}", if queue.rows.is_empty() { "waiting for an item" } else { "between items" }, if ex.last.is_empty() { String::new() } else { format!(" · last: {}", ex.last) });
    lane(Lane { state, stopped: runner.stopped.as_ref(), paused: runner.paused.as_ref(), doing: now, count: queue.rows.len(), inbox: ex.inbox_of("queue"), idle: Some(idle), more }, by_you)
}

/// Tools: the tools runner and its item in flight at its stage, with its builder's note
fn tools(r: &Value, ex: &Extra, by_you: bool) -> Vec<String> {
    let runner = match read::runner(r, "tools") {
        Ok(runner) => runner,
        Err(why) => return unknown("the tools runner", &why.to_string()),
    };
    let mut now = vec![];
    let mut more = vec![];
    match &ex.tools_record {
        Ok(Some(f)) => {
            let stage = match f.stage {
                StageName::Build => "building",
                StageName::Check => "checking: tests and the type check",
                StageName::Merge => "waits to land on main",
                _ => "waits for the clone or the runners' restart",
            };
            now.push(format!("{} · {stage}{}", short(&f.item), if f.note.is_empty() { String::new() } else { format!(" · {}", f.note) }));
        }
        Ok(None) => {}
        Err(why) => more.extend(unknown("the tools item in flight", &why.to_string())),
    }
    let count = read::queue(r, "tools").rows.len();
    lane(Lane { state: state_word(runner.state), stopped: runner.stopped.as_ref(), paused: None, doing: now, count, inbox: 0, idle: None, more }, by_you)
}

/// Bugs: the bug runner; Fixes: the tests runner; Refactor: the Refactor runner, the same with their own words (`inbox`: the lane its
/// inbox files name)
fn bugs(r: &Value, ex: &Extra, key: &str, noun: &str, by_you: bool) -> Vec<String> {
    let runner: Runner = match read::runner(r, key) {
        Ok(runner) => runner,
        Err(why) => return unknown(&format!("the {noun} runner"), &why.to_string()),
    };
    let queue = read::queue(r, key);
    let now = doing(runner.building.as_ref(), expected(&queue.rows), flight_of(r, key).as_ref(), ex.waiting_for(key));
    let article = if noun.starts_with(|c: char| "AEIOUaeiou".contains(c)) { "an" } else { "a" };
    let idle = format!("waiting for {article} {noun} (it looks at main every 5 min)");
    let lane_key = if key == "queue" { "" } else { key };
    lane(
        Lane { state: state_word(runner.state), stopped: runner.stopped.as_ref(), paused: runner.paused.as_ref(), doing: now, count: queue.rows.len(), inbox: ex.inbox_of(key), idle: Some(idle), more: not_applied(ex, lane_key) },
        by_you,
    )
}

/// The errors that came back after their fix shipped, in the last 7 days: how many and the newest, "1 came back this week, after
/// v1.156.3: <its item's title>" (the maintainer, 2026-10-12: "not fixing the same thing over and over again")
fn came_back(r: &Value) -> Vec<String> {
    let errors = match read::errors(r) {
        Ok(errors) => errors,
        Err(why) => return unknown("errors", &why.to_string()),
    };
    let n = errors.counts.came_back;
    let last = errors.rows.iter().filter_map(|e| e.outcome.as_ref()).find(|o| matches!(o.kind, Ok(Kind::Back)));
    match (n, last) {
        (0, _) | (_, None) => vec![],
        (n, Some(o)) => {
            let after = if o.fixed_in.is_empty() { "its fix" } else { &o.fixed_in };
            vec![fit(&format!("{n} came back this week, {}after {after}: ", if n > 1 { "the last " } else { "" }), &o.text, "", ROOM)]
        }
    }
}

/// A row: its label in the label column, its other lines under its first, each cut to the line
fn row(label: &str, lines: Vec<String>) -> Vec<String> {
    lines.into_iter().enumerate().map(|(i, l)| cut(&format!("  {:<LABEL$}{l}", if i == 0 { label } else { "" }), LINE)).collect()
}

/// The rows with something to say, in their order, as lines
pub fn running(r: &Value, ex: &Extra) -> Vec<String> {
    let holds = read::holds(r);
    let by_you = holds.stop.is_some();
    let tests = match read::tests_job(r) {
        Ok(job) => tests_words(&job),
        Err(why) => unknown("tests job", &why.to_string()),
    };
    let mut paused = holds.pause.as_ref().map_or(vec![], pause);
    paused.extend(own_pauses(&holds));
    [
        row("Stop", holds.stop.as_ref().map_or(vec![], stop_words)),
        row("Paused", paused),
        row("Build", build(r, ex, by_you)),
        row("Tests", tests),
        row("Tools", tools(r, ex, by_you)),
        row("Bugs", bugs(r, ex, "bugs", "bug", by_you)),
        row("Fixes", bugs(r, ex, "testfix", "test", by_you)),
        row("Refactor", bugs(r, ex, "refactor", "Refactor item", by_you)),
        row("Errors", came_back(r)),
    ]
    .concat()
}
