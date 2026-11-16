// A lane's Queue part under its In flight: the rows reader/queue.rs made, in the order the runner picks them (the item
// that builds is under In flight, not here), each with its place 1 to N, title (and "after <item>" in grey while it
// waits for one), size and kind (every kind shows), and when opened what it waits for, what its build
// is expected to cost and take, how long it has built, and its text. An item file the read could not use is a red line
// under the rows and a "not read" fact in the head. As the terminal board's Lane.tsx.
use crate::cards::{part, Head};
use crate::icons::Icon;
use crate::lane::Lanes;
use crate::lanecmd::LaneCmd;
use crate::links::Links;
use crate::parts::{fact, Fact};
use crate::read::{gate_wait, goes_on, holds, Lane};
use crate::reader::items::{Kind, Size};
use crate::reader::queue::QueueRow;
use crate::tables::{col, table, Cell, Col, PauseMark, Row, Table};
use crate::theme::Tone;
use crate::Board;
use eframe::egui::Ui;

const QUEUE: [Col; 5] = [
    col("#", Cell::Number),
    col("Name", Cell::Name),
    col("Title", Cell::Title),
    col("Size", Cell::Pill),
    col("Kind", Cell::Quiet),
];

/// A lane's Queue part
pub struct QueueCard;

impl QueueCard {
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
        more.extend(Lanes::text_line(&x.md));
        more
    }

    /// A kind's word, whatever the kind (the maintainer, 2026-11-04: Kind must show for every kind)
    fn kind(k: Option<Kind>) -> String {
        k.map_or(String::new(), |k| k.word().into())
    }

    pub fn show(ui: &mut Ui, b: &mut Board, l: &Lane) {
        let key = format!("{} QUEUE", l.title);
        let next = QueueRow::by_needs(l.queue.rows.iter().filter(|x| !x.building).collect());
        let mut facts = vec![fact(next.len(), "waiting", Tone::Plain)];
        let vips = next.iter().filter(|x| x.vip).count();
        if vips > 0 {
            facts.push(Fact { lit: true, ..fact(vips, "VIP", Tone::Vip) }); // the word in violet too, like done and parked (the maintainer, 2026-11-08)
        }
        if !l.queue.bad.is_empty() {
            facts.push(fact(l.queue.bad.len(), "not read", Tone::Bad));
        }
        let (on, yours) = (goes_on(l), LaneCmd::pause_at(l, &b.read, &next));
        let wait = gate_wait(l).unwrap_or_default();
        // the next release leaves out the first row that was not queued at the last one (the `freeze` list of the Bugs and Refactor queues)
        let ids: Vec<&str> = next.iter().map(|x| x.id.as_str()).collect();
        let left_out = holds(&b.read).left_out(l.key, &ids);
        let first = next.iter().position(|x| !x.vip); // the row that waits at the gate: VIP rows build past it
        let rows = next
            .iter()
            .enumerate()
            .map(|(i, x)| {
                let builds = Some(i) == first && yours != Some(i) && !on.is_empty(); // the row that carries the Builds mark
                let gate = if builds { format!("waits for the usage gate, {wait}") } else { String::new() };
                let count = x.parts.as_ref().map_or(String::new(), |p| p.words().0); // "Part 3 of 6 next", "4 parts"
                let note = [count, x.after_note(&next), gate].into_iter().filter(|n| !n.is_empty()).collect::<Vec<_>>().join(" · ");
                Row {
                    cells: vec![(i + 1).to_string(), x.id.clone(), x.title.clone(), x.size.map_or("", Size::word).into(), Self::kind(x.kind.clone())],
                    title: x.title.clone(),
                    name: x.id.clone(),
                    after: x.after_need(&next),
                    note,
                    building: x.building,
                    vip: x.vip,
                    lifter: x.lifted_by.clone(),
                    under: String::new(),
                    more: Self::queued(x),
                    md: x.md.clone(),
                    parts: x.parts.clone(),
                    link: Links::named("Its spec", Links::file(&x.spec)),
                    goes_on: on.clone(),
                    pause: if yours == Some(i) {
                        PauseMark::Yours
                    } else if builds {
                        PauseMark::Builds
                    } else {
                        PauseMark::None
                    },
                    release: left_out == Some(i),
                    ..Row::default()
                }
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
                    act: &|what, row| LaneCmd::queue_command(l.key, what, row),
                    first: 4,
                };
                table(ui, b, t, rows);
                Lanes::unread_lines(ui, &l.queue.bad);
            },
        );
    }
}
