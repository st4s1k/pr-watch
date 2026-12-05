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

pub struct CostTable;

impl CostTable {
    pub fn summary(rows: &[SizeRow]) -> Vec<Fact> {
        let sizes: Vec<Fact> = rows
            .iter()
            .filter(|x| x.items > 0)
            .map(|x| {
                fact(
                    &x.size,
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
        let rows = rows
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
            .collect();
        let t = Table {
            key: KEY,
            columns: &COLUMNS,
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
