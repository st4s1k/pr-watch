// The lanes under the Queues title, each a card under its header (Features, Bugs, Tests, Tools, Rust: its state as a
// pill, its counts as facts): In flight (flight.rs), then its Queue, Done and Parked tables; an empty Done or Parked
// is not drawn. As the terminal board's LaneGroup.tsx, Lane.tsx, Done.tsx and Parked.tsx.
use crate::after::{by_needs, place};
use crate::cards::{line, part, rule, section, Head};
use crate::controls::{action, Kind};
use crate::run::Then;
use crate::lanecmd::{mark_seen, pause_at, queue_command, suite_log, tests_job, unpark_command};
use crate::later::later;
use crate::flight::flight;
use crate::icons::Icon;
use crate::lanehead::lane_head;
use crate::parts::{fact, Fact};
use crate::read::{count, goes_on, lanes, list, num, text, Lane};
use crate::links::{file, named};
use crate::tables::{col, nothing, table, Cell, Col, PauseMark, Row, Table};
use crate::theme::{Tone, RED};
use crate::tree::LANE_GAP;
use crate::Board;
use eframe::egui::{Label, RichText, Ui};
use serde_json::Value;

pub fn all(ui: &mut Ui, b: &mut Board) {
    line(ui);
    rule(ui, "Queues");
    let r = b.read.clone();
    for (i, l) in lanes(&r).iter().enumerate() {
        if i > 0 {
            ui.add_space(LANE_GAP);
        }
        lane(ui, b, l, i == 0); // the first lane comes right under the title: no line between them
    }
}

fn lane(ui: &mut Ui, b: &mut Board, l: &Lane, first: bool) {
    section(
        ui,
        b,
        first,
        lane_head(l),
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
    let mut more = vec![];
    if let Some(first) = text(x, "waits").chars().next() {
        let waits = text(x, "waits"); // "waits for <title>.", from the reader (needwait.ts)
        more.push(first.to_uppercase().chain(waits.chars().skip(1)).collect());
    }
    more.push(format!(
        "Its build takes about {}\u{a0}min and {share} of the 5-hour window.",
        count(x, "minutes")
    ));
    if x["building"].as_bool() == Some(true) {
        more.push(format!("Building for {}\u{a0}min so far.", count(x, "ran")));
    }
    more.extend(text_line(text(x, "md")));
    more
}

/// A row's last line: where the item's text is, unless the read brings it as Markdown (`md`)
pub fn text_line(md: &str) -> Vec<String> {
    if md.is_empty() {
        vec![ITEM_TEXT.into()]
    } else {
        vec![]
    }
}

fn queue(ui: &mut Ui, b: &mut Board, l: &Lane) {
    let key = format!("{} QUEUE", l.title);
    let next = by_needs(list(&l.queue["next"]).iter().collect());
    let building = next
        .iter()
        .filter(|x| x["building"].as_bool() == Some(true))
        .count();
    let n = count(l.queue, "count");
    let mut facts = vec![fact(n, "waiting", Tone::Plain)];
    if building > 0 {
        facts.insert(0, fact(building, "building", Tone::Good));
    }
    let (on, yours) = (goes_on(l), pause_at(l, &b.read, &next));
    let rows = next
        .iter()
        .enumerate()
        .map(|(i, x)| Row {
            cells: vec![
                place(x, &next),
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
            goes_on: on.to_string(),
            pause: if yours == Some(i) {
                PauseMark::Yours
            } else if i == building && !on.is_empty() {
                PauseMark::Builds
            } else {
                PauseMark::None
            },
        })
        .collect();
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
                actions: &[],
                menu: &[(Icon::Park, "Park"), (Icon::Vip, "VIP"), (Icon::Pause, "Pause here")],
                act: &|what, row| queue_command(l.key, what, row),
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
    let key = format!("{} DONE", l.title);
    let all = match &l.done {
        Ok(all) if all.is_empty() => return,
        Ok(all) => all,
        Err(why) => return unread_done(ui, b, &key, why),
    };
    let rows = all
        .iter()
        .map(|x| Row {
            cells: vec![x.day.clone(), x.title.clone(), x.sonar.clone(), x.sha.clone()],
            title: x.title.clone(),
            building: false,
            vip: false,
            pause: PauseMark::None,
            goes_on: String::new(),
            under: String::new(),
            more: if x.md.is_empty() { vec![NO_TEXT.into()] } else { vec![] },
            md: x.md.clone(),
            link: None,
        })
        .collect();
    let head = Head::new(&key, "Done").facts(vec![fact(all.len(), "since you last marked", Tone::Good)]);
    let owner = l.name.to_lowercase();
    part(
        ui,
        b,
        false,
        head,
        |ui, b| {
            // its command is made on the press: it asks the clock
            if action(ui, b, Icon::AllSeen, "Mark all seen", &owner, Kind::Plain, vec![]) {
                let command = mark_seen(l);
                b.run("Mark all seen", command, Then::Nothing);
            }
        },
        |ui, b| {
            let t = Table {
                key: &key,
                columns: &DONE,
                actions: &[],
                menu: &[],
                act: &nothing,
                first: 4,
            };
            table(ui, b, t, rows);
        },
    );
}

/// A Done that could not be read: its reason in red where the rows would be, and no Mark all seen (honest state)
fn unread_done(ui: &mut Ui, b: &mut Board, key: &str, why: &str) {
    let head = Head::new(key, "Done").facts(vec![fact("not read", "", Tone::Bad)]);
    part(ui, b, false, head, |_, _| {}, |ui, _| unread_lines(ui, &[why.to_string()]));
}

const PARKED: [Col; 3] = [
    col("When", Cell::Time),
    col("Title", Cell::Title),
    col("Waits for", Cell::Quiet),
];

/// The item files a card could not read: each reason in red under its rows, and a "not read" fact in its head
pub fn unread_lines(ui: &mut Ui, bad: &[String]) {
    for why in bad {
        ui.add(Label::new(RichText::new(why).color(RED)).wrap());
    }
}

/// The facts of a Parked or Later head: its count, and the files not read when there are some
pub fn count_facts(rows: usize, bad: usize, tone: Tone) -> Vec<Fact> {
    let mut facts = vec![fact(rows, "", tone)];
    if bad > 0 {
        facts.push(fact(bad, "not read", Tone::Bad));
    }
    facts
}

fn parked(ui: &mut Ui, b: &mut Board, l: &Lane) {
    let (all, bad) = (&l.parked.rows, &l.parked.bad);
    if all.is_empty() && bad.is_empty() {
        return;
    }
    let key = format!("{} PARKED", l.title);
    let rows = all
        .iter()
        .map(|x| Row {
            cells: vec![x.day.clone(), x.title.clone(), x.why.clone()],
            title: x.title.clone(),
            building: false,
            vip: false,
            pause: PauseMark::None,
            goes_on: String::new(),
            under: String::new(),
            more: [vec![x.why.clone()], text_line(&x.md)].concat(),
            md: x.md.clone(),
            link: None,
        })
        .collect();
    let head = Head::new(&key, "Parked").facts(count_facts(all.len(), bad.len(), Tone::Warn));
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
                menu: &[],
                act: &|_, row| unpark_command(l, row),
                first: 4,
            };
            if !all.is_empty() {
                table(ui, b, t, rows);
            }
            unread_lines(ui, bad);
        },
    );
}

