use crate::common::painted::starting;
use crate::common::watching::{Seen, Watching};
use crate::common::Told;
use eframe::egui::{self, OutputCommand, Rect};
use egui_kittest::{kittest::Queryable, Harness};
use prw_ui::theme::{self, Palette};
use prw_ui::themes::SPRING;
use prw_window::draftfold::DraftFold;
use prw_window::folds::Folds;
use prw_window::ticketasks::TicketAsks;
use prw_window::tickets::DraftRef;
use serde_json::json;
use std::sync::{Arc, Mutex};

const SAMPLE_MARKDOWN: &str = "\
| Column A | Column B |
| --- | --- |
| Cell 1 | Cell 2 |

Use `retry_count` when retrying.

- First item
- Second item";

fn push_rects(shape: &egui::epaint::Shape, found: &mut Vec<(Rect, egui::Color32, egui::Stroke)>) {
    match shape {
        egui::epaint::Shape::Rect(rect) => found.push((rect.rect, rect.fill, rect.stroke)),
        egui::epaint::Shape::Vec(shapes) => {
            for inner in shapes {
                push_rects(inner, found);
            }
        }
        _ => {}
    }
}

fn recessed_boxes(shapes: &[egui::epaint::ClippedShape], palette: &Palette) -> Vec<Rect> {
    let mut rects = Vec::new();
    for clipped in shapes {
        push_rects(&clipped.shape, &mut rects);
    }
    rects
        .into_iter()
        .filter(|(_, fill, stroke)| {
            *fill == palette.well
                && stroke.color == palette.hair
                && (stroke.width - 1.0).abs() < f32::EPSILON
        })
        .map(|(rect, _, _)| rect)
        .collect()
}

fn draft_harness(
    palette: &'static Palette,
    markdown: &str,
) -> Harness<'static, (DraftRef, Folds, TicketAsks)> {
    let draft = DraftRef {
        key: "API-301".into(),
        name: "jira-comment.md".into(),
    };
    let mut folds = Folds::default();
    let fold = Folds::draft(&draft.key, &draft.name);
    folds.keep(&fold, true);

    let prw = Watching::new().0.tool_read_answers(
        "/api/tickets/draft",
        vec![Told {
            ok: true,
            body: json!({ "text": markdown }),
        }],
    );
    let mut asks = TicketAsks::default();
    asks.want_draft(&draft.key, &draft.name);
    asks.flush(&prw);
    asks.poll(&prw);

    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(520.0, 420.0))
            .with_render_cursor(false)
            .build_ui_state(
                |ui, (draft, folds, asks): &mut (DraftRef, Folds, TicketAsks)| {
                    let t = theme::tokens(ui.ctx());
                    ui.painter().rect_filled(ui.max_rect(), 0.0, t.bg);
                    DraftFold { draft }.show(ui, folds, asks);
                },
                (draft, folds, asks),
            );
    theme::install(&harness.ctx, palette);
    harness.run_steps(4);
    harness
}

#[test]
fn draft_fold_renders_formatted_markdown_for_table_code_and_list() {
    let harness = draft_harness(&theme::SPRING_NIGHT, SAMPLE_MARKDOWN);
    harness.get_by_label("Column A");
    harness.get_by_label("Column B");
    harness.get_by_label("Cell 1");
    harness.get_by_label("Cell 2");
    harness.get_by_label_contains("retry_count");
    harness.get_by_label("First item");
    harness.get_by_label("Second item");
    assert!(
        harness.query_by_label_contains("| Column A |").is_none(),
        "raw markdown table pipes should not be dumped verbatim"
    );
    assert!(
        harness.query_by_label_contains("`retry_count`").is_none(),
        "raw inline code backticks should not be dumped verbatim"
    );
    assert!(
        harness.query_by_label_contains("- First item").is_none(),
        "raw bullet prefix should not be dumped verbatim"
    );
}

#[test]
fn draft_fold_wraps_content_in_recessed_bordered_frame_in_dark_and_light_themes() {
    for (name, palette) in [("dark", &theme::SPRING_NIGHT), ("light", &SPRING)] {
        let harness = draft_harness(palette, SAMPLE_MARKDOWN);
        let boxes = recessed_boxes(&harness.output().shapes, palette);
        assert_eq!(
            boxes.len(),
            1,
            "{name}: expected 1 recessed bordered box (well fill + 1px hair stroke), got {boxes:?}"
        );
        let frame_rect = boxes[0];
        let cell_rect = harness.get_by_label("Cell 1").rect();
        assert!(
            frame_rect.contains_rect(cell_rect),
            "{name}: rendered content ({cell_rect:?}) should sit inside the recessed frame ({frame_rect:?})"
        );
        assert!(
            frame_rect.width() > 400.0,
            "{name}: recessed frame should span available width, got {}",
            frame_rect.width()
        );
    }
}

#[test]
fn draft_fold_copy_action_copies_raw_markdown() {
    let mut harness = draft_harness(&theme::SPRING_NIGHT, SAMPLE_MARKDOWN);
    harness.get_by_label("Copy").click();
    harness.step();
    let copied = harness
        .output()
        .platform_output
        .commands
        .iter()
        .find_map(|cmd| match cmd {
            OutputCommand::CopyText(text) => Some(text.as_str()),
            _ => None,
        });
    assert_eq!(copied, Some(SAMPLE_MARKDOWN));
}

#[test]
fn draft_fold_wraps_wide_table_inside_frame_without_clipping() {
    let markdown = "\
| Service component | Responsibility in pipeline | Failure recovery behaviour |
| --- | --- | --- |
| Order ingestion worker | Validates incoming payloads and writes them to the queue | Retries with exponential backoff until the dead-letter cap |";
    let harness = draft_harness(&theme::SPRING_NIGHT, markdown);
    let boxes = recessed_boxes(&harness.output().shapes, &theme::SPRING_NIGHT);
    assert_eq!(boxes.len(), 1);
    let frame = boxes[0];
    for cell in [
        "Service component",
        "Failure recovery behaviour",
        "Retries with exponential backoff until the dead-letter cap",
    ] {
        let rect = harness.get_by_label(cell).rect();
        assert!(
            rect.right() <= frame.right() + 1.0,
            "cell {cell:?} ({rect:?}) ran past frame right ({frame:?})"
        );
    }
    let wrapped = harness
        .get_by_label("Retries with exponential backoff until the dead-letter cap")
        .rect();
    assert!(
        wrapped.height() > theme::ROW,
        "wide cell should wrap across lines, height={}",
        wrapped.height()
    );
}

#[test]
fn draft_fold_renders_fenced_code_with_square_copy_code_button() {
    let markdown = "Run this:\n```sh\ncargo nextest run\n```";
    let mut harness = draft_harness(&theme::SPRING_NIGHT, markdown);
    let copy_btn = harness.get_by_label("Copy code");
    let rect = copy_btn.rect();
    assert!(
        (rect.width() - rect.height()).abs() < 0.5,
        "Copy code button should be square, got {rect:?}"
    );
    copy_btn.click();
    harness.step();
    let copied = harness
        .output()
        .platform_output
        .commands
        .iter()
        .find_map(|cmd| match cmd {
            OutputCommand::CopyText(text) => Some(text.as_str()),
            _ => None,
        });
    assert_eq!(copied, Some("cargo nextest run"));
}

#[test]
fn a_file_link_in_a_draft_opens_through_prw_and_says_when_it_could_not() {
    let plan = std::env::temp_dir().join(format!("prw-draftfold-file-{}.md", std::process::id()));
    std::fs::write(&plan, "x").unwrap();
    let draft = DraftRef {
        key: "API-301".into(),
        name: "jira-comment.md".into(),
    };
    let mut folds = Folds::default();
    folds.keep(&Folds::draft(&draft.key, &draft.name), true);
    let (prw, seen) = Watching::new();
    let prw = prw.tool_read_answers(
        "/api/tickets/draft",
        vec![Told {
            ok: true,
            body: json!({ "text": format!("[the plan](file://{})", plan.display()) }),
        }],
    );
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(520.0, 420.0))
            .build_ui_state(
                |ui, (draft, folds, asks, prw): &mut (DraftRef, Folds, TicketAsks, Watching)| {
                    DraftFold { draft }.show(ui, folds, asks);
                    asks.flush(prw);
                    asks.poll(prw);
                },
                (draft, folds, TicketAsks::default(), prw),
            );
    harness.run_steps(6);
    harness.get_by_label("the plan").click();
    harness.run_steps(4);
    assert_eq!(seen.lock().unwrap().opened, std::slice::from_ref(&plan));
    let why = prw_core::OpenError::OpenerFailed(plan).to_string();
    let held = seen
        .lock()
        .unwrap()
        .held_opens
        .pop()
        .expect("an open on its way");
    held.send(Err(why.clone())).unwrap();
    harness.run_steps(4);
    harness.get_by_label(&why);
}

const DRAFT_HEADER: &str = "Draft \u{b7} jira-comment.md";

struct Reopening {
    harness: Harness<'static, (DraftRef, Folds, TicketAsks)>,
    prw: Watching,
    seen: Arc<Mutex<Seen>>,
}

impl Reopening {
    fn new(answers: Vec<Told>) -> Reopening {
        let draft = DraftRef {
            key: "API-301".into(),
            name: "jira-comment.md".into(),
        };
        let mut folds = Folds::default();
        folds.keep(&Folds::draft(&draft.key, &draft.name), true);
        let (prw, seen) = Watching::new();
        let prw = prw.tool_read_answers("/api/tickets/draft", answers);
        let mut asks = TicketAsks::default();
        asks.want_draft(&draft.key, &draft.name);
        asks.flush(&prw);
        asks.poll(&prw);
        let mut harness =
            prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
                .with_size(egui::vec2(520.0, 420.0))
                .build_ui_state(
                    |ui, (draft, folds, asks): &mut (DraftRef, Folds, TicketAsks)| {
                        DraftFold { draft }.show(ui, folds, asks);
                    },
                    (draft, folds, asks),
                );
        harness.run_steps(4);
        Reopening { harness, prw, seen }
    }

    fn press_header(&mut self) {
        self.harness.get_by_label(DRAFT_HEADER).click();
        self.harness.run_steps(2);
        let (_, _, asks) = self.harness.state_mut();
        asks.flush(&self.prw);
        asks.poll(&self.prw);
        self.harness.run_steps(4);
    }

    fn draft_reads(&self) -> usize {
        self.seen
            .lock()
            .unwrap()
            .tool_reads
            .iter()
            .filter(|read| read.starts_with("/api/tickets/draft"))
            .count()
    }
}

#[test]
fn a_draft_that_could_not_be_read_is_read_again_when_its_fold_closes_and_opens() {
    let why = "the draft file could not be read";
    let mut reopening = Reopening::new(vec![
        Told::failed(why),
        Told {
            ok: true,
            body: json!({ "text": "Second try" }),
        },
    ]);
    reopening.harness.get_by_label(why);
    reopening.press_header();
    assert!(reopening.harness.query_by_label(why).is_none());
    assert_eq!(reopening.draft_reads(), 1);
    reopening.press_header();
    reopening.harness.get_by_label("Second try");
    assert!(reopening.harness.query_by_label(why).is_none());
    assert_eq!(reopening.draft_reads(), 2);
}

#[test]
fn a_draft_that_was_read_is_not_read_again_when_its_fold_closes_and_opens() {
    let mut reopening = Reopening::new(vec![Told {
        ok: true,
        body: json!({ "text": "First read" }),
    }]);
    reopening.harness.get_by_label("First read");
    reopening.press_header();
    assert_eq!(reopening.draft_reads(), 1);
    reopening.press_header();
    reopening.harness.get_by_label("First read");
    assert_eq!(reopening.draft_reads(), 1);
}

#[test]
fn an_opened_draft_starts_under_the_words_of_its_header() {
    let harness = draft_harness(&theme::SPRING_NIGHT, SAMPLE_MARKDOWN);
    let words = starting(&harness, "Draft").ink_left;
    let frame = recessed_boxes(&harness.output().shapes, &theme::SPRING_NIGHT)[0];
    let copy = harness.get_by_label("Copy").rect();
    for (what, left) in [("box", frame.left()), ("Copy", copy.left())] {
        assert!(
            (left - words).abs() <= 1.0,
            "the {what} starts at {left}, the header's words at {words}"
        );
    }
}
