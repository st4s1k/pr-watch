use crate::common::saved;
use prw_dev::chart::Chart;
use prw_dev::Board;
use serde_json::Value;

fn filled() -> Value {
    let mut read = saved();
    Chart::fill(&mut read);
    read
}

fn pressed(board: &mut Board, mode: &str) {
    let words = ["gate-set".to_string(), format!(r#"{{"mode":"{mode}"}}"#)];
    board.press("builds may use", vec![words.to_vec()]);
}

fn chart_for(mode: &str) -> Value {
    let mut read = filled();
    read["usage"]["gate"]["mode"] = mode.into();
    Chart::fill(&mut read);
    read["usage"]["chart"].clone()
}

#[test]
fn a_gate_press_redraws_the_chart_before_any_new_reading() {
    let mut board = Board::new(filled());
    let before = board.read["usage"]["chart"].clone();
    assert_ne!(before, chart_for("whole"), "the mode must change the chart");
    pressed(&mut board, "whole");
    assert_eq!(board.read["usage"]["chart"], chart_for("whole"));
}

#[test]
fn a_reading_that_still_has_the_old_gate_keeps_the_pressed_chart() {
    let mut board = Board::new(filled());
    pressed(&mut board, "whole");
    board.reading(Ok(filled()));
    assert_eq!(board.read["usage"]["gate"]["mode"], "whole");
    assert_eq!(board.read["usage"]["chart"], chart_for("whole"));
}
