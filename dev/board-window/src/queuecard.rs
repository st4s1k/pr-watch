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
use crate::read::{gate_wait, holds, Lane};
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
        for path in &x.picture {
            more.push(format!("Missing: {path}.")); // the words of the wait are the first line, from the reader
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

    /// The row that waits at the gate: the first non-VIP row that waits for no picture
    pub(crate) fn gate_row(next: &[&QueueRow]) -> Option<usize> {
        next.iter().position(|x| !x.vip && x.picture.is_empty())
    }

    /// The row actions of a lane's Queue table: Yes when a row has a drawn picture, none otherwise so no room is kept
    pub(crate) fn actions(rows: &[QueueRow]) -> &'static [(Icon, &'static str)] {
        if rows.iter().any(|x| x.drawn) { &[(Icon::Check, "Yes")] } else { &[] }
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
        let (wait, yours) = (gate_wait(l), LaneCmd::pause_at(l, &b.read, &next));
        // the next release leaves out the first row that was not queued at the last one (the `freeze` list of the Bugs and Refactor queues)
        let ids: Vec<&str> = next.iter().map(|x| x.id.as_str()).collect();
        let left_out = holds(&b.read).left_out(l.key, &ids);
        let first = Self::gate_row(&next); // the row that waits at the gate: VIP and picture-waiting rows do not
        let home = std::env::var("HOME").unwrap_or_default();
        let rows = next
            .iter()
            .enumerate()
            .map(|(i, x)| {
                let builds = Some(i) == first && yours != Some(i) && wait.is_some(); // the row that carries the Builds mark
                let gate = if builds { wait.clone().unwrap_or_default() } else { String::new() };
                let count = x.parts.as_ref().map_or(String::new(), |p| p.words(false).0); // "Part 3 of 6 next", "4 parts"
                let note = [count, x.picture_words().to_string(), x.after_note(&next), gate].into_iter().filter(|n| !n.is_empty()).collect::<Vec<_>>().join(" · ");
                let link = if x.drawn {
                    x.picture.first().and_then(|p| {
                        let full = p.strip_prefix("~/").map_or_else(|| p.clone(), |r| format!("{home}/{r}"));
                        Links::named(p, Links::file(&full))
                    })
                } else {
                    Links::named("Its spec", Links::file(&x.spec))
                };
                Row {
                    cells: vec![(i + 1).to_string(), x.id.clone(), x.title.clone(), x.size.map_or("", Size::word).into(), Self::kind(x.kind.clone())],
                    title: x.title.clone(),
                    name: x.id.clone(),
                    after: x.after_need(&next),
                    note,
                    warn: !x.picture.is_empty(),
                    building: x.building,
                    vip: x.vip,
                    lifter: x.lifted_by.clone(),
                    under: String::new(),
                    more: Self::queued(x),
                    md: x.md.clone(),
                    parts: x.parts.clone(),
                    link,
                    hold: wait.clone().unwrap_or_default(),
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
                    actions: Self::actions(&l.queue.rows),
                    menu: &[(Icon::Park, "Park"), (Icon::Vip, "VIP"), (Icon::Pause, "Pause here")],
                    act: &|what, row| {
                        let drawn = l.queue.rows.iter().any(|x| x.id == row.name && x.drawn);
                        LaneCmd::queue_command(l.key, what, row, drawn)
                    },
                    first: 4,
                };
                table(ui, b, t, rows);
                Lanes::unread_lines(ui, &l.queue.bad);
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_builds_mark_skips_a_row_that_needs_a_picture() {
        let held = QueueRow { id: "a".into(), picture: vec!["~/.pr-watch-dev/mockups/a.png".into()], ..QueueRow::default() };
        let plain = QueueRow { id: "b".into(), ..QueueRow::default() };
        assert_eq!(QueueCard::gate_row(&[&held, &plain]), Some(1));
    }

    #[test]
    fn yes_is_an_action_only_when_a_row_is_drawn() {
        let plain = QueueRow { id: "a".into(), ..QueueRow::default() };
        let held = QueueRow { id: "b".into(), picture: vec!["~/.pr-watch-dev/mockups/b.png".into()], ..QueueRow::default() };
        let drawn = QueueRow { id: "c".into(), picture: vec!["~/.pr-watch-dev/mockups/c.png".into()], drawn: true, ..QueueRow::default() };
        assert!(QueueCard::actions(&[plain.clone(), held]).is_empty());
        assert_eq!(QueueCard::actions(&[plain, drawn]).len(), 1);
    }
}
