// The lanes under the Lanes title, each a card under its header (Features, Bugs, Tests, Tools, Refactor: its state as a
// pill, its counts as facts): In flight (flight.rs), then its Done, Queue, Parked and Later tables (the maintainer, 2026-11-08: "done section
// should be above the queue section"); an empty Done or Parked
// is not drawn. As the terminal board's LaneGroup.tsx, Lane.tsx, Done.tsx and Parked.tsx.
use crate::cards::{part, section, Column, Head};
use crate::checklog::Open;
use crate::controls::{Controls, Kind};
use crate::flight::FlightPart;
use crate::icons::Icon;
use crate::lanecmd::LaneCmd;
use crate::lanehead::LaneHead;
use crate::later::LaterPart;
use crate::parts::{fact, Fact};
use crate::queuecard::QueueCard;
use crate::read::{builders, lanes, usage, Lane};
use crate::reader::flight::InFlight;
use crate::run::Then;
use crate::sessionview::View;
use crate::tables::{col, nothing, table, Cell, Col, Row, Table};
use crate::testruns::TestRuns;
use crate::theme::{Tone, RED};
use crate::topicscard::TopicsCard;
use crate::Board;
use eframe::egui::{Label, RichText, Ui};

/// More air over a lane's line, so a lane is told from a part by its gap as well as its step in
const LANE_GAP: f32 = 10.0;

/// What a Done row says when its item's file is gone (`md` empty)
const NO_TEXT: &str = "No text kept for this item.";

/// What an open item's row says last when the read has no text for it (`md`)
const ITEM_TEXT: &str = "Its text is in the item's file in ~/.pr-watch-dev/queue.";

const DONE: [Col; 5] = [
    col("When", Cell::Time),
    col("Title", Cell::Title),
    col("Size", Cell::Size),
    col("Sonar", Cell::Pill),
    col("Commit", Cell::Hash),
];

const PARKED: [Col; 4] = [
    col("When", Cell::Time),
    col("Name", Cell::Name),
    col("Title", Cell::Title),
    col("Waits for", Cell::Quiet),
];

/// The lanes under the Lanes title, and what their parts share
pub struct Lanes;

impl Lanes {
    pub fn show(ui: &mut Ui, b: &mut Board) {
        let r = b.read.clone();
        let unit = usage(&r).week_unit; // the week's unit once for the five lanes
                                        // one fold for the whole group, open at first and kept like the others; each lane keeps its own inside it
        section(
            ui,
            b,
            false,
            Head::new("QUEUES", "Lanes")
                .facts(LaneHead::totals(&lanes(&r)))
                .column(Column::Half),
            |_, _| {},
            |ui, b| {
                for (i, l) in lanes(&r).iter().enumerate() {
                    if i > 0 {
                        ui.add_space(LANE_GAP);
                    }
                    Self::lane(ui, b, l, i == 0, unit); // the first lane comes right under the title: no line between them
                }
            },
        );
        TopicsCard::show(ui, b); // a sibling of Lanes, not inside it
    }

    fn lane(ui: &mut Ui, b: &mut Board, l: &Lane, first: bool, unit: Option<f64>) {
        section(
            ui,
            b,
            first,
            LaneHead::of(l, &b.read),
            |ui, b| LaneCmd::builder_buttons(ui, b, l),
            |ui, b| {
                ui.add_space(6.0); // a little air under the title row
                FlightPart::show(ui, b, l, unit);
                View::under(ui, b, l.key);
                Open::under(ui, b, l.key);
                for each in builders(&b.read, l.key, l.title, l.name) {
                    // a builder shows while it runs or builds; off, nothing is drawn
                    if each.runner.as_ref().is_ok_and(|r| r.running)
                        || matches!(each.flight, Ok(InFlight::Item(_)))
                    {
                        FlightPart::show(ui, b, &each, unit);
                    }
                    View::under(ui, b, each.key);
                    Open::under(ui, b, each.key);
                }
                if l.key == "testfix" {
                    TestRuns::show(ui, b);
                    LaneCmd::suite_log(ui, b);
                }
                Self::done(ui, b, l);
                QueueCard::show(ui, b, l);
                Self::parked(ui, b, l);
                LaterPart::show(ui, b, l);
            },
        );
    }

    /// A row's last line: where the item's text is, unless the read brings it as Markdown (`md`)
    pub fn text_line(md: &str) -> Vec<String> {
        if md.is_empty() {
            vec![ITEM_TEXT.into()]
        } else {
            vec![]
        }
    }

    fn done(ui: &mut Ui, b: &mut Board, l: &Lane) {
        let key = format!("{} DONE", l.title);
        let all = match &l.done {
            Ok(all) if all.is_empty() => return,
            Ok(all) => all,
            Err(why) => return Self::unread_done(ui, b, &key, why),
        };
        let rows = all
            .iter()
            .map(|x| Row {
                cells: vec![
                    x.day.clone(),
                    x.title.clone(),
                    x.size.clone(),
                    x.sonar.clone(),
                    x.sha.clone(),
                ],
                title: x.title.clone(),
                vip: x.vip,
                more: [
                    if x.vip {
                        vec!["Built first as VIP: past the Bugs wait.".to_string()]
                    } else {
                        vec![]
                    },
                    if x.md.is_empty() {
                        vec![NO_TEXT.into()]
                    } else {
                        vec![]
                    },
                ]
                .concat(),
                md: x.md.clone(),
                link: None,
                ..Row::default()
            })
            .collect();
        let head = Head::new(&key, "Done").facts(vec![fact(
            all.len(),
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
                if Controls::action(
                    ui,
                    b,
                    Icon::AllSeen,
                    "Mark all seen",
                    &owner,
                    Kind::Plain,
                    vec![],
                ) {
                    let command = LaneCmd::mark_seen(l);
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
        part(
            ui,
            b,
            false,
            head,
            |_, _| {},
            |ui, _| Self::unread_lines(ui, &[why.to_string()]),
        );
    }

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

    /// A parked item's id: its file's name without the extension
    fn item_name(file: &str) -> String {
        let name = file.rsplit('/').next().unwrap_or_default();
        name.strip_suffix(".json")
            .or_else(|| name.strip_suffix(".md"))
            .unwrap_or(name)
            .to_string()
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
                cells: vec![
                    x.day.clone(),
                    Self::item_name(&x.file),
                    x.title.clone(),
                    x.why.clone(),
                ],
                title: x.title.clone(),
                name: Self::item_name(&x.file),
                more: [vec![x.why.clone()], Self::text_line(&x.md)].concat(),
                md: x.md.clone(),
                link: None,
                ..Row::default()
            })
            .collect();
        let head =
            Head::new(&key, "Parked").facts(Self::count_facts(all.len(), bad.len(), Tone::Warn));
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
                    act: &|_, row| LaneCmd::unpark_command(l, row),
                    first: 4,
                };
                if !all.is_empty() {
                    table(ui, b, t, rows);
                }
                Self::unread_lines(ui, bad);
            },
        );
    }
}
