use egui::{vec2, Color32, FontFamily};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use num_traits::ToPrimitive;
use prw_ui::parts::{code_job, cut, grid, log_box, pill, time_tail, LOG_DEFAULT};
use prw_ui::theme::{regular, semibold, Tone, BODY, CONTROL_HIGH, SMALL};
use std::rc::Rc;

fn in_a_small_room(words: &'static str) -> (bool, Harness<'static>) {
    let cut_it = Rc::new(std::cell::Cell::new(false));
    let seen = Rc::clone(&cut_it);
    let mut h = Harness::builder()
        .with_size(vec2(90.0, 30.0))
        .build_ui(move |ui| {
            seen.set(cut(ui, words, regular(BODY), Color32::WHITE).1);
        });
    h.run();
    (cut_it.get(), h)
}

#[test]
fn a_time_at_the_end_stays_whole_in_a_small_room_and_a_note_without_one_is_cut() {
    let (was_cut, h) = in_a_small_room("Queued, last 14:41");
    assert!(was_cut);
    assert!(
        h.query_by_label("14:41").is_some(),
        "the time is a label of its own, whole"
    );
    let (was_cut, h) = in_a_small_room("at this week's pace and a good deal more");
    assert!(was_cut);
    assert!(h
        .query_by_label("at this week's pace and a good deal more")
        .is_some());
}

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "macOS only: needs a GPU")]
fn a_small_grid_paints_no_stripe_on_its_second_row() {
    let mut h = Harness::builder()
        .with_size(vec2(160.0, 120.0))
        .build_ui(|ui| {
            grid(ui, "three rows", 2, |ui| {
                for _ in 0..3 {
                    ui.allocate_space(vec2(60.0, 0.0));
                    ui.allocate_space(vec2(60.0, 0.0));
                    ui.end_row();
                }
            });
        });
    h.run();
    let img = h.render().expect("render");
    let band = |n: f32| (CONTROL_HIGH * (n + 0.5)).to_u32().unwrap_or_default() + 8;
    let ground = *img.get_pixel(20, band(0.0));
    assert_eq!(*img.get_pixel(20, band(2.0)), ground);
    let mid = band(1.0);
    for x in 10..100 {
        assert_eq!(
            *img.get_pixel(x, mid),
            ground,
            "row 2 at x={x} is not the ground colour: a stripe"
        );
    }
}

#[test]
fn time_tail_finds_the_time_and_its_day() {
    fn tail(w: &str) -> Option<&str> {
        time_tail(w).map(|at| &w[at..])
    }
    assert_eq!(tail("Queued, last 14:41"), Some("14:41"));
    assert_eq!(tail("Resets Mon 07:00"), Some("Mon 07:00"));
    assert_eq!(tail("yesterday 14:41"), Some("yesterday 14:41"));
    assert_eq!(tail("26 Sept 14:41"), Some("26 Sept 14:41"));
    assert_eq!(tail("Thu 4 Oct 07:00"), Some("Thu 4 Oct 07:00"));
    assert_eq!(tail("(out till 07:26)"), Some("07:26)"));
    assert_eq!(tail("Resets 26 Sept"), Some("26 Sept"));
    assert_eq!(tail("Resets Thu 4 Oct"), Some("Thu 4 Oct"));
    assert_eq!(tail("(back 26 Sept)"), Some("26 Sept)"));
    assert_eq!(tail("at this week's pace"), None);
    assert_eq!(tail("12 waiting"), None);
    assert_eq!(tail(""), None);
}

#[test]
fn a_backtick_text_is_code_with_no_marks() {
    let seen = Rc::new(std::cell::RefCell::new(None));
    let out = Rc::clone(&seen);
    let mut h = Harness::builder()
        .with_size(vec2(200.0, 30.0))
        .build_ui(move |ui| {
            *out.borrow_mut() = Some(code_job("the `prw` row", regular(BODY), Color32::WHITE, ui));
        });
    h.run();
    let job = seen.borrow_mut().take().unwrap();
    assert_eq!(job.text(), "the prw row");
    assert_eq!(job.marks(), [false, true, false]);
}

#[test]
fn a_backtick_text_that_fits_shows_no_tip_and_a_cut_one_shows_one() {
    let tips = |width: f32| {
        let mut h = Harness::builder()
            .with_size(vec2(width, 60.0))
            .build_ui(|ui| {
                cut(
                    ui,
                    "the `prw` row of a long title",
                    regular(BODY),
                    Color32::WHITE,
                );
            });
        h.run();
        h.get_by_label("the prw row of a long title").hover();
        h.run();
        h.run();
        h.query_all_by_label("the prw row of a long title").count()
    };
    assert_eq!(tips(400.0), 1, "fits: the text alone, no tip");
    assert_eq!(tips(90.0), 2, "cut: the label and one tip");
}

#[test]
fn an_odd_backtick_stays_plain_and_a_lone_run_still_draws() {
    let job_of = |words: &'static str| {
        let seen = Rc::new(std::cell::RefCell::new(None));
        let out = Rc::clone(&seen);
        let mut h = Harness::builder()
            .with_size(vec2(200.0, 30.0))
            .build_ui(move |ui| {
                *out.borrow_mut() = Some(code_job(words, regular(BODY), Color32::WHITE, ui));
            });
        h.run();
        let job = seen.borrow_mut().take().unwrap();
        job
    };
    let job = job_of("a `b` c `d");
    assert_eq!(job.text(), "a b c `d");
    assert_eq!(job.marks().iter().filter(|code| **code).count(), 1);
    assert_eq!(job_of("```").text(), "`");
}

#[test]
fn a_cut_backtick_text_keeps_its_time() {
    let mut h = Harness::builder()
        .with_size(vec2(110.0, 30.0))
        .build_ui(|ui| {
            cut(
                ui,
                "the `prw` row of a long title 14:41",
                regular(BODY),
                Color32::WHITE,
            );
        });
    h.run();
    assert!(h.query_by_label("14:41").is_some(), "the time stays whole");
}

#[test]
fn inline_text_advances_to_a_new_line_on_newline() {
    use prw_ui::inline::{InlineText, Piece};
    let measure = |pieces: Vec<Piece>| {
        let rect = Rc::new(std::cell::Cell::new(egui::Rect::NOTHING));
        let out = Rc::clone(&rect);
        let mut h = Harness::builder()
            .with_size(vec2(400.0, 120.0))
            .build_ui(move |ui| {
                out.set(InlineText::draw(ui, &pieces, Color32::WHITE).rect);
            });
        h.run();
        rect.get()
    };

    let single = measure(vec![Piece::Text("First line Second line".into())]);
    let multi = measure(vec![Piece::Text("First line\nSecond line".into())]);

    assert!(
        multi.height() > single.height() * 1.5,
        "newline must produce two rows: single={:?}, multi={:?}",
        single.size(),
        multi.size()
    );
    assert!(
        multi.width() < single.width() * 0.75,
        "text after newline must start on the next line, not next to the first line: single={:?}, multi={:?}",
        single.size(),
        multi.size()
    );
}

#[test]
fn a_line_break_after_a_wrapped_wide_piece_adds_no_empty_row() {
    use prw_ui::inline::{InlineText, Piece};
    let measure = |pieces: Vec<Piece>| {
        let rect = Rc::new(std::cell::Cell::new(egui::Rect::NOTHING));
        let out = Rc::clone(&rect);
        let mut h = Harness::builder()
            .with_size(vec2(200.0, 300.0))
            .build_ui(move |ui| {
                out.set(InlineText::draw(ui, &pieces, Color32::WHITE).rect);
            });
        h.run();
        rect.get()
    };
    let wide = "a".repeat(120);
    let broken = measure(vec![Piece::Code(wide.clone()), Piece::Text("\nx".into())]);
    let alone = measure(vec![Piece::Code(wide)]);
    let row = measure(vec![Piece::Text("x".into())]).height();
    assert!(
        (broken.height() - alone.height() - row).abs() < 2.0,
        "one row for the line break: {} after {} with a row of {row}",
        broken.height(),
        alone.height()
    );
}

fn drawn_log(count: usize) -> (egui::Rect, Harness<'static>) {
    let lines: Vec<String> = (1..=count).map(|n| format!("log line {n}")).collect();
    let rect = Rc::new(std::cell::Cell::new(egui::Rect::NOTHING));
    let seen = Rc::clone(&rect);
    let mut h = Harness::builder()
        .with_size(vec2(400.0, 900.0))
        .build_ui(move |ui| {
            let mut high = LOG_DEFAULT;
            seen.set(log_box(ui, "log", &lines, &mut high, false, false));
        });
    h.run();
    (rect.get(), h)
}

#[test]
fn a_short_logs_area_ends_at_its_last_line() {
    let (area, h) = drawn_log(7);
    let first = h.get_by_label("log line 1").rect();
    let last = h.get_by_label("log line 7").rect();
    let rows = last.max.y - first.min.y;
    assert!(
        (area.height() - rows).abs() <= 1.0,
        "the area is {} high, its 7 rows are {rows}",
        area.height()
    );
}

#[test]
fn a_long_logs_area_has_the_given_height() {
    let (area, _h) = drawn_log(100);
    assert!(
        (area.height() - LOG_DEFAULT).abs() <= 1.0,
        "the area is {} high",
        area.height()
    );
}

fn set_up_semibold(ctx: &egui::Context) {
    let mut defs = egui::FontDefinitions::default();
    let regular = defs.families[&FontFamily::Proportional].clone();
    defs.families
        .insert(FontFamily::Name(prw_ui::theme::SEMIBOLD.into()), regular);
    ctx.set_fonts(defs);
}

#[test]
fn pill_adds_vertical_padding() {
    let heights = Rc::new(std::cell::Cell::new((0.0_f32, 0.0_f32)));
    let out = Rc::clone(&heights);
    let mut h = Harness::builder()
        .with_size(vec2(200.0, 60.0))
        .build_ui(move |ui| {
            set_up_semibold(ui.ctx());
            let text_h = ui
                .painter()
                .layout_no_wrap("Ready to approve".into(), semibold(SMALL), Color32::WHITE)
                .size()
                .y;
            let rect = pill(ui, "Ready to approve", Tone::Green, false).rect;
            out.set((rect.height(), text_h));
        });
    h.run();
    let (pill_h, text_h) = heights.get();
    assert!(
        pill_h >= text_h + 4.0,
        "pill height {pill_h} must be at least text height {text_h} + 4.0"
    );
}

#[test]
fn sidebar_badges_leave_breathing_room_and_fit_multi_digit_counts() {
    use prw_ui::stripebutton::StripeButton;
    use prw_ui::theme::{BADGE_PAD_X, BADGE_SIDE, BADGE_TEXT, TOOL_BUTTON};

    let mut h = Harness::builder()
        .with_size(vec2(200.0, 60.0))
        .build_ui(|ui| {
            set_up_semibold(ui.ctx());
            let icon_box =
                egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(TOOL_BUTTON));
            let label_left = StripeButton::label_left(icon_box);
            for count in ["3", "11", "27", "99"] {
                let badge = StripeButton::badge_rect(ui, icon_box, count);
                let text_w = ui
                    .painter()
                    .layout_no_wrap(count.into(), semibold(BADGE_TEXT), Color32::WHITE)
                    .size()
                    .x;
                assert!(
                    badge.width() >= (text_w + BADGE_PAD_X).max(BADGE_SIDE) - 0.01,
                    "badge {count} width {} too narrow for text {text_w}",
                    badge.width()
                );
                let gap = label_left - badge.right();
                assert!(
                    gap >= 4.0,
                    "badge {count} leaves only {gap} px before label (badge right {}, label left {label_left})",
                    badge.right()
                );
            }
            let wide = StripeButton::badge_rect(ui, icon_box, "27");
            assert!(
                wide.width() > BADGE_SIDE,
                "2-digit badge width {} should expand beyond {BADGE_SIDE}",
                wide.width()
            );
        });
    h.run();
}

#[test]
fn a_cut_text_with_code_stays_one_row_in_its_room_and_keeps_its_time() {
    let measure = |words: &'static str| {
        let rect = Rc::new(std::cell::Cell::new(egui::Rect::NOTHING));
        let out = Rc::clone(&rect);
        let mut h = Harness::builder()
            .with_size(vec2(110.0, 60.0))
            .build_ui(move |ui| {
                out.set(cut(ui, words, regular(BODY), Color32::WHITE).0.rect);
            });
        h.run();
        (rect.get(), h.query_by_label("14:41").is_some())
    };
    let (with, kept) = measure("a long `prw` title cut in a small room 14:41");
    let (without, _) = measure("a long prw title cut in a small room 14:41");
    assert!(kept, "the time stays whole");
    assert_eq!(with.height(), without.height(), "one row, as without code");
    assert!(with.width() <= 110.0, "inside its room: {}", with.width());
}
