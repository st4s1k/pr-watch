use crate::cards::{part, Head};
use crate::lane::Lanes;
use crate::lanecmd::LaneCmd;
use crate::links::Links;
use crate::parts::{fact, Fact};
use crate::prioritypill::PriorityPill;
use crate::queue::pictures;
use crate::reader::estimate::Estimate;
use crate::reader::items::{Kind, Priority, Size};
use crate::reader::queue::QueueRow;
use crate::rowmenu::PRIORITY;
use crate::snapshot::{Lane, Snapshot};
use crate::tables::{col, table, Cell, Col, PauseMark, Row, Table};
use crate::Board;
use eframe::egui::Ui;
use prw_ui::icons::Icon;
use prw_ui::theme::Tone;
use std::path::Path;

const QUEUE: [Col; 9] = [
    col("#", Cell::Number),
    col("Name", Cell::Name),
    col("Title", Cell::Title),
    col("Priority", Cell::Priority),
    col("Size", Cell::Letter),
    col("Model", Cell::Fixed),
    col("Effort", Cell::Fixed),
    col("Est.", Cell::Cost),
    col("Kind", Cell::Fixed),
];

pub struct QueueCard;

impl QueueCard {
    fn queued(x: &QueueRow, home: &Path) -> Vec<String> {
        let mut more = vec![];
        if let Some(first) = x.waits.chars().next() {
            more.push(
                first
                    .to_uppercase()
                    .chain(x.waits.chars().skip(1))
                    .collect(),
            );
        }
        for path in &x.picture {
            if !pictures::placed(path, home).is_file() {
                more.push(format!("Missing: {path}."));
            }
        }
        more.push(x.takes());
        if let Some(hover) = x.estimate.as_ref().and_then(Estimate::hover) {
            more.push(hover);
        }
        if let (true, Some(ran)) = (x.building, x.ran) {
            more.push(format!("Building for {ran}\u{a0}min so far."));
        }
        more.extend(Lanes::text_line(&x.md));
        more
    }

    fn kind(k: Option<Kind>) -> String {
        k.map_or(String::new(), |k| k.word().into())
    }

    pub(crate) fn gate_row(next: &[&QueueRow]) -> Option<usize> {
        next.iter()
            .position(|x| x.priority != Priority::Urgent && x.picture.is_empty())
    }

    pub(crate) fn actions(rows: &[QueueRow]) -> &'static [(Icon, &'static str)] {
        if rows.iter().any(|x| x.drawn) {
            &[(Icon::Check, "Yes")]
        } else {
            &[]
        }
    }

    pub fn show(ui: &mut Ui, b: &mut Board, l: &Lane) {
        let key = format!("{} QUEUE", l.title);
        let next = QueueRow::by_needs(l.queue.rows.iter().filter(|x| !x.building).collect());
        let mut facts = vec![fact(next.len(), "waiting", Tone::Plain)];
        for level in [Priority::Urgent, Priority::High] {
            let count = next.iter().filter(|x| x.priority == level).count();
            if count > 0 {
                facts.push(Fact {
                    lit: true,
                    ..fact(count, level.word(), PriorityPill(level).tone())
                });
            }
        }
        if !l.queue.bad.is_empty() {
            facts.push(fact(l.queue.bad.len(), "not read", Tone::Red));
        }
        let (wait, yours) = (Snapshot::gate_wait(l), LaneCmd::pause_at(l, &b.snap, &next));
        let ids: Vec<&str> = next.iter().map(|x| x.id.as_str()).collect();
        let held = &b.snap.holds;
        let left_out = held.left_out(l.key, &ids);
        let here_why = held.here_why(l.key).to_string();
        let first = Self::gate_row(&next);
        let home = std::env::var("HOME").unwrap_or_default();
        let rows = next
            .iter()
            .enumerate()
            .map(|(i, x)| {
                let builds = Some(i) == first && yours != Some(i) && wait.is_some();
                let gate = if builds {
                    wait.clone().unwrap_or_default()
                } else {
                    String::new()
                };
                let count = x.parts.as_ref().map_or(String::new(), |p| p.words(false).0);
                let note = [
                    count,
                    x.picture_words().to_string(),
                    x.after_note(&next),
                    gate,
                ]
                .into_iter()
                .filter(|n| !n.is_empty())
                .collect::<Vec<_>>()
                .join(" · ");
                let model = x.model.as_deref().unwrap_or("unknown").to_string();
                let effort = x.effort.as_deref().unwrap_or("unknown").to_string();
                let est_text = x
                    .estimate
                    .as_ref()
                    .and_then(Estimate::table_text)
                    .unwrap_or_else(|| "unknown".to_string());
                let unknown_why = || {
                    x.unknown_why
                        .clone()
                        .unwrap_or_else(|| "Build settings were not read.".to_string())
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
                let link = if x.drawn {
                    x.picture.first().and_then(|p| {
                        let full = pictures::placed(p, Path::new(&home));
                        Links::named(p, Links::file(&full.to_string_lossy()))
                    })
                } else {
                    Links::named("Its spec", Links::file(&x.spec))
                };
                let (discuss, picture_url) = LaneCmd::queue_discuss(x, Path::new(&home));
                Row {
                    cells: vec![
                        (i + 1).to_string(),
                        x.id.clone(),
                        x.title.clone(),
                        x.priority.label().into(),
                        x.size.map_or("", Size::word).into(),
                        model,
                        effort,
                        est_text,
                        Self::kind(x.kind.clone()),
                    ],
                    cell_hovers: vec![
                        None,
                        None,
                        None,
                        None,
                        None,
                        model_hover,
                        effort_hover,
                        est_hover,
                        None,
                    ],
                    title: x.title.clone(),
                    name: x.id.clone(),
                    after: x.after_need(&next),
                    note,
                    warn: !x.picture.is_empty(),
                    building: x.building,
                    priority: x.priority,
                    priority_by: x.priority_by.clone(),
                    lifter: x.lifted_by.clone(),
                    under: String::new(),
                    more: Self::queued(x, Path::new(&home)),
                    md: x.md.clone(),
                    parts: x.parts.clone(),
                    link,
                    discuss,
                    picture_url,
                    hold: if yours == Some(i) {
                        here_why.clone()
                    } else {
                        wait.clone().unwrap_or_default()
                    },
                    pause: if yours == Some(i) {
                        PauseMark::Yours
                    } else if builds {
                        PauseMark::Builds
                    } else {
                        PauseMark::None
                    },
                    flags: crate::tables::RowFlags {
                        release: left_out == Some(i),
                        fixed: false,
                    },
                    ..Row::default()
                }
            })
            .collect();
        part(
            ui,
            b,
            false,
            &Head::new(&key, "Queue").facts(facts),
            |_, _| {},
            |ui, b| {
                let t = Table {
                    key: &key,
                    columns: &QUEUE,
                    actions: Self::actions(&l.queue.rows),
                    menu: &[
                        (Icon::Park, "Park"),
                        (Icon::ArrowUp, PRIORITY),
                        (Icon::Pause, "Pause here"),
                    ],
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
#[path = "tests/queuecard.rs"]
mod tests;
