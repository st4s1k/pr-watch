use egui::{vec2, Color32, Painter, Pos2, Rect, Ui};
use egui_kittest::Harness;
use prw_ui::codespan::{CodeBox, Coded, Laid};
use prw_ui::theme::{regular, BODY, INLINE_CODE_LINE_EXTRA, INLINE_CODE_SIZE, SPRING_NIGHT};
use std::cell::RefCell;
use std::rc::Rc;

fn in_a_ui<T: 'static>(width: f32, make: impl Fn(&mut Ui) -> T + 'static) -> T {
    let out = Rc::new(RefCell::new(None));
    let seen = Rc::clone(&out);
    let mut h = Harness::builder()
        .with_size(vec2(width, 600.0))
        .build_ui(move |ui| {
            *seen.borrow_mut() = Some(make(ui));
        });
    h.run();
    let got = out.borrow_mut().take().unwrap();
    got
}

fn laid(ui: &Ui, words: &str, width: f32) -> Laid {
    Coded::from_backticks(ui, words, regular(BODY), Color32::WHITE).layout(ui, width)
}

fn boxes_in(ui: &Ui, laid: &Laid, clip: Rect) -> Vec<CodeBox> {
    let painter: Painter = ui.painter().with_clip_rect(clip);
    laid.paint_boxes(&painter, Pos2::ZERO, &SPRING_NIGHT)
}

fn all_boxes(ui: &Ui, laid: &Laid) -> Vec<CodeBox> {
    boxes_in(ui, laid, Rect::EVERYTHING)
}

fn row_of(laid: &Laid, chr: char) -> usize {
    laid.galley
        .rows
        .iter()
        .position(|r| r.row.glyphs.iter().any(|g| g.chr == chr))
        .unwrap()
}

#[test]
fn code_in_a_line_adds_line_room_and_keeps_baseline_and_plain_text() {
    let (with, without, text, code_font_size) = in_a_ui(400.0, |ui| {
        let with = laid(ui, "Add `pinned` to Orders", 400.0);
        let without = laid(ui, "Add pinned to Orders", 400.0);
        let text = with.galley.text().to_string();
        let code_font_size = with.galley.job.sections[1].format.font_id.size;
        let rows = |l: &Laid| {
            let row = &l.galley.rows[0].row;
            (
                row.size.y,
                row.glyphs[0].pos.y,
                row.glyphs[4].pos.y,
                row.glyphs[1].pos.y,
            )
        };
        (rows(&with), rows(&without), text, code_font_size)
    });
    assert_eq!(text, "Add pinned to Orders");
    assert_eq!(code_font_size, INLINE_CODE_SIZE);
    assert!(
        (with.0 - (without.0 + INLINE_CODE_LINE_EXTRA)).abs() < 0.01,
        "row height {} should be {} + {}",
        with.0,
        without.0,
        INLINE_CODE_LINE_EXTRA
    );
    assert!(
        (with.1 - with.2).abs() < 0.01,
        "code glyph y {} is the words' {}",
        with.2,
        with.1
    );
    assert_eq!(with.1, with.3);
}

#[test]
fn inline_code_descenders_stay_inside_box_and_stacked_boxes_keep_three_px_gap() {
    let (glyph_bottom, box_bottom, gap) = in_a_ui(150.0, |ui| {
        let l = laid(ui, "Use `retry_limit` then `empty_query` now", 150.0);
        assert!(l.galley.rows.len() >= 2);
        let boxes = all_boxes(ui, &l);
        assert!(boxes.len() >= 2);
        let row0 = &l.galley.rows[0];
        let max_descender = row0
            .row
            .glyphs
            .iter()
            .filter(|g| g.chr == 'y' || g.chr == '_')
            .map(|g| row0.pos.y + g.pos.y + g.uv_rect.size.y + g.uv_rect.offset.y)
            .fold(f32::NEG_INFINITY, f32::max);
        let gap = boxes[1].rect.min.y - boxes[0].rect.max.y;
        (max_descender, boxes[0].rect.max.y, gap)
    });
    assert!(
        glyph_bottom <= box_bottom,
        "descender bottom {glyph_bottom} must stay inside box bottom {box_bottom}"
    );
    assert!(
        gap >= 3.0 - 0.01,
        "stacked boxes must be at least 3 px apart, got {gap}"
    );
}

#[test]
fn paint_boxes_emits_filled_rects_without_strokes_or_paths() {
    fn walk(shape: &egui::Shape, filled: &mut usize, stroked: &mut usize, paths: &mut usize) {
        match shape {
            egui::Shape::Rect(r) if r.rect.height() < 40.0 => {
                if r.fill != Color32::TRANSPARENT {
                    *filled += 1;
                }
                if r.stroke != egui::Stroke::NONE {
                    *stroked += 1;
                }
            }
            egui::Shape::Path(_) => *paths += 1,
            egui::Shape::Vec(all) => {
                for s in all {
                    walk(s, filled, stroked, paths);
                }
            }
            _ => {}
        }
    }
    let mut h = Harness::builder()
        .with_size(vec2(150.0, 200.0))
        .build_ui(|ui| {
            let l = laid(
                ui,
                "go `one` and `alpha beta gamma delta epsilon` now",
                150.0,
            );
            let boxes = all_boxes(ui, &l);
            assert!(boxes.len() >= 3);
        });
    h.run();
    let mut filled = 0usize;
    let mut stroked = 0usize;
    let mut paths = 0usize;
    for clipped in &h.output().shapes {
        walk(&clipped.shape, &mut filled, &mut stroked, &mut paths);
    }
    assert!(
        filled >= 3,
        "expected at least 3 filled code boxes, got {filled}"
    );
    assert_eq!(stroked, 0, "inline code boxes must have no border stroke");
    assert_eq!(paths, 0, "inline code boxes must emit no outline paths");
}

#[test]
fn a_piece_over_two_rows_is_two_boxes_open_at_the_cut() {
    let boxes = in_a_ui(150.0, |ui| {
        let l = laid(ui, "go `alpha beta gamma delta epsilon` now", 150.0);
        assert!(l.galley.rows.len() >= 2);
        all_boxes(ui, &l)
    });
    assert_eq!(boxes.len(), 2);
    assert!(!boxes[0].open_left && boxes[0].open_right);
    assert!(boxes[1].open_left && !boxes[1].open_right);
    assert!(
        boxes[1].rect.min.y > boxes[0].rect.max.y,
        "rows' boxes do not touch"
    );
}

#[test]
fn a_bracket_and_a_full_stop_stay_in_the_row_of_their_box() {
    let (bracket, code, stop) = in_a_ui(150.0, |ui| {
        let l = laid(ui, "aaaaaaaaaaaaaaaaaaaaaaaa (`cmd`).", 150.0);
        (row_of(&l, '('), row_of(&l, 'c'), row_of(&l, '.'))
    });
    assert_eq!(bracket, code);
    assert_eq!(stop, code);
}

#[test]
fn two_pieces_side_by_side_are_two_boxes() {
    let boxes = in_a_ui(400.0, |ui| {
        let l = laid(ui, "`one``two` and `three`", 400.0);
        all_boxes(ui, &l)
    });
    assert_eq!(boxes.len(), 3);
    assert!(
        boxes[0].rect.max.x < boxes[1].rect.min.x,
        "side by side, not one"
    );
}

const LINES: usize = 18;

fn tall_text() -> String {
    (0..LINES)
        .map(|n| format!("é — … line {n} `code piece number {n} that is long enough to wrap` end"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn rows_outside_the_clip_give_no_box_and_the_visible_ones_are_the_same() {
    let (none, kept, expected) = in_a_ui(200.0, |ui| {
        let l = laid(ui, &tall_text(), 200.0);
        let rows = &l.galley.rows;
        let all = all_boxes(ui, &l);
        let (from, to) = (rows.len() / 3, rows.len() * 2 / 3);
        let top = rows[from].pos.y + 1.0;
        let bottom = rows[to].pos.y + rows[to].row.size.y - 1.0;
        let clip = Rect::from_min_max(Pos2::new(-50.0, top), Pos2::new(400.0, bottom));
        let kept = boxes_in(ui, &l, clip);
        let expected: Vec<CodeBox> = all
            .iter()
            .copied()
            .filter(|b| (top..=bottom).contains(&b.rect.center().y))
            .collect();
        let far = Rect::from_min_max(Pos2::new(0.0, 5000.0), Pos2::new(100.0, 6000.0));
        (boxes_in(ui, &l, far), kept, expected)
    });
    assert_eq!(none.len(), 0);
    assert!(expected.len() >= 2);
    assert_eq!(kept, expected);
}
