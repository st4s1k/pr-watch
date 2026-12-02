use crate::common;
use common::{fold, running, saved, texts_and_dots, H, WIDE};
use prw_dev::costtable::CostTable;
use prw_dev::reader::itemcosts::SizeRow;
use prw_dev::Recorder;
use serde_json::{json, Value};

const NONE: &str = "No item shipped since the record began.";

fn row(size: &str, items: usize, estimate: &str, real: &str) -> SizeRow {
    SizeRow {
        size: size.into(),
        items,
        estimate: estimate.into(),
        real: real.into(),
    }
}

fn four() -> Vec<SizeRow> {
    vec![
        row("S", 3, "1.5 %", "2 %"),
        row("M", 12, "10.5 %", "12.25 %"),
        row("L", 0, "–", "–"),
        row("XL", 0, "–", "–"),
    ]
}

fn with_rows(rows: &[SizeRow]) -> Value {
    let mut r = saved();
    r["item_costs"] = json!(rows);
    r
}

fn painted_words(h: &H) -> Vec<String> {
    texts_and_dots(h).0.into_iter().map(|t| t.words).collect()
}

fn said(h: &H, words: &str) -> bool {
    painted_words(h).iter().any(|w| w == words)
}

fn summary(rows: &[SizeRow]) -> Vec<String> {
    CostTable::summary(rows)
        .into_iter()
        .map(|f| format!("{} {}", f.value, f.what))
        .collect()
}

#[test]
fn the_header_sums_up_the_sizes_that_shipped() {
    assert_eq!(summary(&[]), ["0 shipped"]);
    assert_eq!(summary(&[row("S", 0, "–", "–")]), ["0 shipped"]);
    assert_eq!(
        summary(&four()),
        ["S est 1.5 % · real 2 %", "M est 10.5 % · real 12.25 %"]
    );
}

#[test]
fn the_estimates_fold_is_closed_until_opened_and_then_shows_every_column_in_full() {
    let rec = Recorder::new();
    let mut h = running(with_rows(&four()), &rec, WIDE);
    assert!(said(&h, "Estimates"));
    assert!(!said(&h, "Estimate"), "the table is drawn in a closed fold");
    fold(&mut h, "Estimates");
    for want in ["Size", "Items", "Estimate", "Real", "10.5 %", "12.25 %"] {
        assert!(said(&h, want), "{want} is cut: {:?}", painted_words(&h));
    }
}

#[test]
fn with_no_row_on_record_the_fold_holds_one_grey_line_and_no_table() {
    let rec = Recorder::new();
    let mut h = running(with_rows(&[]), &rec, WIDE);
    assert!(!said(&h, NONE), "the line is drawn in a closed fold");
    fold(&mut h, "Estimates");
    assert!(said(&h, NONE), "{:?}", painted_words(&h));
    assert!(!said(&h, "Estimate"));
}
