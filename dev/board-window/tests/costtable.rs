use crate::common;
use common::{fold, running, saved, texts_and_dots, H, WIDE};
use prw_dev::costtable::CostTable;
use prw_dev::reader::itemcosts::SizeRow;
use prw_dev::Recorder;
use serde_json::{json, Value};

const NONE: &str = "No item shipped since the record began.";

fn row(size: &str, items: usize, estimate: &str, real: &str) -> SizeRow {
    SizeRow {
        source: String::new(),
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
    r["item_history"] = json!({"rows": []});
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
    assert!(said(&h, "est 1.5 % · real 2 %"), "{:?}", painted_words(&h));
    fold(&mut h, "Estimates");
    for want in [
        "Size",
        "Shipped, 14 days",
        "Estimate",
        "Real",
        "10.5 %",
        "12.25 %",
    ] {
        assert!(said(&h, want), "{want} is cut: {:?}", painted_words(&h));
    }
    assert!(!said(&h, "est 1.5 % · real 2 %"), "{:?}", painted_words(&h));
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

fn chart_row(error: Option<f64>, real: Option<f64>) -> prw_dev::reader::itemcosts::ChartRow {
    prw_dev::reader::itemcosts::ChartRow {
        id: "an-item".into(),
        size: "M".into(),
        shipped: "2026-12-04T10:00:00Z".into(),
        estimate: Some(0.24),
        real,
        error,
    }
}

#[test]
fn the_error_line_signs_both_medians() {
    use prw_dev::costchart::error_line;
    use prw_dev::reader::itemcosts::History;
    let h = |median, last10| History {
        median,
        last10,
        ..History::default()
    };
    assert_eq!(
        error_line(&h(Some(18.2), Some(9.0))),
        "Error: median +18 %, last 10 +9 %"
    );
    assert_eq!(
        error_line(&h(Some(-5.0), Some(0.0))),
        "Error: median -5 %, last 10 +0 %"
    );
    assert_eq!(error_line(&h(None, None)), "Error: median –, last 10 –");
}

#[test]
fn hover_lines_name_the_item_and_say_not_measured() {
    use prw_dev::costchart::hover_lines;
    assert_eq!(
        hover_lines(&chart_row(Some(29.0), Some(0.31))),
        [
            "an-item",
            "Size M · shipped 4 Dec",
            "Estimate 0.24 %",
            "Real 0.31 %",
            "Error +29 %"
        ]
    );
    assert_eq!(
        hover_lines(&chart_row(None, None)),
        [
            "an-item",
            "Size M · shipped 4 Dec",
            "Estimate 0.24 %",
            "Real: not measured"
        ]
    );
}

#[test]
fn an_open_fold_with_history_draws_the_charts_and_the_error_line() {
    let rec = Recorder::new();
    let mut r = with_rows(&four());
    r["item_history"] = json!({
        "rows": [chart_row(Some(29.0), Some(0.31)), chart_row(None, None)],
        "median": 29.0,
        "last10": 29.0
    });
    let mut h = running(r, &rec, WIDE);
    fold(&mut h, "Estimates");
    assert!(
        said(&h, "Error: median +29 %, last 10 +29 %"),
        "{:?}",
        painted_words(&h)
    );
}
