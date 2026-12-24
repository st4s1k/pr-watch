use crate::cards::{part, section, Column, Head};
use crate::checklog::Open;
use crate::controls::{Controls, Kind};
use crate::costtable::CostTable;
use crate::digscard::DigsCard;
use crate::flight::FlightPart;
use crate::lanecmd::LaneCmd;
use crate::lanehead::LaneHead;
use crate::later::LaterPart;
use crate::nextrelease::NextReleaseStrip;
use crate::parts::{fact, Fact};
use crate::queuecard::QueueCard;
use crate::reader::done::DoneRow;
use crate::reader::estimate::Estimate;
use crate::reader::flight::InFlight;
use crate::reader::parked::ParkedRow;
use crate::run::Then;
use crate::sessionview::View;
use crate::snapshot::Lane;
use crate::tables::{col, inset, nothing, table, Cell, Col, Row, RowCut, Table};
use crate::testruns::TestRuns;
use crate::topicscard::TopicsCard;
use crate::Board;
use eframe::egui::{Label, RichText, Ui};
use prw_ui::icons::Icon;
use prw_ui::theme::{self, Tone};
use std::path::Path;
use std::sync::Arc;

const LANE_GAP: f32 = 10.0;

const NO_TEXT: &str = "No text kept for this item.";

const ITEM_TEXT: &str = "Its text is in the item's file in ~/.pr-watch-dev/queue.";

const DONE: [Col; 7] = [
    col("When", Cell::Time),
    col("Title", Cell::Title),
    col("Size", Cell::Size).minor(),
    col("Model", Cell::Fixed).minor(),
    col("Effort", Cell::Fixed).minor(),
    col("Used", Cell::Cost).minor(),
    col("Commit", Cell::Hash),
];

const PARKED: [Col; 7] = [
    col("When", Cell::Time),
    col("Name", Cell::Name).spare(),
    col("Title", Cell::Title),
    col("Model", Cell::Fixed).minor(),
    col("Effort", Cell::Fixed).minor(),
    col("Est.", Cell::Cost).minor(),
    col("Waits for", Cell::Quiet).spare(),
];

pub struct Lanes;

impl Lanes {
    pub fn body(ui: &mut Ui, b: &mut Board) {
        let snap = Arc::clone(&b.snap);
        let unit = snap.usage.week_unit;
        if NextReleaseStrip::show(ui, b, &snap.next_release) {
            ui.add_space(LANE_GAP);
        }
        CostTable::show(ui, b, &snap.item_costs, &snap.item_history);
        ui.add_space(LANE_GAP);
        for (i, l) in snap.lanes.iter().enumerate() {
            if i > 0 {
                ui.add_space(LANE_GAP);
            }
            Self::lane(ui, b, l, i == 0, unit);
        }
    }

    pub fn show(ui: &mut Ui, b: &mut Board) {
        let snap = Arc::clone(&b.snap);
        section(
            ui,
            b,
            false,
            &Head::new("QUEUES", "Lanes")
                .facts(LaneHead::totals(&snap.lanes, &snap))
                .column(Column::Half),
            |_, _| {},
            Self::body,
        );
        TopicsCard::show(ui, b);
        DigsCard::show(ui, b);
    }

    fn lane(ui: &mut Ui, b: &mut Board, l: &Lane, first: bool, unit: Option<f64>) {
        let head = LaneHead::of(l, &b.snap).actions_width(LaneCmd::worker_buttons_w(ui, b, l));
        let workers: Vec<Lane> = b.snap.workers(l.key).to_vec();
        section(
            ui,
            b,
            first,
            &head,
            |ui, b| LaneCmd::worker_buttons(ui, b, l),
            |ui, b| {
                ui.add_space(theme::SMALL_GAP);
                FlightPart::show(ui, b, l, unit);
                View::under(ui, b, l.key);
                Open::under(ui, b, l.key);
                for each in &workers {
                    if each.runner.as_ref().is_ok_and(|r| r.running)
                        || matches!(each.flight, Ok(InFlight::Item(_)))
                    {
                        FlightPart::show(ui, b, each, unit);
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

    pub fn text_line(md: &str) -> Vec<String> {
        if md.is_empty() {
            vec![ITEM_TEXT.into()]
        } else {
            vec![]
        }
    }

    fn done_row(x: &DoneRow) -> Row {
        let model = x.model.as_deref().unwrap_or("unknown").to_string();
        let effort = x.effort.as_deref().unwrap_or("unknown").to_string();
        let used = x
            .cost
            .as_ref()
            .and_then(|c| {
                if x.cost_is_estimate {
                    c.table_text()
                } else {
                    c.real_text()
                }
            })
            .unwrap_or_else(|| "unknown".to_string());
        let unknown_why = || {
            x.unknown_why
                .clone()
                .unwrap_or_else(|| "No log entry for this build.".to_string())
        };
        let model_hover = x.model.is_none().then(unknown_why);
        let effort_hover = x.effort.is_none().then(unknown_why);
        let used_hover = if used != "unknown" {
            x.cost_hover.clone()
        } else if let Some(c) = &x.cost {
            Some(c.short())
        } else {
            Some(unknown_why())
        };
        let used_quiet = x.cost_is_estimate || used == "unknown";
        Row {
            cells: vec![
                x.day.clone(),
                x.title.clone(),
                x.size.clone(),
                model,
                effort,
                used,
                x.sha.clone(),
            ],
            cell_hovers: vec![
                None,
                None,
                None,
                model_hover,
                effort_hover,
                used_hover,
                None,
            ],
            cell_quiet: vec![
                false,
                false,
                false,
                x.model.is_none(),
                x.effort.is_none(),
                used_quiet,
                false,
            ],
            title: x.title.clone(),
            priority: x.priority,
            more: [
                if x.priority.goes_first() {
                    let level = x.priority.word();
                    vec![format!("Built first as {level}: past the App bugs wait.")]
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
        }
    }

    fn done(ui: &mut Ui, b: &mut Board, l: &Lane) {
        let key = format!("{} DONE", l.title);
        let len = match &l.done {
            Ok(all) if all.is_empty() => return,
            Ok(all) => all.len(),
            Err(why) => return Self::unread_done(ui, b, &key, why),
        };
        let head = Head::new(&key, "Done")
            .facts(vec![fact(len, "since you last marked", Tone::Green)])
            .actions_width(Controls::action_w(ui, "Mark all seen"));
        let owner = l.name.to_lowercase();
        part(
            ui,
            b,
            false,
            &head,
            |ui, b| {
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
                let all = l.done.as_deref().unwrap_or(&[]);
                let rows: Vec<Row> = all.iter().map(Self::done_row).collect();
                let t = Table {
                    key: &key,
                    columns: &DONE,
                    actions: &[],
                    menu: &[],
                    act: &nothing,
                };
                table(ui, b, t, rows);
            },
        );
    }

    fn unread_done(ui: &mut Ui, b: &mut Board, key: &str, why: &str) {
        let head = Head::new(key, "Done").facts(vec![fact("not read", "", Tone::Red)]);
        part(
            ui,
            b,
            false,
            &head,
            |_, _| {},
            |ui, _| Self::unread_lines(ui, &[why.to_string()]),
        );
    }

    pub fn unread_lines(ui: &mut Ui, bad: &[String]) {
        let t = theme::tokens(ui.ctx());
        inset(ui, |ui| {
            for why in bad {
                ui.add(Label::new(RichText::new(why).color(t.red)).wrap());
            }
        });
    }

    pub fn count_facts(rows: usize, bad: usize, tone: Tone) -> Vec<Fact> {
        let mut facts = vec![fact(rows, "", tone)];
        if bad > 0 {
            facts.push(fact(bad, "not read", Tone::Red));
        }
        facts
    }

    pub(crate) fn item_name(file: &str) -> String {
        let name = file.rsplit('/').next().unwrap_or_default();
        name.strip_suffix(".json")
            .or_else(|| name.strip_suffix(".md"))
            .unwrap_or(name)
            .to_string()
    }

    fn parked_row(l: &Lane, x: &ParkedRow, home: &Path) -> Row {
        let name = Self::item_name(&x.file);
        let (discuss, picture_url) = LaneCmd::parked_discuss(x, &name, home);
        let model = x.model.as_deref().unwrap_or("unknown").to_string();
        let effort = x.effort.as_deref().unwrap_or("unknown").to_string();
        let est_text = x
            .estimate
            .as_ref()
            .and_then(Estimate::table_text)
            .unwrap_or_else(|| "unknown".to_string());
        let unknown_why = || {
            x.unknown_why.clone().unwrap_or_else(|| {
                if x.size.is_none() {
                    "No size on this item.".to_string()
                } else {
                    "Build settings were not read.".to_string()
                }
            })
        };
        let model_hover = x.model.is_none().then(unknown_why);
        let effort_hover = x.effort.is_none().then(unknown_why);
        let est_hover = if est_text != "unknown" {
            x.estimate.as_ref().and_then(Estimate::hover)
        } else if let Some(est) = &x.estimate {
            Some(est.short())
        } else {
            Some(unknown_why())
        };
        Row {
            cells: vec![
                x.day.clone(),
                name.clone(),
                x.title.clone(),
                model,
                effort,
                est_text,
                x.why.clone(),
            ],
            cell_hovers: vec![None, None, None, model_hover, effort_hover, est_hover, None],
            cell_quiet: vec![
                false,
                false,
                false,
                x.model.is_none(),
                x.effort.is_none(),
                x.estimate.as_ref().and_then(Estimate::table_text).is_none(),
                false,
            ],
            title: x.title.clone(),
            name,
            more: [vec![x.why.clone()], Self::text_line(&x.md)].concat(),
            md: x.md.clone(),
            link: None,
            discuss,
            picture_url,
            cut: x.cut.as_ref().map(|c| RowCut {
                lane: l.key.to_string(),
                id: c.id.clone(),
                lost: c.lost.clone(),
            }),
            ..Row::default()
        }
    }

    fn parked(ui: &mut Ui, b: &mut Board, l: &Lane) {
        let (all, bad) = (&l.parked.rows, &l.parked.bad);
        if all.is_empty() && bad.is_empty() {
            return;
        }
        let key = format!("{} PARKED", l.title);
        let head =
            Head::new(&key, "Parked").facts(Self::count_facts(all.len(), bad.len(), Tone::Amber));
        part(
            ui,
            b,
            false,
            &head,
            |_, _| {},
            |ui, b| {
                if !all.is_empty() {
                    let home = std::env::var("HOME").unwrap_or_default();
                    let home_path = Path::new(&home);
                    let rows = all
                        .iter()
                        .map(|x| Self::parked_row(l, x, home_path))
                        .collect();
                    let t = Table {
                        key: &key,
                        columns: &PARKED,
                        actions: &[(Icon::Unpark, "Unpark")],
                        menu: &[],
                        act: &|_, row| LaneCmd::unpark_command(l, row),
                    };
                    table(ui, b, t, rows);
                }
                Self::unread_lines(ui, bad);
            },
        );
    }
}
