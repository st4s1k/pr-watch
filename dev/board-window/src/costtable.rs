use crate::cards::{part, Head};
use crate::controls::Controls;
use crate::costchart::CostChart;
use crate::parts::{fact, Fact};
use crate::reader::estimate::Estimate;
use crate::reader::itemcosts::{History, SizeRow};
use crate::reader::sources::Step;
use crate::sources::Sources;
use crate::tables::{col, nothing, table, Cell, Col, Row, Table};
use crate::Board;
use eframe::egui::{RichText, Ui};
use prw_ui::theme::{self, Tone};
use std::collections::BTreeMap;

pub const ESTIMATES_SOURCE: &str = "estimates source";

const KEY: &str = "item costs";
const FOLD: &str = "ESTIMATES";
const NONE: &str = "No item shipped since the record began.";
const DASH: &str = "–";
const SIZES: [&str; 4] = ["S", "M", "L", "XL"];

const COLUMNS: [Col; 4] = [
    col("Size", Cell::Size),
    col("Shipped, 14 days", Cell::Number),
    col("Estimate", Cell::Number),
    col("Real", Cell::Number),
];

fn row_step(r: &SizeRow) -> Option<Step> {
    if r.source.is_empty() {
        Some(Step::Subscription)
    } else {
        Step::from_short_name(&r.source)
    }
}

pub struct CostTable;

impl CostTable {
    fn picked(b: &Board) -> Step {
        let current = Sources::in_use(&b.snap.settings);
        b.picks
            .get(ESTIMATES_SOURCE)
            .and_then(|name| Step::from_short_name(name))
            .unwrap_or(current)
    }

    pub fn summary(step: Step, rows: &[SizeRow]) -> Vec<Fact> {
        let mut out = vec![fact(step.short_name(), "", Tone::Plain)];
        let sizes: Vec<Fact> = rows
            .iter()
            .filter(|x| row_step(x) == Some(step) && x.items > 0)
            .map(|x| fact(x.size.clone(), x.estimate.clone(), Tone::Plain))
            .collect();
        if sizes.is_empty() {
            out.push(fact(0, "shipped", Tone::Plain));
        } else {
            out.extend(sizes);
        }
        out
    }

    pub fn show(ui: &mut Ui, b: &mut Board, rows: &[SizeRow], histories: &BTreeMap<Step, History>) {
        let facts = if b.folded.contains(FOLD) {
            Self::summary(Self::picked(b), rows)
        } else {
            vec![]
        };
        let right_w = crate::runners::auto_scale_switch_w(ui, "Auto-scale");
        part(
            ui,
            b,
            true,
            &Head::new(FOLD, "Estimates")
                .facts(facts)
                .actions_width(right_w),
            |ui, b| crate::runners::auto_scale_switch(ui, b, "Auto-scale"),
            |ui, b| Self::body(ui, b, rows, histories),
        );
    }

    fn body(ui: &mut Ui, b: &mut Board, rows: &[SizeRow], histories: &BTreeMap<Step, History>) {
        let tok = theme::tokens(ui.ctx());
        if rows.is_empty() {
            ui.label(RichText::new(NONE).color(tok.faint));
            return;
        }
        let current = Sources::in_use(&b.snap.settings);
        let mut picked = Self::picked(b);
        let mut options: Vec<&'static str> = Vec::new();
        let mut notes: Vec<String> = Vec::new();
        for step in Step::ALL {
            let has_rows = rows.iter().any(|r| row_step(r) == Some(step));
            if has_rows || step == current {
                let count: usize = rows
                    .iter()
                    .filter(|r| row_step(r) == Some(step))
                    .map(|r| r.items)
                    .sum();
                options.push(step.short_name());
                notes.push(format!("{count} shipped"));
            }
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new("Source").color(tok.muted));
            if let Some(name) =
                Controls::dropdown(ui, ESTIMATES_SOURCE, picked.short_name(), &options, &notes)
            {
                if let Some(step) = Step::from_short_name(&name) {
                    picked = step;
                }
                b.picks.insert(ESTIMATES_SOURCE.into(), name);
            }
        });
        let picked_rows: Vec<&SizeRow> = rows
            .iter()
            .filter(|r| row_step(r) == Some(picked))
            .collect();
        let total_shipped: usize = picked_rows.iter().map(|r| r.items).sum();
        let table_rows: Vec<Row> = if picked_rows.is_empty() {
            SIZES
                .iter()
                .map(|size| Row {
                    cells: vec![(*size).into(), "0".into(), DASH.into(), DASH.into()],
                    ..Row::default()
                })
                .collect()
        } else {
            picked_rows
                .iter()
                .map(|x| Row {
                    cells: vec![
                        x.size.clone(),
                        x.items.to_string(),
                        x.estimate.clone(),
                        x.real.clone(),
                    ],
                    ..Row::default()
                })
                .collect()
        };
        let t = Table {
            key: KEY,
            columns: &COLUMNS,
            actions: &[],
            menu: &[],
            act: &nothing,
            first: 4,
        };
        table(ui, b, t, table_rows);
        let history = histories
            .get(&picked)
            .cloned()
            .unwrap_or_else(|| History::empty(Estimate::unit_of(picked, false)));
        CostChart::show(ui, &history);
        if total_shipped == 0 {
            ui.label(
                RichText::new(format!(
                    "No item shipped on {} in 14 days.",
                    picked.short_name()
                ))
                .color(tok.faint),
            );
        }
    }
}
