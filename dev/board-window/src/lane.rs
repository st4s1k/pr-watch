// The lanes under the Queues title, each a card under its header (Features, Bugs, Tests, Tools, Rust: its state as a
// pill, its counts as facts): In flight (flight.rs), then its Queue, Done and Parked tables; an empty Done or Parked
// is not drawn. As the terminal board's LaneGroup.tsx, Lane.tsx, Done.tsx and Parked.tsx.
use crate::cards::{line, part, rule, section, Head};
use crate::controls::{action, Kind};
use crate::run::Then;
use crate::lanecmd::{mark_seen, pause_rule, queue_command, suite_log, tests_job, unpark_command};
use crate::later::later;
use crate::flight::flight;
use crate::icons::Icon;
use crate::parts::fact;
use crate::read::{count, goes_on, lanes, list, num, text, Lane};
use crate::links::{file, named};
use crate::tables::{col, nothing, table, Cell, Col, Row, Rule, Table};
use crate::theme::Tone;
use crate::Board;
use eframe::egui::Ui;
use serde_json::Value;

pub fn all(ui: &mut Ui, b: &mut Board) {
    line(ui);
    rule(ui, "Queues");
    let r = b.read.clone();
    for (i, l) in lanes(&r).iter().enumerate() {
        lane(ui, b, l, i == 0); // the first lane comes right under the title: no line between them
    }
}

fn lane(ui: &mut Ui, b: &mut Board, l: &Lane, first: bool) {
    let (words, tone, busy) = state(l);
    let n = count(l.queue, "count");
    let head = Head::new(l.title, l.name)
        .pill(words, tone, busy)
        .facts(vec![
            fact(n, "waiting", Tone::Plain),
            fact(
                l.done.len(),
                "done",
                if l.done.is_empty() {
                    Tone::Plain
                } else {
                    Tone::Good
                },
            ),
            fact(
                l.parked.len(),
                "parked",
                if l.parked.is_empty() {
                    Tone::Plain
                } else {
                    Tone::Warn
                },
            ),
        ]);
    section(
        ui,
        b,
        first,
        head,
        |ui, b| {
            if l.key == "testfix" {
                tests_job(ui, b);
            }
        },
        |ui, b| {
            ui.add_space(6.0); // a little air under the title row
            flight(ui, b, l);
            if l.key == "testfix" {
                suite_log(ui, b);
            }
            queue(ui, b, l);
            done(ui, b, l);
            parked(ui, b, l);
            later(ui, b, l);
        },
    );
}

/// The header's state: building (and since when), what it waits for, or idle; and whether it builds
fn state(l: &Lane) -> (String, Tone, bool) {
    let since = text(l.flight, "since");
    if !since.is_empty() {
        return (format!("Building since {since}"), Tone::Good, true);
    }
    if !l.flight.is_null() || text(l.runner, "state") == "building" {
        return ("Building".into(), Tone::Good, true);
    }
    // no count after "Waits for Bugs": the runner's own count (36 in the saved read) is older than the Bugs lane's (24)
    match count(l.runner, "bugs_wait") {
        0 if !goes_on(l).is_empty() => ("Waits for room".into(), Tone::Plain, false),
        0 => ("Idle".into(), Tone::Plain, false),
        _ => ("Waits for Bugs".into(), Tone::Plain, false),
    }
}

const QUEUE: [Col; 4] = [
    col("#", Cell::Number),
    col("Title", Cell::Title),
    col("Size", Cell::Pill),
    col("Kind", Cell::Quiet),
];

/// What a Done row says when its item's file is gone (`md` empty)
const NO_TEXT: &str = "No text kept for this item.";

/// What an open item's row says last when the read has no text for it (`md`)
const ITEM_TEXT: &str = "Its text is in the item's file in dev/queue.";

/// What an open queue row says under its whole title: what its build is expected to take, how long it has built
fn queued(x: &Value) -> Vec<String> {
    let pct = num(x, "window_pct");
    let share = if pct < 0.1 {
        "under 0.1\u{a0}%".to_string()
    } else {
        format!("about {pct:.1}\u{a0}%")
    };
    let mut more = vec![format!(
        "Its build takes about {}\u{a0}min and {share} of the 5-hour window.",
        count(x, "minutes")
    )];
    if x["building"].as_bool() == Some(true) {
        more.push(format!("Building for {}\u{a0}min so far.", count(x, "ran")));
    }
    more.extend(text_line(x));
    more
}

/// A row's last line: where the item's text is, unless the read brings it as Markdown (`md`)
pub fn text_line(x: &Value) -> Vec<String> {
    if text(x, "md").is_empty() {
        vec![ITEM_TEXT.into()]
    } else {
        vec![]
    }
}

fn queue(ui: &mut Ui, b: &mut Board, l: &Lane) {
    let key = format!("{} QUEUE", l.title);
    let next = list(&l.queue["next"]);
    let building = next
        .iter()
        .filter(|x| x["building"].as_bool() == Some(true))
        .count();
    let n = count(l.queue, "count");
    let mut facts = vec![fact(n, "waiting", Tone::Plain)];
    if building > 0 {
        facts.insert(0, fact(building, "building", Tone::Good));
    }
    let on = goes_on(l);
    let rows = next
        .iter()
        .map(|x| Row {
            cells: vec![
                if x["building"].as_bool() == Some(true) {
                    String::new()
                } else {
                    count(x, "n").to_string()
                },
                text(x, "title").into(),
                text(x, "size").into(),
                text(x, "kind").into(),
            ],
            title: text(x, "title").into(),
            building: x["building"].as_bool() == Some(true),
            vip: x["vip"].as_bool() == Some(true),
            under: String::new(),
            more: queued(x),
            md: text(x, "md").into(),
            link: named("Its spec", file(text(x, "spec"))),
        })
        .collect();
    let mut rules = vec![];
    if !on.is_empty() {
        rules.push(Rule { at: building, words: "Builds pause here".into(), remove: vec![] });
    }
    rules.extend(pause_rule(l, &b.read));
    part(
        ui,
        b,
        false,
        Head::new(&key, "Queue").facts(facts),
        |_, _| {},
        |ui, b| {
            let t = Table {
                key: &key,
                columns: &QUEUE,
                actions: &[(Icon::Park, "Park"), (Icon::Vip, "VIP"), (Icon::Pause, "Pause here")],
                act: &|what, row| queue_command(l.key, what, row),
                rules,
                first: 4,
            };
            table(ui, b, t, rows);
        },
    );
}

const DONE: [Col; 4] = [
    col("When", Cell::Time),
    col("Title", Cell::Title),
    col("Sonar", Cell::Pill),
    col("Commit", Cell::Hash),
];

fn done(ui: &mut Ui, b: &mut Board, l: &Lane) {
    if l.done.is_empty() {
        return;
    }
    let key = format!("{} DONE", l.title);
    let rows = l
        .done
        .iter()
        .map(|x| Row {
            cells: vec![
                text(x, "day").into(),
                text(x, "title").into(),
                text(x, "sonar").into(),
                text(x, "sha").into(),
            ],
            title: text(x, "title").into(),
            building: false,
            vip: false,
            under: String::new(),
            more: if text(x, "md").is_empty() { vec![NO_TEXT.into()] } else { vec![] },
            md: text(x, "md").into(),
            link: None,
        })
        .collect();
    let head = Head::new(&key, "Done").facts(vec![fact(
        l.done.len(),
        "since you last marked",
        Tone::Good,
    )]);
    let owner = l.name.to_lowercase();
    part(
        ui,
        b,
        false,
        head,
        |ui, b| {
            // its command is made on the press: it asks the clock
            if action(ui, b, Icon::AllSeen, "Mark all seen", &owner, Kind::Plain, vec![]) {
                let command = mark_seen(l, &b.read);
                b.run("Mark all seen", command, Then::Nothing);
            }
        },
        |ui, b| {
            let t = Table {
                key: &key,
                columns: &DONE,
                actions: &[],
                act: &nothing,
                rules: vec![],
                first: 4,
            };
            table(ui, b, t, rows);
        },
    );
}

const PARKED: [Col; 3] = [
    col("When", Cell::Time),
    col("Title", Cell::Title),
    col("Waits for", Cell::Quiet),
];

fn parked(ui: &mut Ui, b: &mut Board, l: &Lane) {
    if l.parked.is_empty() {
        return;
    }
    let key = format!("{} PARKED", l.title);
    let rows = l
        .parked
        .iter()
        .map(|x| Row {
            cells: vec![
                text(x, "day").into(),
                text(x, "title").into(),
                text(x, "why").into(),
            ],
            title: text(x, "title").into(),
            building: false,
            vip: false,
            under: String::new(),
            more: [vec![text(x, "why").into()], text_line(x)].concat(),
            md: text(x, "md").into(),
            link: None,
        })
        .collect();
    let head = Head::new(&key, "Parked").facts(vec![fact(l.parked.len(), "", Tone::Warn)]);
    part(
        ui,
        b,
        false,
        head,
        |_, _| {},
        |ui, b| {
            let t = Table {
                key: &key,
                columns: &PARKED,
                actions: &[(Icon::Unpark, "Unpark")],
                act: &|_, row| unpark_command(l, row),
                rules: vec![],
                first: 4,
            };
            table(ui, b, t, rows);
        },
    );
}

