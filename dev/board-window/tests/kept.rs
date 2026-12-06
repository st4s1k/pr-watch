use crate::common;
use common::saved;
use common::{fold, settle, tall, WIDE};
use eframe::Storage;
use prw_dev::Board;
use std::collections::HashMap;

#[derive(Default)]
struct Kept(HashMap<String, String>);

impl eframe::Storage for Kept {
    fn get_string(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }
    fn set_string(&mut self, key: &str, value: String) {
        self.0.insert(key.into(), value);
    }
    fn remove_string(&mut self, key: &str) {
        self.0.remove(key);
    }
    fn flush(&mut self) {}
}

#[test]
fn a_restored_board_shows_its_kept_folds_rows_and_chart() {
    let mut s = Kept::default();
    s.set_string("folds", r#"{"ERRORS": false, "RELEASED": true}"#.into());
    s.set_string(
        "rows",
        r#"{"ERRORS": 10, "RELEASED": 18446744073709551615}"#.into(),
    );
    s.set_string("chart", "Day".into());
    s.set_string("day", "1793232000000".into());
    let mut b = Board::new(saved());
    b.restore(&s);
    assert!(!b.folded.contains("ERRORS") && b.folded.contains("RELEASED"));
    assert!(b.folded.contains("SETTINGS"), "never touched: as at first");
    assert_eq!(b.rows.get("ERRORS"), Some(&10));
    assert_eq!(b.rows.get("RELEASED"), Some(&usize::MAX));
    assert_eq!(b.picks.get("chart").map(String::as_str), Some("Day"));
    assert_eq!(b.day, Some(1793232000000));
    let mut h = common::drawn_from(b, WIDE);
    tall(&mut h);
    assert!(h.state().folded.contains("RELEASED") && !h.state().folded.contains("ERRORS"));
}

#[test]
fn save_writes_only_what_was_touched() {
    let mut h = common::board(WIDE);
    fold(&mut h, "Errors");
    let mut s = Kept::default();
    eframe::App::save(h.state_mut(), &mut s);
    let folds: serde_json::Value = serde_json::from_str(&s.get_string("folds").unwrap()).unwrap();
    assert_eq!(folds, serde_json::json!({"ERRORS": false}));
    assert!(h.state().folded.contains("SETTINGS"));
    settle(&mut h);
    let mut b = Board::new(saved());
    b.restore(&s);
    assert!(!b.folded.contains("ERRORS") && b.folded.contains("SETTINGS"));
}

#[test]
fn bad_kept_data_leaves_the_board_as_at_first() {
    let mut s = Kept::default();
    s.set_string("folds", "oops".into());
    s.set_string("rows", r#"{"X": "ten"}"#.into());
    s.set_string("chart", "Month".into());
    let mut b = Board::new(saved());
    b.restore(&s);
    assert!(b.folded.contains("SETTINGS") && b.rows.is_empty() && !b.picks.contains_key("chart"));
}

#[test]
fn the_session_view_s_height_is_kept_when_dragged_and_not_otherwise() {
    let mut b = Board::new(saved());
    let mut s = Kept::default();
    eframe::App::save(&mut b, &mut s);
    assert!(
        s.get_string("session high").is_none(),
        "an untouched height is written"
    );
    b.session_high = Some(300.0);
    eframe::App::save(&mut b, &mut s);
    let mut next = Board::new(saved());
    next.restore(&s);
    assert_eq!(next.session_high, Some(300.0));
}

#[test]
fn log_heights_are_kept_per_log() {
    let mut b = Board::new(saved());
    b.log_high.insert("Suite log".into(), 320.0);
    b.log_high.insert("Check log".into(), 500.0);
    let mut s = Kept::default();
    eframe::App::save(&mut b, &mut s);
    let mut next = Board::new(saved());
    next.restore(&s);
    assert_eq!(next.log_high.get("Suite log"), Some(&320.0));
    assert_eq!(next.log_high.get("Check log"), Some(&500.0));
}
