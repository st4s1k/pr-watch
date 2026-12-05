use crate::cards::{part, Head};
use crate::costchart::CostChart;
use crate::parts::{fact, Fact};
use crate::reader::itemcosts::{History, SizeRow};
use crate::tables::{col, nothing, table, Cell, Col, Row, Table};
use crate::theme::{Tone, TEXT3};
use crate::Board;
use eframe::egui::{RichText, Ui};

const KEY: &str = "item costs";
const FOLD: &str = "ESTIMATES";
const NONE: &str = "No item shipped since the record began.";

const COLUMNS: [Col; 4] = [
    col("Size", Cell::Size),
    col("Shipped, 14 days", Cell::Number),
    col("Estimate", Cell::Number),
    col("Real", Cell::Number),
];

const COLUMNS_WITH_SOURCE: [Col; 5] = [
    col("Source", Cell::Quiet),
    col("Size", Cell::Size),
    col("Shipped, 14 days", Cell::Number),
    col("Estimate", Cell::Number),
    col("Real", Cell::Number),
];

pub struct CostTable;

impl CostTable {
    pub fn summary(rows: &[SizeRow]) -> Vec<Fact> {
        let mut distinct: Vec<&str> = rows
            .iter()
            .filter(|x| x.items > 0 && !x.source.is_empty())
            .map(|x| x.source.as_str())
            .collect();
        distinct.sort_unstable();
        distinct.dedup();
        let show_source = distinct.len() > 1;
        let sizes: Vec<Fact> = rows
            .iter()
            .filter(|x| x.items > 0)
            .map(|x| {
                let lead = if show_source && !x.source.is_empty() {
                    format!("{} {}", x.source, x.size)
                } else {
                    x.size.clone()
                };
                fact(
                    lead,
                    format!("est {} · real {}", x.estimate, x.real),
                    Tone::Plain,
                )
            })
            .collect();
        if sizes.is_empty() {
            vec![fact(0, "shipped", Tone::Plain)]
        } else {
            sizes
        }
    }

    pub fn show(ui: &mut Ui, b: &mut Board, rows: &[SizeRow], history: &History) {
        let facts = if b.folded.contains(FOLD) {
            Self::summary(rows)
        } else {
            vec![]
        };
        part(
            ui,
            b,
            true,
            &Head::new(FOLD, "Estimates").facts(facts),
            |_, _| {},
            |ui, b| Self::body(ui, b, rows, history),
        );
    }

    fn body(ui: &mut Ui, b: &mut Board, rows: &[SizeRow], history: &History) {
        if rows.is_empty() {
            ui.label(RichText::new(NONE).color(TEXT3));
            return;
        }
        let show_source = rows.iter().any(|x| !x.source.is_empty());
        let rows = rows
            .iter()
            .map(|x| Row {
                cells: if show_source {
                    vec![
                        x.source.clone(),
                        x.size.clone(),
                        x.items.to_string(),
                        x.estimate.clone(),
                        x.real.clone(),
                    ]
                } else {
                    vec![
                        x.size.clone(),
                        x.items.to_string(),
                        x.estimate.clone(),
                        x.real.clone(),
                    ]
                },
                ..Row::default()
            })
            .collect();
        let columns: &[Col] = if show_source {
            &COLUMNS_WITH_SOURCE
        } else {
            &COLUMNS
        };
        let t = Table {
            key: KEY,
            columns,
            actions: &[],
            menu: &[],
            act: &nothing,
            first: 4,
        };
        table(ui, b, t, rows);
        if !history.rows.is_empty() {
            CostChart::show(ui, history);
        }
    }
}
