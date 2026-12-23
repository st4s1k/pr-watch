use crate::common;
use common::{card, saved, settle, H};
use eframe::egui::{self, vec2, Rect, Shape};
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};
use egui_kittest::Harness;
use prw_dev::flightfacts::FlightFacts;
use prw_dev::markdown::Markdown;
use prw_dev::reader::flight::{Flight, InFlight};
use prw_dev::reader::items::{Kind, Size};
use prw_dev::reader::queue::QueueRow;
use prw_dev::Board;
use prw_ui::theme::{regular, BODY};
use serde_json::Value;

const TABLE_MD: &str = "\
Intro line before the table.

| Kind | What it does | Who does |
| --- | --- | --- |
| code | Edits the repo, with its tests | the build agent |
| manual | A checklist the maintainer works through | the maintainer |";

const LONG_CELL_MD: &str = "\
| Kind | What it does | Who does |
| --- | --- | --- |
| code | one two three four five six seven eight nine ten eleven twelve | the build agent |";

const PLAIN_MD: &str = "First line of plain text.\nSecond line of plain text.\n\nThird paragraph with several words that should wrap normally.";

struct PaintedText {
    text: String,
    lines: Vec<String>,
    rect: Rect,
}

fn painted_texts<S>(h: &Harness<'_, S>) -> Vec<PaintedText> {
    fn walk(shape: &Shape, out: &mut Vec<PaintedText>) {
        match shape {
            Shape::Text(t) => {
                let text = t.galley.text().to_string();
                let lines = t.galley.rows.iter().map(|r| r.text()).collect();
                let rect = t.galley.rect.translate(t.pos.to_vec2());
                out.push(PaintedText { text, lines, rect });
            }
            Shape::Vec(all) => all.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = vec![];
    for clipped in &h.output().shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

fn world_with(md: &str, in_flight: bool) -> (Value, String) {
    let mut r = saved();
    let title = "My tickets has a Detail view".to_string();
    let item = QueueRow {
        id: "table-item".into(),
        title: title.clone(),
        size: Some(Size::M),
        kind: Some(Kind::Feature),
        md: md.into(),
        ..QueueRow::default()
    };
    common::queue(&mut r, "queue", |q| q.rows = vec![item]);
    if in_flight {
        common::flight(&mut r, "queue", |f| {
            *f = InFlight::Item(Box::new(Flight {
                item: title.clone(),
                commit: "abc1234".into(),
                pushed: None,
                size: Some(Size::M),
                kind: Some(Kind::Feature),
                units: None,
                usual: None,
                stages: vec![],
                since: "10:00".into(),
                by: None,
                release_eta: String::new(),
                check_logs: vec![],
                parts: None,
                step: None,
                priority: prw_dev::reader::items::Priority::Medium,
                earlier: String::new(),
                source: None,
                estimate: None,
            }));
        });
    }
    (r, title)
}

fn board_at(read: Value, width: f32, open_flight_text: bool) -> H {
    let mut b = Board::new(read);
    for k in [
        "RUNNERS", "JOBS", "SOURCES", "USAGE", "RELEASED", "BUGS", "TESTS", "TOOLS", "REFACTOR",
    ] {
        b.folded.insert(k.to_string());
    }
    b.folded.remove("FEATURES");
    if open_flight_text {
        let key = FlightFacts::text_key("FEATURES", "table-item");
        b.later_seen.insert(key.clone());
        b.folded.remove(&key);
    }
    let mut h = Harness::builder()
        .with_size(vec2(width, 1600.0))
        .with_pixels_per_point(2.0)
        .with_render_cursor(false)
        .build_ui_state(|ui, b: &mut Board| b.ui(ui), b);
    settle(&mut h);
    h
}

fn open_queue_row(md: &str, width: f32) -> (H, Rect) {
    let (r, title) = world_with(md, false);
    let mut h = board_at(r, width, false);
    h.state_mut().opened = Some(("FEATURES QUEUE".into(), title));
    settle(&mut h);
    settle(&mut h);
    let frame = card(&h, "FEATURES QUEUE").frame;
    (h, frame)
}

fn open_flight_text(md: &str, width: f32) -> (H, Rect) {
    let (r, _) = world_with(md, true);
    let h = board_at(r, width, true);
    let frame = card(&h, "FEATURES IN FLIGHT").frame;
    (h, frame)
}

fn five_letters_width(h: &H) -> f32 {
    h.ctx.fonts_mut(|f| {
        f.layout_no_wrap("mmmmm".into(), regular(BODY), egui::Color32::WHITE)
            .size()
            .x
    })
}

fn check_table(h: &H, frame: Rect, label: &str) {
    let texts: Vec<PaintedText> = painted_texts(h)
        .into_iter()
        .filter(|t| frame.contains(t.rect.center()))
        .collect();
    let min_col = five_letters_width(h);
    let cell = |needle: &str| {
        texts
            .iter()
            .find(|t| t.text.contains(needle))
            .unwrap_or_else(|| {
                let sample: Vec<_> = texts.iter().map(|t| (&t.text, &t.lines, t.rect)).collect();
                panic!("{label}: missing cell text {needle:?}; texts={sample:?}")
            })
    };
    let intro = cell("Intro line before the table.");
    let c0 = cell("manual");
    let c1 = cell("Edits the repo");
    let c2 = cell("the build agent");
    let (rects, _) = common::painted(h);
    let table_rect = rects
        .iter()
        .filter(|(r, _, stroke)| {
            *stroke > 0.0
                && r.min.y >= intro.rect.max.y - 2.0
                && r.contains(c0.rect.center())
                && r.contains(c1.rect.center())
                && r.contains(c2.rect.center())
        })
        .map(|(r, _, _)| *r)
        .min_by(|a, b| a.area().total_cmp(&b.area()))
        .unwrap_or_else(|| panic!("{label}: missing table frame rect around cells"));
    let col0_w = c1.rect.min.x - c0.rect.min.x;
    let col1_w = c2.rect.min.x - c1.rect.min.x;
    let col2_w = c2.rect.width();
    let table_w = table_rect.width();
    let text_w = frame.max.x - intro.rect.min.x;
    assert!(
        table_w >= text_w * 0.85,
        "{label}: table width {table_w:.1} is less than 85% of text width {text_w:.1} (table={table_rect:?}, c0={:?}, c1={:?}, c2={:?})",
        c0.rect,
        c1.rect,
        c2.rect
    );
    assert!(
        c2.rect.min.x > table_rect.center().x,
        "{label}: col2 starts at {:.1}, not right of table center {:.1} (table={table_rect:?})",
        c2.rect.min.x,
        table_rect.center().x
    );
    for (name, w, c) in [
        ("col0", col0_w, c0),
        ("col1", col1_w, c1),
        ("col2", col2_w, c2),
    ] {
        assert!(
            w > min_col,
            "{label} {name}: width {w:.1} <= 5 letters ({min_col:.1}), lines={:?}",
            c.lines
        );
    }
}

#[test]
#[cfg_attr(
    not(target_os = "macos"),
    ignore = "macOS only: its widths come from the Mac's fonts"
)]
fn table_takes_full_width_in_queue_row_and_flight_fold() {
    for width in [900.0, 500.0] {
        let (h, frame) = open_queue_row(TABLE_MD, width);
        check_table(&h, frame, &format!("queue_row@{width}"));

        let (h, frame) = open_flight_text(TABLE_MD, width);
        check_table(&h, frame, &format!("flight_text@{width}"));
    }
}

#[test]
fn long_cell_wraps_between_words_never_inside_a_word() {
    let words = [
        "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven",
        "twelve",
    ];
    for (name, (h, frame)) in [
        ("queue_row", open_queue_row(LONG_CELL_MD, 500.0)),
        ("flight_text", open_flight_text(LONG_CELL_MD, 500.0)),
    ] {
        let texts: Vec<PaintedText> = painted_texts(&h)
            .into_iter()
            .filter(|t| frame.contains(t.rect.center()))
            .collect();
        let cell = texts
            .iter()
            .find(|t| t.text.contains("twelve"))
            .unwrap_or_else(|| panic!("{name}: missing 12-word cell"));
        assert!(
            cell.lines.len() >= 2,
            "{name}: expected 12-word cell to wrap at 500px, got {:?}",
            cell.lines
        );
        for line in &cell.lines {
            for token in line.split_whitespace() {
                assert!(
                    words.contains(&token),
                    "{name}: line {line:?} broke inside a word (token {token:?})"
                );
            }
        }
    }
}

#[test]
fn plain_text_keeps_its_height() {
    let (h, frame) = open_queue_row(PLAIN_MD, 500.0);
    let texts: Vec<PaintedText> = painted_texts(&h)
        .into_iter()
        .filter(|t| frame.contains(t.rect.center()))
        .collect();
    let first = texts
        .iter()
        .find(|t| t.text.contains("First line"))
        .expect("first line");
    let third = texts
        .iter()
        .find(|t| t.text.contains("Third paragraph"))
        .expect("third paragraph");
    let height = third.rect.max.y - first.rect.min.y;
    assert!(
        height > 40.0 && height < 140.0,
        "plain text height={height:.1}"
    );
}

#[test]
fn flight_card_with_table_picture() {
    let (mut h, frame) = open_flight_text(TABLE_MD, 900.0);
    common::picture(&mut h, "flight-table", Some(frame));
}

const PROSE_MD: &str = "\
## Heading two

First paragraph has `code` and **bold** words.

Second paragraph is plain.

### Heading three

1. First step
2. Second step
   - nested bullet

- A bullet

> A quote line

---

```
let x = 1;
```

Last paragraph.";

const PROSE_SNIPPETS: [&str; 13] = [
    "Heading two",
    "First paragraph",
    "Second paragraph",
    "Heading three",
    "1.",
    "First step",
    "2.",
    "Second step",
    "nested bullet",
    "A bullet",
    "A quote line",
    "let x = 1;",
    "Last paragraph",
];

const PIXELS_PER_POINT: f32 = 2.0;
const ONE_PIXEL: f32 = 1.0 / PIXELS_PER_POINT + 0.01;
const SAME_PLACE: f32 = 0.01;

struct Mark {
    circle: bool,
    coords: Vec<f32>,
}

fn drawn_marks<S>(h: &Harness<'_, S>) -> Vec<Mark> {
    fn walk(shape: &Shape, out: &mut Vec<Mark>) {
        match shape {
            Shape::LineSegment { points, .. } => out.push(Mark {
                circle: false,
                coords: vec![points[0].x, points[0].y, points[1].x, points[1].y],
            }),
            Shape::Circle(c) => out.push(Mark {
                circle: true,
                coords: vec![c.center.x, c.center.y, c.radius],
            }),
            Shape::Vec(all) => all.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = vec![];
    for clipped in &h.output().shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

fn drawn_prose(by_egui_commonmark: bool) -> (Vec<PaintedText>, Vec<Mark>) {
    let mut set_up = false;
    let mut h = Harness::builder()
        .with_size(vec2(500.0, 900.0))
        .with_pixels_per_point(PIXELS_PER_POINT)
        .build_ui_state(
            move |ui, marks: &mut CommonMarkCache| {
                if !set_up {
                    prw_ui::theme::install(ui.ctx(), &prw_ui::theme::SPRING_NIGHT);
                    prw_ui::fonts::SystemFont::install(ui.ctx());
                    set_up = true;
                }
                if by_egui_commonmark {
                    ui.scope(|ui| {
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                        ui.spacing_mut().interact_size.y =
                            ui.text_style_height(&egui::TextStyle::Body);
                        CommonMarkViewer::new().show(ui, marks, &Markdown::line_breaks(PROSE_MD));
                    });
                } else {
                    Markdown::show(ui, marks, PROSE_MD);
                }
            },
            CommonMarkCache::default(),
        );
    h.run_steps(4);
    (painted_texts(&h), drawn_marks(&h))
}

fn y_coords(circle: bool) -> &'static [usize] {
    if circle {
        &[1]
    } else {
        &[1, 3]
    }
}

#[test]
fn prose_keeps_the_places_egui_commonmark_gave_it() {
    let (old_texts, old_marks) = drawn_prose(true);
    let (new_texts, new_marks) = drawn_prose(false);
    let mut drifts: Vec<(f32, f32)> = vec![];
    let mut before = 0.0;
    for snippet in PROSE_SNIPPETS {
        let find = |texts: &[PaintedText]| {
            texts
                .iter()
                .find(|t| t.text.starts_with(snippet))
                .map_or_else(|| panic!("{snippet:?} is drawn"), |t| t.rect.min)
        };
        let (old, new) = (find(&old_texts), find(&new_texts));
        let drift = new.y - old.y;
        let expected = if snippet == "Second paragraph" {
            before + prw_ui::theme::INLINE_CODE_LINE_EXTRA
        } else {
            before
        };
        assert!(
            (old.x - new.x).abs() < SAME_PLACE && (drift - expected).abs() <= ONE_PIXEL,
            "{snippet:?} moved from {old:?} to {new:?}, expected drift {expected:.2}"
        );
        drifts.push((old.y, drift));
        before = drift;
    }
    assert_eq!(old_marks.len(), new_marks.len(), "bullets, rule and bar");
    assert!(old_marks.len() >= 4, "bullets, rule and bar are drawn");
    for old in &old_marks {
        let ys = y_coords(old.circle);
        let above = drifts
            .iter()
            .rev()
            .find(|(y, _)| *y <= old.coords[ys[0]])
            .map_or(0.0, |(_, drift)| *drift);
        assert!(
            new_marks.iter().any(|new| {
                new.circle == old.circle
                    && new.coords.len() == old.coords.len()
                    && new
                        .coords
                        .iter()
                        .zip(&old.coords)
                        .enumerate()
                        .all(|(i, (a, b))| {
                            let drift = if ys.contains(&i) { above } else { 0.0 };
                            (a - b - drift).abs() <= ONE_PIXEL
                        })
            }),
            "a mark at {:?} is not drawn at its place",
            old.coords
        );
    }
}

const CODE_MD: &str = "\
The `Sweeper` job runs after **every `release` build** and a [link with `link code`](https://example.com/x).

| Name | Note |
| --- | --- |
| `cell_code_name` | plain `second` cell |";

const NARROW_CODE_MD: &str = "\
| Kind | What it does |
| --- | --- |
| code | the `an_unbreakable_code_piece` and more words follow here |";

fn wash_boxes(h: &H, frame: Rect) -> usize {
    fn walk(shape: &Shape, wash: egui::Color32, frame: Rect, count: &mut usize) {
        match shape {
            Shape::Rect(r) if r.fill == wash && frame.contains(r.rect.center()) => *count += 1,
            Shape::Vec(all) => all.iter().for_each(|s| walk(s, wash, frame, count)),
            _ => {}
        }
    }
    let wash = prw_ui::theme::tokens(&h.ctx)
        .text
        .gamma_multiply(prw_ui::theme::CODE_WASH);
    let mut count = 0;
    for clipped in &h.output().shapes {
        walk(&clipped.shape, wash, frame, &mut count);
    }
    count
}

#[test]
fn code_in_bold_in_a_link_and_in_a_cell_has_its_box_and_shows_no_marks() {
    let (h, frame) = open_queue_row(CODE_MD, 700.0);
    for t in painted_texts(&h)
        .iter()
        .filter(|t| frame.contains(t.rect.center()))
    {
        assert!(
            !t.text.contains('`') && !t.text.contains("**"),
            "marks are drawn: {:?}",
            t.text
        );
    }
    assert_eq!(wash_boxes(&h, frame), 5, "one box for each code piece");
}

#[test]
fn a_press_on_a_link_opens_it_and_a_press_beside_it_opens_nothing() {
    let (mut h, frame) = open_queue_row(CODE_MD, 700.0);
    let line = painted_texts(&h)
        .into_iter()
        .find(|t| frame.contains(t.rect.center()) && t.text.starts_with("The Sweeper"))
        .expect("the paragraph");
    let press = |h: &mut common::H, at: egui::Pos2| {
        h.hover_at(at);
        h.step();
        for pressed in [true, false] {
            h.input_mut().events.push(egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
        }
        h.step();
        h.output()
            .platform_output
            .commands
            .iter()
            .filter_map(|cmd| match cmd {
                egui::OutputCommand::OpenUrl(open) => Some(open.url.clone()),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let y = line.rect.center().y;
    assert_eq!(
        press(&mut h, egui::pos2(line.rect.min.x + 6.0, y)),
        Vec::<String>::new()
    );
    assert_eq!(
        press(&mut h, egui::pos2(line.rect.max.x - 14.0, y)),
        vec!["https://example.com/x".to_string()]
    );
}

#[test]
fn a_code_piece_in_a_narrow_cell_stays_whole() {
    let (h, frame) = open_queue_row(NARROW_CODE_MD, 380.0);
    let cell = painted_texts(&h)
        .into_iter()
        .find(|t| frame.contains(t.rect.center()) && t.text.starts_with("the an_unbreakable"))
        .expect("the cell");
    assert!(
        cell.lines
            .iter()
            .any(|line| line.contains("an_unbreakable_code_piece")),
        "the piece is cut: {:?}",
        cell.lines
    );
    assert!(cell.lines.len() > 1, "the cell wraps at this width");
}

const PICTURE_MD: &str = "\
## What happens

The `Sweeper` job runs after **every `release` build** and writes to a [link with `docs`](https://example.com/docs).

1. Edit `crates/ui/src/theme.rs` and run `prw-dev run check` on it
2. Open the row with `Enter`: a long line that wraps around the edge of the card so that a code piece like `codespan::label` may break at the end of a row

| Kind | Where |
| --- | --- |
| `code` | `crates/ui` and the **devboard** |";

#[test]
fn inline_code_pictures() {
    let Ok(folder) = std::env::var("BOARD_PICTURES") else {
        return;
    };
    let tag = std::env::var("PICTURE_TAG").unwrap_or_else(|_| "after".into());
    let _ = folder;
    for (name, palette) in [
        ("dark", &prw_ui::theme::SPRING_NIGHT),
        ("light", &prw_ui::themes::SPRING),
    ] {
        let (mut h, _) = open_queue_row(PICTURE_MD, 760.0);
        prw_ui::theme::install(&h.ctx, palette);
        settle(&mut h);
        settle(&mut h);
        let frame = card(&h, "FEATURES QUEUE").frame;
        common::picture(&mut h, &format!("{tag}-{name}"), Some(frame));
    }
}
