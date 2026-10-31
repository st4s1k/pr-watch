// A lane's Queue part under its In flight: the rows reader/queue.rs made, in the order the runner picks them, each with its
// place (or "after <item>" while it waits for one), title, size and kind, and when opened what it waits for, what its build
// is expected to cost and take, how long it has built, and its text. An item file the read could not use is a red line
// under the rows and a "not read" fact in the head. As the terminal board's Lane.tsx.
use crate::after::{by_needs, place};
use crate::cards::{part, Head};
use crate::icons::Icon;
use crate::lane::{text_line, unread_lines};
use crate::lanecmd::{pause_at, queue_command};
use crate::links::{file, named};
use crate::parts::fact;
use crate::read::{goes_on, Lane};
use crate::reader::items::{Kind, Size};
use crate::reader::queue::QueueRow;
use crate::tables::{col, table, Cell, Col, PauseMark, Row, Table};
use crate::theme::Tone;
use crate::Board;
use eframe::egui::Ui;

const QUEUE: [Col; 4] = [
    col("#", Cell::Number),
    col("Title", Cell::Title),
    col("Size", Cell::Pill),
    col("Kind", Cell::Quiet),
];

/// What an open queue row says under its whole title: what it waits for, what its build is expected to take and cost, how
/// long it has built, then where its text is
fn queued(x: &QueueRow) -> Vec<String> {
    let mut more = vec![];
    if let Some(first) = x.waits.chars().next() {
        more.push(first.to_uppercase().chain(x.waits.chars().skip(1)).collect()); // "waits for <title>.", from the reader
    }
    more.push(x.takes());
    if let (true, Some(ran)) = (x.building, x.ran) {
        more.push(format!("Building for {ran}\u{a0}min so far."));
    }
    more.extend(text_line(&x.md));
    more
}

pub fn queue(ui: &mut Ui, b: &mut Board, l: &Lane) {
    let key = format!("{} QUEUE", l.title);
    let next = by_needs(l.queue.rows.iter().collect());
    let building = next.iter().filter(|x| x.building).count();
    let mut facts = vec![fact(l.queue.rows.len(), "waiting", Tone::Plain)];
    if building > 0 {
        facts.insert(0, fact(building, "building", Tone::Good));
    }
    if !l.queue.bad.is_empty() {
        facts.push(fact(l.queue.bad.len(), "not read", Tone::Bad));
    }
    let (on, yours) = (goes_on(l), pause_at(l, &b.read, &next));
    let rows = next
        .iter()
        .enumerate()
        .map(|(i, x)| Row {
            cells: vec![place(x, &next), x.title.clone(), x.size.map_or("", Size::word).into(), x.kind.map_or("", Kind::word).into()],
            title: x.title.clone(),
            building: x.building,
            vip: x.vip,
            under: String::new(),
            more: queued(x),
            md: x.md.clone(),
            link: named("Its spec", file(&x.spec)),
            goes_on: on.clone(),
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
            unread_lines(ui, &l.queue.bad);
        },
    );
}
