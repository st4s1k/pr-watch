use egui::epaint::Shape;
use egui::{vec2, Context, FontDefinitions, FontFamily, Rect};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use prw_ui::theme::{install, Tone, SEMIBOLD, SPRING_NIGHT};
use prw_ui::usage::{figures, Figure, FigurePill};
use prw_ui::weekchart::{AxisTag, RunOut, WeekChart, WeekPlot};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

fn set_up(ctx: &Context) {
    install(ctx, &SPRING_NIGHT);
    let mut defs = FontDefinitions::default();
    let regular = defs.families[&FontFamily::Proportional].clone();
    defs.families
        .insert(FontFamily::Name(SEMIBOLD.into()), regular);
    ctx.set_fonts(defs);
}

fn sample_figures() -> Vec<Figure> {
    vec![
        Figure {
            name: "5-hour window".into(),
            value: "45 %".into(),
            tone: Tone::Plain,
            pills: vec![],
            note: "Resets 15:00".into(),
        },
        Figure {
            name: "This week".into(),
            value: "80.0 %".into(),
            tone: Tone::Plain,
            pills: vec![FigurePill {
                words: "+3.1 % ahead".into(),
                tone: Tone::Amber,
                hover: String::new(),
            }],
            note: "Resets Mon 07:00".into(),
        },
        Figure {
            name: "Calendar".into(),
            value: "76.9 %".into(),
            tone: Tone::Plain,
            pills: vec![],
            note: "of the week gone".into(),
        },
        Figure {
            name: "Runs out".into(),
            value: "Sun 18:00".into(),
            tone: Tone::Red,
            pills: vec![],
            note: "at this week's pace".into(),
        },
    ]
}

#[test]
fn figures_fit_in_one_row_when_wide_and_stack_when_narrow() {
    let names = ["5-hour window", "This week", "Calendar", "Runs out"];

    let mut wide = Harness::builder()
        .with_size(vec2(1070.0, 260.0))
        .with_context_setup(set_up)
        .build_ui(|ui| figures(ui, &sample_figures()));
    wide.run_ok();
    let row: Vec<_> = names.iter().map(|n| wide.get_by_label(n).rect()).collect();
    for pair in row.windows(2) {
        assert!(
            (pair[0].min.y - pair[1].min.y).abs() < 1.0,
            "one row: {pair:?}"
        );
        assert!(pair[0].min.x < pair[1].min.x, "x rises: {pair:?}");
    }

    let mut narrow = Harness::builder()
        .with_size(vec2(420.0, 320.0))
        .with_context_setup(set_up)
        .build_ui(|ui| figures(ui, &sample_figures()));
    narrow.run_ok();
    let col: Vec<_> = names
        .iter()
        .map(|n| narrow.get_by_label(n).rect())
        .collect();
    for pair in col.windows(2) {
        assert!(
            (pair[0].min.x - pair[1].min.x).abs() < 1.0,
            "one column: {pair:?}"
        );
        assert!(pair[0].min.y < pair[1].min.y, "y rises: {pair:?}");
    }
}

#[test]
fn week_plot_draws_series_and_reports_hover() {
    let rect = Rc::new(Cell::new(Rect::NOTHING));
    let hovered = Rc::new(RefCell::new(None));
    let rect_out = Rc::clone(&rect);
    let hovered_out = Rc::clone(&hovered);
    let mut h = Harness::builder()
        .with_size(vec2(640.0, 260.0))
        .with_context_setup(set_up)
        .build_ui(move |ui| {
            let plot = WeekPlot {
                id: "week-test",
                top: 104.0,
                week_colour: SPRING_NIGHT.amber,
                day_marks: vec![(14.3, "Tue"), (28.6, "Wed"), (42.9, "Thu")],
                lit_day: Some([14.3, 28.6]),
                staircase: vec![[0.0, 20.0], [50.0, 20.0], [50.0, 40.0], [100.0, 40.0]],
                plan_lines: vec![vec![[0.0, 0.0], [50.0, 25.0]]],
                week_line: vec![],
                quiet_from: Some(92.0),
                free_at: None,
                pause_line: vec![],
                go_on_line: vec![],
                spend: None,
                ring: None,
                extra: vec![],
                extra_label: None,
                allowed: Some([[14.3, 10.0], [28.6, 24.0]]),
                prwatch: vec![[0.0, 0.0], [40.0, 6.0]],
                builds: vec![[0.0, 0.0], [40.0, 20.0]],
                used: vec![[0.0, 0.0], [20.0, 24.0], [40.0, 48.0]],
                ahead: vec![[40.0, 48.0], [85.0, 100.0]],
                wait_dot: None,
                run_out: Some(RunOut {
                    x: 85.0,
                    label: "Sun 06:00".into(),
                }),
                lit_line: None,
                tags: vec![AxisTag {
                    words: "20 %".into(),
                    colour: SPRING_NIGHT.red,
                    y: 20.0,
                }],
            };
            let out = WeekChart::show(ui, &plot);
            rect_out.set(out.response.rect);
            *hovered_out.borrow_mut() = out.hover;
        });
    h.run_steps(2);
    let r = rect.get();
    assert!(
        r.width() > 200.0 && r.height() > 150.0,
        "non-empty chart rect: {r:?}"
    );
    h.hover_at(r.center());
    h.run_steps(2);
    let pt = hovered.borrow().expect("pointer inside plot reports hover");
    assert!(
        (0.0..=100.0).contains(&pt.x),
        "hover x in week bounds: {pt:?}"
    );
}

#[test]
fn week_plot_restores_the_prior_text_color_override() {
    let after = Rc::new(Cell::new(None));
    let after_out = Rc::clone(&after);
    let mut h = Harness::builder()
        .with_size(vec2(640.0, 260.0))
        .with_context_setup(|ctx| {
            install(ctx, &SPRING_NIGHT);
            let mut defs = FontDefinitions::default();
            let regular = defs.families[&FontFamily::Proportional].clone();
            defs.families
                .insert(FontFamily::Name(SEMIBOLD.into()), regular);
            ctx.set_fonts(defs);
        })
        .build_ui(move |ui| {
            assert_eq!(ui.visuals().override_text_color, Some(SPRING_NIGHT.text));
            let plot = WeekPlot {
                id: "week-restore",
                top: 104.0,
                week_colour: SPRING_NIGHT.amber,
                day_marks: vec![],
                lit_day: None,
                staircase: vec![],
                plan_lines: vec![],
                week_line: vec![],
                quiet_from: None,
                free_at: None,
                pause_line: vec![],
                go_on_line: vec![],
                spend: None,
                ring: None,
                extra: vec![],
                extra_label: None,
                allowed: None,
                prwatch: vec![],
                builds: vec![],
                used: vec![[0.0, 0.0], [20.0, 24.0]],
                ahead: vec![],
                wait_dot: None,
                run_out: None,
                lit_line: None,
                tags: vec![],
            };
            let _ = WeekChart::show(ui, &plot);
            after_out.set(ui.visuals().override_text_color);
        });
    h.run_steps(2);
    assert_eq!(
        after.get(),
        Some(SPRING_NIGHT.text),
        "WeekChart::show keeps the palette's text override for widgets drawn after it"
    );
}

#[test]
fn the_axis_fits_the_widest_tag() {
    let seen = Rc::new(RefCell::new(None::<(egui::Rect, Vec<egui::Rect>)>));
    let out = Rc::clone(&seen);
    let mut h = Harness::builder()
        .with_size(vec2(300.0, 260.0))
        .with_context_setup(set_up)
        .build_ui(move |ui| {
            let plot = WeekPlot {
                id: "week-axis",
                top: 104.0,
                week_colour: SPRING_NIGHT.amber,
                day_marks: vec![],
                lit_day: None,
                staircase: vec![],
                plan_lines: vec![],
                week_line: vec![],
                quiet_from: None,
                free_at: None,
                pause_line: vec![],
                go_on_line: vec![],
                spend: None,
                ring: None,
                extra: vec![],
                extra_label: None,
                allowed: None,
                prwatch: vec![],
                builds: vec![],
                used: vec![[0.0, 0.0], [20.0, 24.0]],
                ahead: vec![],
                wait_dot: None,
                run_out: None,
                lit_line: None,
                tags: vec![AxisTag {
                    words: "2.3 % until 07:00".into(),
                    colour: SPRING_NIGHT.red,
                    y: 20.0,
                }],
            };
            let shown = WeekChart::show(ui, &plot);
            *out.borrow_mut() = Some((shown.response.rect, shown.tag_rects));
        });
    h.run_steps(2);
    let (plot, tags) = seen.borrow().clone().expect("the chart drew");
    assert_eq!(tags.len(), 1);
    assert!(
        tags.iter().all(|tag| tag.max.x <= plot.left()),
        "{tags:?} left of the plot {plot:?}"
    );
}

#[test]
fn the_week_floor_label_stays_and_clears_the_first_day() {
    let mut h = Harness::builder()
        .with_size(vec2(300.0, 260.0))
        .with_context_setup(set_up)
        .build_ui(move |ui| {
            let plot = WeekPlot {
                id: "week-floor",
                top: 104.0,
                week_colour: SPRING_NIGHT.amber,
                day_marks: vec![(0.0, "Sun"), (50.0, "Wed")],
                lit_day: None,
                staircase: vec![],
                plan_lines: vec![],
                week_line: vec![],
                quiet_from: None,
                free_at: None,
                pause_line: vec![],
                go_on_line: vec![],
                spend: None,
                ring: None,
                extra: vec![],
                extra_label: None,
                allowed: None,
                prwatch: vec![],
                builds: vec![],
                used: vec![[0.0, 0.0], [20.0, 24.0]],
                ahead: vec![],
                wait_dot: None,
                run_out: None,
                lit_line: None,
                tags: vec![],
            };
            let _ = WeekChart::show(ui, &plot);
        });
    h.run_steps(2);
    let painted = |words: &str| {
        h.output()
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                Shape::Text(text) if text.galley.text() == words => {
                    Some(text.visual_bounding_rect())
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("{words} is painted"))
    };
    let (floor, day) = (painted("0 %"), painted("Sun"));
    assert!(!floor.intersects(day), "{floor:?} sits over {day:?}");
}
