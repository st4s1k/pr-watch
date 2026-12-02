use crate::reader::itemcosts::SizeRow;
use crate::tables::{col, nothing, table, Cell, Col, Row, Table};
use crate::Board;
use eframe::egui::Ui;

const KEY: &str = "item costs";

const COLUMNS: [Col; 4] = [
    col("Size", Cell::Size),
    col("Items", Cell::Number),
    col("Estimate", Cell::Number),
    col("Real", Cell::Number),
];

pub struct CostTable;

impl CostTable {
    pub fn show(ui: &mut Ui, b: &mut Board, rows: &[SizeRow]) {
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
    }
}
