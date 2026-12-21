use egui::epaint::Shape;
use egui::{vec2, Context, FontDefinitions, FontFamily, Rect};
use egui_kittest::kittest::Queryable;
use prw_ui::theme::{install, Tone, SEMIBOLD, SPRING_NIGHT};
use prw_ui::usage::{figures, Figure, FigurePill};
use prw_ui::weekchart::{AxisTag, RunOut, SpendBand, WeekChart, WeekPlot, WindowLimit};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

fn set_up(ctx: &Context) {
    install(ctx, &SPRING_NIGHT);
    let mut defs = FontDefinitions::default();
    let regular = defs.families[&FontFamily::Proportional].clone();
    defs.families
        .insert(FontFamily::Name(SEMIBOLD.into()), regular);
    ctx.set_fonts(defs);
    egui_extras::install_image_loaders(ctx);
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

    let mut wide = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
        .with_size(vec2(1070.0, 260.0))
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

    let mut narrow = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
        .with_size(vec2(420.0, 320.0))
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
    let mut h = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
        .with_size(vec2(640.0, 260.0))
        .build_ui(move |ui| {
            let plot = WeekPlot {
                id: "week-test",
                top: 104.0,
                week_colour: SPRING_NIGHT.amber,
                day_marks: vec![(14.3, "Tue"), (28.6, "Wed"), (42.9, "Thu")],
                lit_day: Some([14.3, 28.6]),
                staircase: vec![[0.0, 20.0], [50.0, 20.0], [50.0, 40.0], [100.0, 40.0]],
                daily_ladder: vec![],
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
                five_h_limit: None,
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
    let mut h = prw_ui::kit_harness::builder(&SPRING_NIGHT, |ctx| {
        let mut defs = FontDefinitions::default();
        let regular = defs.families[&FontFamily::Proportional].clone();
        defs.families
            .insert(FontFamily::Name(SEMIBOLD.into()), regular);
        ctx.set_fonts(defs);
    })
    .with_size(vec2(640.0, 260.0))
    .build_ui(move |ui| {
        assert_eq!(ui.visuals().override_text_color, Some(SPRING_NIGHT.text));
        let plot = WeekPlot {
            id: "week-restore",
            top: 104.0,
            week_colour: SPRING_NIGHT.amber,
            day_marks: vec![],
            lit_day: None,
            staircase: vec![],
            daily_ladder: vec![],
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
            five_h_limit: None,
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
    let mut h = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
        .with_size(vec2(300.0, 260.0))
        .build_ui(move |ui| {
            let plot = WeekPlot {
                id: "week-axis",
                top: 104.0,
                week_colour: SPRING_NIGHT.amber,
                day_marks: vec![],
                lit_day: None,
                staircase: vec![],
                daily_ladder: vec![],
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
                five_h_limit: None,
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
    let mut h = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
        .with_size(vec2(300.0, 260.0))
        .build_ui(move |ui| {
            let plot = WeekPlot {
                id: "week-floor",
                top: 104.0,
                week_colour: SPRING_NIGHT.amber,
                day_marks: vec![(0.0, "Sun"), (50.0, "Wed")],
                lit_day: None,
                staircase: vec![],
                daily_ladder: vec![],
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
                five_h_limit: None,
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

fn picture_case_plot(id: &'static str) -> WeekPlot {
    WeekPlot {
        id,
        top: 104.0,
        week_colour: SPRING_NIGHT.amber,
        day_marks: vec![
            (14.2, "Mon"),
            (28.5, "Tue"),
            (42.8, "Wed"),
            (57.1, "Thu"),
            (71.4, "Fri"),
            (85.6, "Sat"),
            (99.9, "Sun"),
        ],
        lit_day: None,
        staircase: vec![[0.0, 13.0], [14.2, 13.0]],
        daily_ladder: vec![],
        plan_lines: vec![],
        week_line: vec![[0.0, 0.0], [100.0, 100.0]],
        quiet_from: None,
        free_at: None,
        pause_line: vec![[0.0, 13.2], [14.2, 13.2]],
        go_on_line: vec![],
        spend: Some(SpendBand {
            base: vec![[0.0, 0.0], [10.0, 8.0]],
            top: vec![[0.0, 5.0], [10.0, 13.0]],
            label: "+5 %".into(),
            end: None,
        }),
        ring: None,
        extra: vec![],
        extra_label: None,
        allowed: None,
        prwatch: vec![],
        builds: vec![],
        used: vec![[0.0, 0.0], [10.0, 12.0]],
        ahead: vec![],
        wait_dot: None,
        run_out: None,
        five_h_limit: None,
        lit_line: None,
        tags: vec![
            AxisTag {
                words: "13.2 %".into(),
                colour: SPRING_NIGHT.amber,
                y: 13.2,
            },
            AxisTag {
                words: "4.9 % until 00:06".into(),
                colour: SPRING_NIGHT.builds,
                y: 13.8,
            },
            AxisTag {
                words: "13.0 %".into(),
                colour: SPRING_NIGHT.red,
                y: 13.0,
            },
        ],
    }
}

fn painted_texts(h: &egui_kittest::Harness<'_>, wanted: &[&str]) -> Vec<(String, Rect)> {
    h.output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Text(text) => {
                let words = text.galley.text();
                wanted
                    .contains(&words)
                    .then(|| (words.to_string(), text.visual_bounding_rect()))
            }
            _ => None,
        })
        .collect()
}

fn assert_pairwise_disjoint(labels: &[(String, Rect)]) {
    for (i, (a_words, a_rect)) in labels.iter().enumerate() {
        for (b_words, b_rect) in &labels[i + 1..] {
            assert!(
                !a_rect.intersects(*b_rect),
                "{a_words:?} ({a_rect:?}) intersects {b_words:?} ({b_rect:?})"
            );
        }
    }
}

#[test]
fn week_chart_picture_case_idle_has_no_overlapping_labels() {
    let seen = Rc::new(RefCell::new(None::<(Rect, Vec<Rect>)>));
    let out = Rc::clone(&seen);
    let mut h = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(320.0, 260.0))
        .build_ui(move |ui| {
            let plot = picture_case_plot("week-picture-idle");
            let shown = WeekChart::show(ui, &plot);
            *out.borrow_mut() = Some((shown.response.rect, shown.tag_rects));
        });
    h.run_steps(2);
    let (plot_rect, tag_rects) = seen.borrow().clone().expect("the chart drew");
    assert_eq!(tag_rects.len(), 3);
    assert!(
        tag_rects.iter().all(|r| r.max.x <= plot_rect.left()),
        "{tag_rects:?} left of {plot_rect:?}"
    );
    let labels = painted_texts(
        &h,
        &[
            "13.2 %",
            "4.9 % until 00:06",
            "13.0 %",
            "0 %",
            "50 %",
            "100 %",
            "+5 %",
        ],
    );
    for required in ["13.2 %", "4.9 % until 00:06", "13.0 %"] {
        assert!(
            labels.iter().any(|(w, _)| w == required),
            "missing tag {required:?} in {labels:?}"
        );
    }
    assert_pairwise_disjoint(&labels);
}

#[test]
fn week_chart_hover_pins_its_label_and_tags_step_aside() {
    let seen = Rc::new(RefCell::new(None::<(Rect, Option<egui_plot::PlotPoint>)>));
    let out = Rc::clone(&seen);
    let mut h = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(320.0, 260.0))
        .build_ui(move |ui| {
            let plot = picture_case_plot("week-picture-hover");
            let shown = WeekChart::show(ui, &plot);
            *out.borrow_mut() = Some((shown.response.rect, shown.hover));
        });
    h.run_steps(2);
    let plot_rect = seen.borrow().expect("the chart drew").0;
    let pointer_y = plot_rect.bottom() - plot_rect.height() * 0.16;
    h.hover_at(egui::pos2(plot_rect.center().x, pointer_y));
    h.run_steps(2);
    let hovered = seen.borrow().unwrap().1.expect("hover reported");
    let hover_words = WeekChart::percent(hovered.y.max(0.0));
    let wanted = [
        hover_words.as_str(),
        "13.2 %",
        "4.9 % until 00:06",
        "13.0 %",
        "0 %",
        "50 %",
        "100 %",
        "+5 %",
    ];
    let labels = painted_texts(&h, &wanted);
    let hover_rect = labels.iter().find(|(w, _)| w == &hover_words).map_or_else(
        || panic!("missing hover label {hover_words:?} in {labels:?}"),
        |(_, r)| *r,
    );
    assert!(
        (hover_rect.center().y - pointer_y).abs() <= 2.0,
        "hover label y {} drifted from pointer y {pointer_y}",
        hover_rect.center().y
    );
    for required in ["13.2 %", "4.9 % until 00:06", "13.0 %"] {
        assert!(
            labels.iter().any(|(w, _)| w == required),
            "missing tag {required:?} in {labels:?}"
        );
    }
    assert_pairwise_disjoint(&labels);
}

#[test]
fn week_chart_tags_near_floor_stack_upward_in_order() {
    let seen = Rc::new(RefCell::new(None::<Rect>));
    let out = Rc::clone(&seen);
    let mut h = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(300.0, 260.0))
        .build_ui(move |ui| {
            let mut plot = picture_case_plot("week-floor-stack");
            plot.spend = None;
            plot.tags = vec![
                AxisTag {
                    words: "5.0 %".into(),
                    colour: SPRING_NIGHT.builds,
                    y: 5.0,
                },
                AxisTag {
                    words: "3.0 %".into(),
                    colour: SPRING_NIGHT.amber,
                    y: 3.0,
                },
                AxisTag {
                    words: "1.0 %".into(),
                    colour: SPRING_NIGHT.red,
                    y: 1.0,
                },
            ];
            let shown = WeekChart::show(ui, &plot);
            *out.borrow_mut() = Some(shown.response.rect);
        });
    h.run_steps(2);
    let plot_rect = seen.borrow().expect("the chart drew");
    let labels = painted_texts(&h, &["5.0 %", "3.0 %", "1.0 %", "0 %", "50 %", "100 %"]);
    let rect_of = |w: &str| {
        labels
            .iter()
            .find(|(k, _)| k == w)
            .map_or_else(|| panic!("missing {w:?} in {labels:?}"), |(_, r)| *r)
    };
    let (r5, r3, r1) = (rect_of("5.0 %"), rect_of("3.0 %"), rect_of("1.0 %"));
    assert!(
        r1.max.y <= plot_rect.bottom() + 0.5,
        "lowest tag {r1:?} passes floor {}",
        plot_rect.bottom()
    );
    assert!(
        r5.center().y < r3.center().y && r3.center().y < r1.center().y,
        "order broken: 5={r5:?}, 3={r3:?}, 1={r1:?}"
    );
    assert_pairwise_disjoint(&labels);
}

#[test]
fn week_chart_drops_last_day_label_that_clips_right_edge() {
    let seen = Rc::new(RefCell::new(None::<Rect>));
    let out = Rc::clone(&seen);
    let mut h = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(300.0, 260.0))
        .build_ui(move |ui| {
            let mut plot = picture_case_plot("week-right-day");
            plot.tags = vec![];
            plot.spend = None;
            let shown = WeekChart::show(ui, &plot);
            *out.borrow_mut() = Some(shown.response.rect);
        });
    h.run_steps(2);
    let plot_rect = seen.borrow().expect("the chart drew");
    for (_, rect) in painted_texts(&h, &["Sun"]) {
        assert!(
            rect.max.x <= plot_rect.right() + 0.5,
            "last day label {rect:?} clips right edge {}",
            plot_rect.right()
        );
    }
}

#[test]
fn chart_pick_day_chart_five_hour_chart_and_gate_controls_render_collision_free_at_narrow_and_wide()
{
    use prw_ui::collision::{assert_no_collisions, watch};
    use prw_ui::daychart::{DayChart, DayClip, DayHour, DayPlot, DayTotals};
    use prw_ui::fivehourchart::{FiveHourChart, FiveHourPlot};
    use prw_ui::gatecontrols::{GateControls, GateSpec, GateUnit};
    use prw_ui::usage::chart_pick;

    let picked = Rc::new(Cell::new(None::<&'static str>));
    let picked_out = Rc::clone(&picked);
    let mut pick_h = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
        .with_size(vec2(420.0, 120.0))
        .build_ui(move |ui| {
            if let Some(p) = chart_pick(ui, "Week", true) {
                picked_out.set(Some(p));
            }
        });
    pick_h.run_steps(2);
    pick_h.get_by_label("5h").click();
    pick_h.run_steps(2);
    assert_eq!(picked.get(), Some("5h"));

    for width in [420.0_f32, 960.0_f32] {
        let hours = [
            DayHour {
                hour: 8,
                total: 3.0,
                builds: 0.0,
                prwatch: 1.0,
                sessions: 2.0,
            },
            DayHour {
                hour: 9,
                total: 2.0,
                builds: 0.0,
                prwatch: 0.5,
                sessions: 1.5,
            },
        ];
        let ticks = [
            "09:00".into(),
            "10:00".into(),
            "11:00".into(),
            "12:00".into(),
            "13:00".into(),
            "14:00".into(),
        ];
        let mut h = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
            .with_size(vec2(width, 900.0))
            .build_ui(move |ui| {
                watch(ui.ctx());
                let _ = chart_pick(ui, "Day", true);
                let day = DayPlot {
                    id: "usage-day-test",
                    title: "Wed 4",
                    prev: Some("Tue"),
                    next: Some("Thu"),
                    start_hour: 0,
                    start_min: 0,
                    end_day: "Thu",
                    end_hour: 0,
                    end_min: 0,
                    from: 28.5,
                    to: 42.8,
                    base: 0.0,
                    floor: 8.0,
                    high: 28.0,
                    week_colour: SPRING_NIGHT.green,
                    used: &[[28.5, 10.0], [36.0, 15.0], [42.8, 20.0]],
                    builds: &[],
                    prwatch: &[[28.5, 4.0], [36.0, 6.0], [42.8, 8.0]],
                    calendar: &[[28.5, 28.5], [42.8, 42.8]],
                    allowed: &[[28.5, 10.0], [42.8, 24.0]],
                    pause: &[[28.5, 22.0], [42.8, 26.0]],
                    go_on: &[[28.5, 17.0], [42.8, 21.0]],
                    steps: &[],
                    zig: &[],
                    extra: &[],
                    extra_label: None,
                    cross: None,
                    room: None,
                    hours: &hours,
                    totals: Some(DayTotals {
                        total: 10.0,
                        prwatch: 4.0,
                        sessions: 6.0,
                        max_total: 3.0,
                        max_prwatch: 1.0,
                        max_sessions: 2.0,
                    }),
                    active_5h: Some(DayClip {
                        x0: 35.0,
                        x1: 38.0,
                        left_in: true,
                        right_in: true,
                        used: 44.0,
                    }),
                    five_h_ladder: &[],
                    five_h_label: None,
                    lit_line: None,
                    show_gate_legend: true,
                    note: "The week allowed 14.0 % that day.",
                };
                let _ = DayChart::show(ui, &day);
                let fh = FiveHourPlot {
                    id: "usage-5h-test",
                    start_ms: 0,
                    now_h: 2.5,
                    used: 44.0,
                    pace_now: 50.0,
                    reset_hm: "14:00",
                    ticks: &ticks,
                    used_pts: &[[0.0, 0.0], [2.5, 44.0]],
                    builds_pts: &[],
                    prwatch_pts: &[[0.0, 0.0], [2.5, 16.0]],
                    has_split: true,
                    summary: "44 % of 5h window used · 6 % under 5h pace · Resets 14:00",
                };
                let _ = FiveHourChart::show(ui, &fh);
                let specs = [
                    GateSpec {
                        key: "points",
                        line_key: Some("pause"),
                        value: 10.0,
                        lo: -50.0,
                        hi: 50.0,
                        step: 1.0,
                        unit: GateUnit::Pct,
                        label: "Ahead at most",
                        hover: "Ahead",
                        note: "pause at 52 %".into(),
                        then: None,
                        bad: None,
                        read_only: false,
                        amber: false,
                    },
                    GateSpec {
                        key: "corner",
                        line_key: Some("pause"),
                        value: 1.0,
                        lo: 0.0,
                        hi: 10.0,
                        step: 0.1,
                        unit: GateUnit::None,
                        label: "Corner",
                        hover: "Corner",
                        note: "".into(),
                        then: None,
                        bad: None,
                        read_only: false,
                        amber: false,
                    },
                ];
                let _ = GateControls::grid(ui, "usage-gate-test", &specs);
            });
        h.run_steps(2);
        assert_no_collisions(
            &h.ctx,
            &h.output().shapes,
            Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 900.0)),
        );
    }
}

#[test]
fn partial_day_renders_only_its_hours_starting_from_start_hour() {
    use prw_ui::collision::{assert_no_collisions, watch};
    use prw_ui::daychart::{DayChart, DayHour, DayPlot, DayTotals};

    let hours: Vec<DayHour> = (0..15)
        .map(|hour| DayHour {
            hour,
            total: 1.0,
            builds: 0.0,
            prwatch: 0.4,
            sessions: 0.6,
        })
        .collect();
    let mut h = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
        .with_size(vec2(540.0, 420.0))
        .build_ui(move |ui| {
            watch(ui.ctx());
            let day = DayPlot {
                id: "usage-partial-day-test",
                title: "Tue 3",
                prev: None,
                next: Some("Wed"),
                start_hour: 9,
                start_min: 0,
                end_day: "Wed",
                end_hour: 0,
                end_min: 0,
                from: 0.0,
                to: 8.928,
                base: 0.0,
                floor: 10.0,
                high: 30.0,
                week_colour: SPRING_NIGHT.green,
                used: &[[0.0, 12.0], [8.928, 27.0]],
                builds: &[],
                prwatch: &[[0.0, 4.0], [8.928, 10.0]],
                calendar: &[[0.0, 0.0], [8.928, 8.928]],
                allowed: &[[0.0, 12.0], [8.928, 20.0]],
                pause: &[],
                go_on: &[],
                steps: &[],
                zig: &[],
                extra: &[],
                extra_label: None,
                cross: None,
                room: None,
                hours: &hours,
                totals: Some(DayTotals {
                    total: 15.0,
                    prwatch: 6.0,
                    sessions: 9.0,
                    max_total: 1.0,
                    max_prwatch: 0.4,
                    max_sessions: 0.6,
                }),
                active_5h: None,
                five_h_ladder: &[],
                five_h_label: None,
                lit_line: None,
                show_gate_legend: true,
                note: "Partial day.",
            };
            let _ = DayChart::show(ui, &day);
        });
    h.run_steps(2);
    assert_no_collisions(
        &h.ctx,
        &h.output().shapes,
        Rect::from_min_size(egui::Pos2::ZERO, vec2(540.0, 420.0)),
    );
}

#[test]
fn day_chart_builds_band_legend_and_hover_are_optional() {
    use prw_ui::daychart::{DayChart, DayHour, DayPlot};

    let run_case = |with_builds: bool| {
        let plot_rect = Rc::new(Cell::new(Rect::NOTHING));
        let plot_rect_out = Rc::clone(&plot_rect);
        let hours = vec![DayHour {
            hour: 0,
            total: 4.0,
            builds: if with_builds { 1.5 } else { 0.0 },
            prwatch: 1.0,
            sessions: 1.5,
        }];
        let mut h = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
            .with_size(vec2(640.0, 400.0))
            .build_ui(move |ui| {
                ui.ctx()
                    .global_style_mut(|s| s.interaction.tooltip_delay = 0.0);
                let builds: &[[f64; 2]] = if with_builds {
                    &[[0.0, 0.0], [10.0, 1.5]]
                } else {
                    &[]
                };
                let day = DayPlot {
                    id: if with_builds {
                        "day-with-builds"
                    } else {
                        "day-no-builds"
                    },
                    title: "Mon 2",
                    prev: None,
                    next: None,
                    start_hour: 7,
                    start_min: 0,
                    end_day: "Tue",
                    end_hour: 7,
                    end_min: 0,
                    from: 0.0,
                    to: 14.2857,
                    base: 0.0,
                    floor: 0.0,
                    high: 10.0,
                    week_colour: SPRING_NIGHT.green,
                    used: &[[0.0, 0.0], [10.0, 4.0]],
                    builds,
                    prwatch: &[[0.0, 0.0], [10.0, 2.5]],
                    calendar: &[[0.0, 0.0], [14.2857, 14.2857]],
                    allowed: &[[0.0, 0.0], [14.2857, 14.2857]],
                    pause: &[],
                    go_on: &[],
                    steps: &[],
                    zig: &[],
                    extra: &[],
                    extra_label: None,
                    cross: None,
                    room: None,
                    hours: &hours,
                    totals: None,
                    active_5h: None,
                    five_h_ladder: &[],
                    five_h_label: None,
                    lit_line: None,
                    show_gate_legend: false,
                    note: "",
                };
                let out = DayChart::show(ui, &day);
                plot_rect_out.set(out.response.rect);
            });
        h.run_steps(2);
        let legend_has_builds = h.query_by_label("Builds").is_some();
        h.hover_at(plot_rect.get().center());
        h.run_steps(2);
        let builds_count = h.query_all_by_label("Builds").count();
        (legend_has_builds, builds_count)
    };

    let (has_legend, hover_count) = run_case(true);
    assert!(has_legend, "Builds swatch shown when builds series given");
    assert!(
        hover_count >= 2,
        "Builds shown in both legend and hover tip: {hover_count}"
    );

    let (no_legend, no_hover) = run_case(false);
    assert!(!no_legend, "no Builds swatch when builds series empty");
    assert_eq!(no_hover, 0, "no Builds in legend or hover when empty");
}

#[test]
fn day_chart_builds_stop_extra_cross_and_room_follow_inputs() {
    use prw_ui::daychart::{DayChart, DayPlot, DayRoom};

    let run_case = |with_extras: bool, step_y: f64| {
        let mut h = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
            .with_size(vec2(640.0, 400.0))
            .build_ui(move |ui| {
                let steps: &[[f64; 2]] = if with_extras {
                    &[[0.0, step_y], [14.2857, step_y]]
                } else {
                    &[]
                };
                let extra: &[[f64; 2]] = if with_extras {
                    &[[0.0, 3.0], [14.2857, 6.0]]
                } else {
                    &[]
                };
                let day = DayPlot {
                    id: if with_extras {
                        "day-extras-on"
                    } else {
                        "day-extras-off"
                    },
                    title: "Mon 2",
                    prev: None,
                    next: None,
                    start_hour: 7,
                    start_min: 0,
                    end_day: "Tue",
                    end_hour: 7,
                    end_min: 0,
                    from: 0.0,
                    to: 14.2857,
                    base: 0.0,
                    floor: 0.0,
                    high: 10.0,
                    week_colour: SPRING_NIGHT.green,
                    used: &[[0.0, 0.0], [7.0, 4.0]],
                    builds: &[],
                    prwatch: &[],
                    calendar: &[[0.0, 0.0], [14.2857, 14.2857]],
                    allowed: &[[0.0, 0.0], [14.2857, 14.2857]],
                    pause: &[],
                    go_on: &[],
                    steps,
                    zig: &[],
                    extra,
                    extra_label: with_extras.then_some("Sonnet"),
                    cross: with_extras.then_some([12.0, 10.0]),
                    room: with_extras.then_some(DayRoom {
                        running: 0.5,
                        cost: 1.5,
                        fits: false,
                        ring: Some([10.0, 6.0]),
                    }),
                    hours: &[],
                    totals: None,
                    active_5h: None,
                    five_h_ladder: &[],
                    five_h_label: None,
                    lit_line: None,
                    show_gate_legend: false,
                    note: "",
                };
                let _ = DayChart::show(ui, &day);
            });
        h.run_steps(2);
        (
            h.query_by_label("Builds stop").is_some(),
            h.query_by_label("Sonnet").is_some(),
        )
    };

    assert_eq!(run_case(true, 5.0), (true, true));
    assert_eq!(run_case(true, 25.0), (false, true));
    assert_eq!(run_case(false, 5.0), (false, false));
}

#[test]
fn day_chart_scales_to_calendar_and_allowed_on_fresh_week() {
    use prw_ui::daychart::{DayChart, DayPlot};

    let y_max = Rc::new(Cell::new(0.0_f64));
    let y_max_out = Rc::clone(&y_max);
    let mut h = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(640.0, 400.0))
        .build_ui(move |ui| {
            let day = DayPlot {
                id: "day-fresh-week-scale",
                title: "Sun 20 Dec",
                prev: None,
                next: None,
                start_hour: 0,
                start_min: 6,
                end_day: "Mon",
                end_hour: 0,
                end_min: 6,
                from: 0.0,
                to: 14.2857,
                base: 0.0,
                floor: 0.0,
                high: 1.0,
                week_colour: SPRING_NIGHT.green,
                used: &[[0.0, 0.0], [0.6, 1.0]],
                builds: &[],
                prwatch: &[],
                calendar: &[[0.0, 0.0], [14.2857, 14.2857]],
                allowed: &[[0.0, 0.0], [14.2857, 14.2857]],
                pause: &[],
                go_on: &[],
                steps: &[],
                zig: &[],
                extra: &[],
                extra_label: None,
                cross: None,
                room: None,
                hours: &[],
                totals: None,
                active_5h: None,
                five_h_ladder: &[],
                five_h_label: None,
                lit_line: None,
                show_gate_legend: false,
                note: "",
            };
            let out = DayChart::show(ui, &day);
            y_max_out.set(out.y_max);
        });
    h.run_steps(2);
    assert!(
        y_max.get() >= 14.2857,
        "fresh week top must include Calendar and Allowed: {}",
        y_max.get()
    );
}

#[test]
fn day_chart_active_5h_label_sits_above_plot_and_clamps_inside_width() {
    use prw_ui::daychart::{DayChart, DayClip, DayPlot};

    let plot_rect = Rc::new(Cell::new(Rect::NOTHING));
    let plot_rect_out = Rc::clone(&plot_rect);
    let mut h = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(640.0, 400.0))
        .build_ui(move |ui| {
            let day = DayPlot {
                id: "day-5h-above",
                title: "Sun 20 Dec",
                prev: None,
                next: None,
                start_hour: 0,
                start_min: 6,
                end_day: "Mon",
                end_hour: 0,
                end_min: 6,
                from: 0.0,
                to: 14.2857,
                base: 0.0,
                floor: 0.0,
                high: 10.0,
                week_colour: SPRING_NIGHT.green,
                used: &[[0.0, 0.0], [1.0, 10.0]],
                builds: &[],
                prwatch: &[],
                calendar: &[[0.0, 0.0], [14.2857, 14.2857]],
                allowed: &[[0.0, 0.0], [14.2857, 14.2857]],
                pause: &[],
                go_on: &[],
                steps: &[],
                zig: &[],
                extra: &[],
                extra_label: None,
                cross: None,
                room: None,
                hours: &[],
                totals: None,
                active_5h: Some(DayClip {
                    x0: 0.0,
                    x1: 1.5,
                    left_in: true,
                    right_in: true,
                    used: 18.0,
                }),
                five_h_ladder: &[],
                five_h_label: None,
                lit_line: None,
                show_gate_legend: false,
                note: "",
            };
            let out = DayChart::show(ui, &day);
            plot_rect_out.set(out.response.rect);
        });
    h.run_steps(2);
    let label = h.get_by_label("Active 5h · 18 %").rect();
    let plot = plot_rect.get();
    assert!(
        label.max.y <= plot.min.y + 0.5,
        "Active 5h label {label:?} must sit above plot {plot:?}"
    );
    assert!(
        label.min.x >= plot.min.x - 1.0 && label.max.x <= plot.max.x + 1.0,
        "Active 5h label {label:?} must stay inside plot width {plot:?}"
    );
}

#[test]
fn day_chart_heading_whole_hour_ticks_strip_and_hover_keep_real_minutes() {
    use prw_ui::daychart::{DayChart, DayHour, DayPlot};

    let strip_gap = Rc::new(Cell::new(0.0_f32));
    let strip_gap_out = Rc::clone(&strip_gap);
    let plot_rect = Rc::new(Cell::new(Rect::NOTHING));
    let plot_rect_out = Rc::clone(&plot_rect);
    let hours: Vec<DayHour> = (0..24)
        .map(|hour| DayHour {
            hour,
            total: 1.0,
            builds: 0.0,
            prwatch: 0.4,
            sessions: 0.6,
        })
        .collect();
    let mut h = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(640.0, 400.0))
        .build_ui(move |ui| {
            ui.ctx()
                .global_style_mut(|s| s.interaction.tooltip_delay = 0.0);
            let day = DayPlot {
                id: "day-mid-hour-reset",
                title: "Sun 20 Dec",
                prev: None,
                next: None,
                start_hour: 0,
                start_min: 6,
                end_day: "Mon",
                end_hour: 0,
                end_min: 6,
                from: 0.0,
                to: 14.2857,
                base: 0.0,
                floor: 0.0,
                high: 10.0,
                week_colour: SPRING_NIGHT.green,
                used: &[[0.0, 0.0], [1.0, 2.0]],
                builds: &[],
                prwatch: &[[0.0, 0.0], [1.0, 1.0]],
                calendar: &[[0.0, 0.0], [14.2857, 14.2857]],
                allowed: &[[0.0, 0.0], [14.2857, 14.2857]],
                pause: &[],
                go_on: &[],
                steps: &[],
                zig: &[],
                extra: &[],
                extra_label: None,
                cross: None,
                room: None,
                hours: &hours,
                totals: None,
                active_5h: None,
                five_h_ladder: &[],
                five_h_label: None,
                lit_line: None,
                show_gate_legend: false,
                note: "",
            };
            let out = DayChart::show(ui, &day);
            plot_rect_out.set(out.response.rect);
            if let Some(y_strip) = out.y_strip_px {
                strip_gap_out.set(y_strip - out.y_floor_px);
            }
        });
    h.run_steps(2);
    assert!(
        h.query_by_label("Sun 20 Dec, 00:06 to Mon 00:06").is_some(),
        "heading shows exact start and end minutes"
    );
    assert!(
        h.query_by_label("Each hour").is_some(),
        "Each hour label shown when hours non-empty"
    );
    assert!(
        strip_gap.get() >= 4.0,
        "strip top must be >= 4 px below 0 % gridline, got {}",
        strip_gap.get()
    );
    let r = plot_rect.get();
    h.hover_at(egui::pos2(r.min.x + 8.0, r.center().y));
    h.run_steps(2);
    assert!(
        h.query_by_label("00:06 to 01:06").is_some(),
        "hover tip on hour 0 shows real minute span 00:06 to 01:06"
    );
}

#[test]
fn five_hour_chart_shows_resets_real_clock_hover_and_optional_builds() {
    use prw_ui::fivehourchart::{FiveHourChart, FiveHourPlot};

    let ticks = [
        "09:00".into(),
        "10:00".into(),
        "11:00".into(),
        "12:00".into(),
        "13:00".into(),
        "14:00".into(),
    ];
    let rect = Rc::new(Cell::new(Rect::NOTHING));
    let rect_out = Rc::clone(&rect);
    let ticks_c = ticks.clone();
    let mut h = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(640.0, 360.0))
        .build_ui(move |ui| {
            ui.ctx()
                .global_style_mut(|s| s.interaction.tooltip_delay = 0.0);
            let plot = FiveHourPlot {
                id: "5h-resets-hover",
                start_ms: 0,
                now_h: 2.5,
                used: 44.0,
                pace_now: 50.0,
                reset_hm: "14:00",
                ticks: &ticks_c,
                used_pts: &[[0.0, 0.0], [2.5, 44.0]],
                builds_pts: &[[0.0, 0.0], [2.5, 12.0]],
                prwatch_pts: &[[0.0, 0.0], [2.5, 22.0]],
                has_split: true,
                summary: "44 % of 5h window used · Resets 14:00",
            };
            rect_out.set(FiveHourChart::show(ui, &plot).rect);
        });
    h.run_steps(2);
    assert!(
        h.output().shapes.iter().any(|c| matches!(
            &c.shape,
            Shape::Text(text) if text.galley.text() == "Resets 14:00"
        )),
        "5h plot must paint Resets 14:00"
    );
    assert!(
        h.query_by_label("Builds").is_some(),
        "Builds swatch shown when builds_pts non-empty"
    );
    let r = rect.get();
    let x_2_5 = r.min.x + r.width() * (2.5 / 5.25);
    h.hover_at(egui::pos2(x_2_5, r.center().y));
    h.run_steps(2);
    assert!(
        h.query_by_label_contains("11:").is_some(),
        "hover around x = 2.5 h must show real clock time around 11:30"
    );
}

#[test]
fn day_chart_back_link_does_not_overlap_nav_when_narrow() {
    use prw_ui::daychart::{DayChart, DayHour, DayPlot};
    use prw_ui::theme::KIT_PLOT_WIDTH;

    let mut h = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(KIT_PLOT_WIDTH, 360.0))
        .build_ui(move |ui| {
            let hours = [DayHour {
                hour: 9,
                total: 2.0,
                builds: 0.0,
                prwatch: 0.8,
                sessions: 1.2,
            }];
            let day = DayPlot {
                id: "day-narrow-nav",
                title: "Wed 4",
                prev: Some("Tue"),
                next: Some("Thu"),
                start_hour: 0,
                start_min: 0,
                end_day: "Thu",
                end_hour: 0,
                end_min: 0,
                from: 28.5,
                to: 42.8,
                base: 0.0,
                floor: 8.0,
                high: 26.0,
                week_colour: SPRING_NIGHT.green,
                used: &[[28.5, 10.0], [42.8, 18.0]],
                builds: &[],
                prwatch: &[],
                calendar: &[[28.5, 28.5], [42.8, 42.8]],
                allowed: &[[28.5, 10.0], [42.8, 25.0]],
                pause: &[],
                go_on: &[],
                steps: &[],
                zig: &[],
                extra: &[],
                extra_label: None,
                cross: None,
                room: None,
                hours: &hours,
                totals: None,
                active_5h: None,
                five_h_ladder: &[],
                five_h_label: None,
                lit_line: None,
                show_gate_legend: false,
                note: "",
            };
            let _ = DayChart::show(ui, &day);
        });
    h.run_steps(2);
    let back = h.get_by_label("Back to the week").rect();
    let next = h.get_by_label("Thu").rect();
    let heading = h.get_by_label("Wed 4, 00:00 to Thu 00:00").rect();
    assert!(
        !back.intersects(next),
        "Back to the week ({back:?}) must not overlap Thu ({next:?})"
    );
    assert!(
        !back.intersects(heading),
        "Back to the week ({back:?}) must not overlap heading ({heading:?})"
    );
}

#[test]
fn steps_hover_brightens_week_line_when_staircase_is_empty() {
    let base = WeekPlot {
        id: "week-lit",
        top: 104.0,
        week_colour: SPRING_NIGHT.amber,
        day_marks: vec![],
        lit_day: None,
        staircase: vec![],
        daily_ladder: vec![],
        plan_lines: vec![],
        week_line: vec![[0.0, 0.0], [100.0, 100.0]],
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
        used: vec![],
        ahead: vec![],
        wait_dot: None,
        run_out: None,
        five_h_limit: None,
        lit_line: None,
        tags: vec![],
    };
    let normal = WeekChart::week_line_width(&base);
    let follow_steps = WeekChart::week_line_width(&WeekPlot {
        lit_line: Some("steps".into()),
        ..base
    });
    assert!(
        follow_steps > normal,
        "steps hover brightens week_line when staircase is empty: {follow_steps} vs {normal}"
    );
    let with_staircase = WeekChart::week_line_width(&WeekPlot {
        id: "week-lit-off",
        top: 104.0,
        week_colour: SPRING_NIGHT.amber,
        day_marks: vec![],
        lit_day: None,
        staircase: vec![[0.0, 20.0], [100.0, 20.0]],
        daily_ladder: vec![],
        plan_lines: vec![],
        week_line: vec![[0.0, 0.0], [100.0, 100.0]],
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
        used: vec![],
        ahead: vec![],
        wait_dot: None,
        run_out: None,
        five_h_limit: None,
        lit_line: Some("steps".into()),
        tags: vec![],
    });
    assert_eq!(
        with_staircase, normal,
        "steps hover keeps week_line normal when staircase is drawn"
    );
}

#[test]
fn corner_slider_light_theme_draws_raised_edge_rail_with_3_to_1_contrast() {
    use prw_ui::gatecontrols::{GateControls, GateSpec, GateUnit};
    use prw_ui::themes::LIGHT;

    let contrast = prw_ui::theme::contrast(LIGHT.raised_edge, LIGHT.panel);
    assert!(
        contrast >= 3.0,
        "raised_edge contrast on panel in light theme must be >= 3.0, got {contrast:.2}"
    );

    let mut h = prw_ui::kit_harness::builder(&LIGHT, set_up)
        .with_size(vec2(320.0, 80.0))
        .build_ui(|ui| {
            let spec = GateSpec {
                key: "corner",
                line_key: Some("pause"),
                value: 1.0,
                lo: 0.0,
                hi: 10.0,
                step: 0.1,
                unit: GateUnit::None,
                label: "Corner",
                hover: "Corner",
                note: "".into(),
                then: None,
                bad: None,
                read_only: false,
                amber: false,
            };
            ui.horizontal(|ui| {
                let _ = GateControls::slider(ui, &spec);
            });
        });
    h.run_steps(2);
    let slider_rect = h.get_by_label("Corner").rect();
    let mut fills = Vec::new();
    collect_fills_in(&h.output().shapes, slider_rect, &mut fills);
    assert!(
        fills.contains(&LIGHT.raised_edge),
        "light slider rail must use raised_edge {:?}, got {fills:?}",
        LIGHT.raised_edge
    );
}

fn collect_fills_in(
    shapes: &[egui::epaint::ClippedShape],
    area: Rect,
    out: &mut Vec<egui::Color32>,
) {
    fn walk(shape: &egui::Shape, area: Rect, out: &mut Vec<egui::Color32>) {
        match shape {
            egui::Shape::Rect(rect) if rect.rect.intersects(area) && rect.fill.a() > 0 => {
                out.push(rect.fill);
            }
            egui::Shape::Vec(list) => {
                for item in list {
                    walk(item, area, out);
                }
            }
            _ => {}
        }
    }
    for clipped in shapes {
        walk(&clipped.shape, area, out);
    }
}

#[test]
fn week_and_day_charts_give_pause_violet_and_at_this_pace_muted_matching_legends() {
    use prw_ui::daychart::{DayChart, DayPlot};
    use std::collections::BTreeSet;

    fn walk_strokes(shape: &egui::Shape, out: &mut BTreeSet<[u8; 4]>) {
        match shape {
            egui::Shape::LineSegment { stroke, .. } if stroke.color.a() > 0 => {
                out.insert(stroke.color.to_array());
            }
            egui::Shape::Path(path) => {
                if let egui::epaint::ColorMode::Solid(c) = path.stroke.color {
                    if c.a() > 0 {
                        out.insert(c.to_array());
                    }
                }
            }
            egui::Shape::Circle(c) if c.fill.a() > 0 => {
                out.insert(c.fill.to_array());
            }
            egui::Shape::Vec(list) => {
                for item in list {
                    walk_strokes(item, out);
                }
            }
            _ => {}
        }
    }

    let mut week_h = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(640.0, 260.0))
        .build_ui(|ui| {
            let mut plot = picture_case_plot("week-pause-distinct");
            plot.week_colour = SPRING_NIGHT.amber;
            plot.pause_line = vec![[0.0, 20.0], [100.0, 80.0]];
            plot.ahead = vec![[40.0, 48.0], [85.0, 100.0]];
            plot.used = vec![[0.0, 0.0], [40.0, 48.0]];
            plot.prwatch = vec![[0.0, 0.0], [40.0, 10.0]];
            let _ = WeekChart::show(ui, &plot);
        });
    week_h.run_steps(2);

    let mut stroke_colours = BTreeSet::new();
    for clipped in &week_h.output().shapes {
        walk_strokes(&clipped.shape, &mut stroke_colours);
    }
    assert!(
        stroke_colours.contains(&SPRING_NIGHT.violet.to_array()),
        "Pause line must draw in t.violet"
    );
    assert!(
        stroke_colours.contains(&SPRING_NIGHT.muted.to_array()),
        "At this pace dotted line must draw in t.muted"
    );
    assert!(
        stroke_colours.contains(&SPRING_NIGHT.amber.to_array()),
        "Week used line must draw in week_colour (amber)"
    );
    let distinct: BTreeSet<[u8; 4]> = [
        SPRING_NIGHT.amber.to_array(),
        SPRING_NIGHT.violet.to_array(),
        SPRING_NIGHT.muted.to_array(),
        SPRING_NIGHT.sessions.to_array(),
    ]
    .into_iter()
    .collect();
    assert_eq!(distinct.len(), 4);

    let mut day_h = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(640.0, 420.0))
        .build_ui(|ui| {
            let day = DayPlot {
                id: "day-pause-distinct",
                title: "Wed 4",
                prev: None,
                next: None,
                start_hour: 0,
                start_min: 0,
                end_day: "Thu",
                end_hour: 0,
                end_min: 0,
                from: 28.5,
                to: 42.8,
                base: 0.0,
                floor: 8.0,
                high: 28.0,
                week_colour: SPRING_NIGHT.amber,
                used: &[[28.5, 10.0], [42.8, 20.0]],
                builds: &[],
                prwatch: &[[28.5, 4.0], [42.8, 8.0]],
                calendar: &[[28.5, 28.5], [42.8, 42.8]],
                allowed: &[[28.5, 10.0], [42.8, 24.0]],
                pause: &[[28.5, 22.0], [42.8, 26.0]],
                go_on: &[],
                steps: &[],
                zig: &[[42.8, 20.0], [46.0, 24.0]],
                extra: &[],
                extra_label: None,
                cross: None,
                room: None,
                hours: &[],
                totals: None,
                active_5h: None,
                five_h_ladder: &[],
                five_h_label: None,
                lit_line: None,
                show_gate_legend: true,
                note: "",
            };
            let _ = DayChart::show(ui, &day);
        });
    day_h.run_steps(2);
    let mut day_colours = BTreeSet::new();
    for clipped in &day_h.output().shapes {
        walk_strokes(&clipped.shape, &mut day_colours);
    }
    assert!(
        day_colours.contains(&SPRING_NIGHT.violet.to_array()),
        "Day chart Pause line and legend must use t.violet"
    );
}

#[test]
fn week_chart_5h_limit_label_avoids_pause_and_stays_in_frame() {
    use prw_ui::themes::LIGHT;

    for palette in [&SPRING_NIGHT, &LIGHT] {
        let plot_rect = Rc::new(Cell::new(Rect::NOTHING));
        let plot_rect_out = Rc::clone(&plot_rect);
        let mut h = prw_ui::kit_harness::builder(palette, set_up)
            .with_size(vec2(640.0, 260.0))
            .build_ui(move |ui| {
                let plot = WeekPlot {
                    id: "week-5h-limit",
                    top: 104.0,
                    week_colour: palette.amber,
                    day_marks: vec![(14.3, "Tue"), (28.6, "Wed"), (42.9, "Thu")],
                    lit_day: None,
                    staircase: vec![],
                    daily_ladder: vec![],
                    plan_lines: vec![],
                    week_line: vec![[38.0, 38.0], [100.0, 100.0]],
                    quiet_from: None,
                    free_at: None,
                    pause_line: vec![[0.0, 10.0], [45.0, 50.0]],
                    go_on_line: vec![[0.0, 7.0], [45.0, 47.0]],
                    spend: None,
                    ring: None,
                    extra: vec![],
                    extra_label: None,
                    allowed: None,
                    prwatch: vec![[0.0, 0.0], [38.0, 8.0]],
                    builds: vec![[0.0, 0.0], [38.0, 15.0]],
                    used: vec![[0.0, 0.0], [38.0, 38.0]],
                    ahead: vec![],
                    wait_dot: None,
                    run_out: None,
                    five_h_limit: Some(WindowLimit {
                        x0: 36.0,
                        x1: 39.0,
                        y: 46.0,
                        label: "5h limit · 46 %".into(),
                    }),
                    lit_line: None,
                    tags: vec![AxisTag {
                        words: "44.5 %".into(),
                        colour: palette.amber,
                        y: 44.5,
                    }],
                };
                let shown = WeekChart::show(ui, &plot);
                plot_rect_out.set(shown.response.rect);
            });
        h.run_steps(2);
        let label = h.get_by_label("5h limit · 46 %").rect();
        let frame = plot_rect.get();
        assert!(
            label.min.x >= frame.min.x && label.max.x <= frame.max.x,
            "5h limit label {label:?} must stay horizontally inside frame {frame:?}"
        );
        assert!(
            label.min.y >= frame.min.y && label.max.y <= frame.max.y,
            "5h limit label {label:?} must stay vertically inside frame {frame:?}"
        );
    }
}

#[test]
fn swatch_stepped_and_week_chart_daily_ladder_render_and_skip_duplicate_100_hline() {
    use prw_ui::themes::LIGHT;
    use prw_ui::usage::{legend, Swatch};

    fn count_shapes(
        shape: &Shape,
        amber_rgba: [u8; 4],
        red_rgba: [u8; 4],
        amber_segments: &mut usize,
        red_segments: &mut usize,
    ) {
        match shape {
            Shape::LineSegment { stroke, .. } => {
                if stroke.color.to_array() == amber_rgba {
                    *amber_segments += 1;
                } else if stroke.color.to_array() == red_rgba {
                    *red_segments += 1;
                }
            }
            Shape::Path(path) => {
                if let egui::epaint::ColorMode::Solid(c) = path.stroke.color {
                    if c.to_array() == amber_rgba {
                        *amber_segments += path.points.len();
                    } else if c.to_array() == red_rgba {
                        *red_segments += 1;
                    }
                }
            }
            Shape::Vec(list) => {
                for item in list {
                    count_shapes(item, amber_rgba, red_rgba, amber_segments, red_segments);
                }
            }
            _ => {}
        }
    }

    for palette in [&SPRING_NIGHT, &LIGHT] {
        let ladder: Vec<[f64; 2]> = (0..7u8)
            .flat_map(|d| {
                let x0 = f64::from(d) * (100.0 / 7.0);
                let x1 = (f64::from(d + 1) * (100.0 / 7.0)).min(100.0);
                [[x0, x1], [x1, x1]]
            })
            .collect();
        let mut h = prw_ui::kit_harness::builder(palette, set_up)
            .with_size(vec2(640.0, 300.0))
            .build_ui(move |ui| {
                ui.horizontal_wrapped(|ui| {
                    legend(
                        ui,
                        &[
                            Swatch::stepped("Daily budget", palette.amber),
                            Swatch::dotted("Estimated usage", palette.faint),
                        ],
                    );
                });
                let plot = WeekPlot {
                    id: "week-daily-ladder",
                    top: 104.0,
                    week_colour: palette.muted,
                    day_marks: vec![(14.3, "Mon"), (28.6, "Tue")],
                    lit_day: None,
                    staircase: vec![[0.0, 100.0], [100.0, 100.0]],
                    daily_ladder: ladder.clone(),
                    plan_lines: vec![],
                    week_line: vec![[10.0, 8.0], [100.0, 100.0]],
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
                    used: vec![[0.0, 0.0], [10.0, 8.0]],
                    ahead: vec![[10.0, 8.0], [100.0, 52.0]],
                    wait_dot: None,
                    run_out: None,
                    five_h_limit: None,
                    lit_line: None,
                    tags: vec![],
                };
                let _ = WeekChart::show(ui, &plot);
            });
        h.run_steps(2);
        assert!(h.query_by_label("Daily budget").is_some());
        assert!(h.query_by_label("Estimated usage").is_some());

        let mut amber_segments = 0usize;
        let mut red_segments = 0usize;
        let red_rgba = palette.red.gamma_multiply(0.8).to_array();
        let amber_rgba = palette.amber.to_array();
        for clipped in &h.output().shapes {
            count_shapes(
                &clipped.shape,
                amber_rgba,
                red_rgba,
                &mut amber_segments,
                &mut red_segments,
            );
        }
        assert!(
            amber_segments >= 14,
            "Daily budget ladder and swatch must draw amber segments, got {amber_segments}"
        );
        let mut h_no_stair = prw_ui::kit_harness::builder(palette, set_up)
            .with_size(vec2(640.0, 260.0))
            .build_ui(move |ui| {
                let plot = WeekPlot {
                    id: "week-hline-only",
                    top: 104.0,
                    week_colour: palette.muted,
                    day_marks: vec![],
                    lit_day: None,
                    staircase: vec![],
                    daily_ladder: vec![],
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
                    used: vec![],
                    ahead: vec![],
                    wait_dot: None,
                    run_out: None,
                    five_h_limit: None,
                    lit_line: None,
                    tags: vec![],
                };
                let _ = WeekChart::show(ui, &plot);
            });
        h_no_stair.run_steps(2);
        let mut baseline_red = 0usize;
        let mut ignored = 0usize;
        for clipped in &h_no_stair.output().shapes {
            count_shapes(
                &clipped.shape,
                amber_rgba,
                red_rgba,
                &mut ignored,
                &mut baseline_red,
            );
        }
        assert_eq!(
            red_segments, baseline_red,
            "staircase at 100.0 must not duplicate the 100.0 HLine ({red_segments} vs {baseline_red})"
        );
    }
}

#[test]
fn week_chart_keeps_100_hline_when_staircase_starts_after_zero() {
    fn min_red_x(shape: &Shape, red_rgba: [u8; 4], out: &mut f32) {
        match shape {
            Shape::LineSegment { points, stroke } if stroke.color.to_array() == red_rgba => {
                *out = out.min(points[0].x).min(points[1].x);
            }
            Shape::Path(path) => {
                if let egui::epaint::ColorMode::Solid(c) = path.stroke.color {
                    if c.to_array() == red_rgba {
                        for pt in &path.points {
                            *out = out.min(pt.x);
                        }
                    }
                }
            }
            Shape::Vec(list) => {
                for item in list {
                    min_red_x(item, red_rgba, out);
                }
            }
            _ => {}
        }
    }

    let plot_rect = Rc::new(Cell::new(Rect::NOTHING));
    let plot_rect_out = Rc::clone(&plot_rect);
    let mut h = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(640.0, 260.0))
        .build_ui(move |ui| {
            let plot = WeekPlot {
                id: "week-partial-staircase-100",
                top: 104.0,
                week_colour: SPRING_NIGHT.muted,
                day_marks: vec![],
                lit_day: None,
                staircase: vec![[40.0, 100.0], [100.0, 100.0]],
                daily_ladder: vec![],
                plan_lines: vec![],
                week_line: vec![[40.0, 40.0], [100.0, 100.0]],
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
                used: vec![[0.0, 0.0], [40.0, 40.0]],
                ahead: vec![],
                wait_dot: None,
                run_out: None,
                five_h_limit: None,
                lit_line: None,
                tags: vec![],
            };
            plot_rect_out.set(WeekChart::show(ui, &plot).response.rect);
        });
    h.run_steps(2);
    let mut left_x = f32::INFINITY;
    let red_rgba = SPRING_NIGHT.red.gamma_multiply(0.8).to_array();
    for clipped in &h.output().shapes {
        min_red_x(&clipped.shape, red_rgba, &mut left_x);
    }
    let rect = plot_rect.get();
    assert!(
        left_x < rect.left() + rect.width() * 0.25,
        "100 % HLine must cover [0..40], min red x = {left_x} vs plot {rect:?}"
    );
}

#[test]
fn day_chart_clips_5h_ladder_and_hides_label_below_floor() {
    use prw_ui::daychart::{DayChart, DayClip, DayHour, DayPlot};

    fn max_violet_y(shape: &Shape, violet_rgba: [u8; 4], out: &mut f32) {
        match shape {
            Shape::LineSegment { points, stroke } if stroke.color.to_array() == violet_rgba => {
                *out = out.max(points[0].y).max(points[1].y);
            }
            Shape::Path(path) => {
                if let egui::epaint::ColorMode::Solid(c) = path.stroke.color {
                    if c.to_array() == violet_rgba {
                        for pt in &path.points {
                            *out = out.max(pt.y);
                        }
                    }
                }
            }
            Shape::Vec(list) => {
                for item in list {
                    max_violet_y(item, violet_rgba, out);
                }
            }
            _ => {}
        }
    }

    let y_floor = Rc::new(Cell::new(0.0_f32));
    let y_floor_out = Rc::clone(&y_floor);
    let hours = [DayHour {
        hour: 0,
        total: 1.0,
        builds: 0.0,
        prwatch: 0.5,
        sessions: 0.5,
    }];
    let mut h_partial = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(640.0, 400.0))
        .build_ui(move |ui| {
            let day = DayPlot {
                id: "day-5h-partial-clip",
                title: "Wed 4",
                prev: None,
                next: None,
                start_hour: 0,
                start_min: 0,
                end_day: "Thu",
                end_hour: 0,
                end_min: 0,
                from: 0.0,
                to: 24.0,
                base: 0.0,
                floor: 0.0,
                high: 20.0,
                week_colour: SPRING_NIGHT.amber,
                used: &[[0.0, 0.0], [12.0, 10.0]],
                builds: &[],
                prwatch: &[],
                calendar: &[],
                allowed: &[],
                pause: &[],
                go_on: &[],
                steps: &[],
                zig: &[],
                extra: &[],
                extra_label: None,
                cross: None,
                room: None,
                hours: &hours,
                totals: None,
                active_5h: Some(DayClip {
                    x0: 10.0,
                    x1: 15.0,
                    left_in: true,
                    right_in: true,
                    used: 50.0,
                }),
                five_h_ladder: &[[10.0, -10.0], [15.0, -10.0], [15.0, 10.0], [20.0, 10.0]],
                five_h_label: Some("5h limit · 90 %"),
                lit_line: None,
                show_gate_legend: false,
                note: "",
            };
            y_floor_out.set(DayChart::show(ui, &day).y_floor_px);
        });
    h_partial.run_steps(2);
    assert!(
        h_partial.query_by_label("5h limit · 90 %").is_none(),
        "label must hide when first rung is below floor"
    );
    let mut low_y = f32::NEG_INFINITY;
    let violet_rgba = SPRING_NIGHT.violet.to_array();
    for clipped in &h_partial.output().shapes {
        max_violet_y(&clipped.shape, violet_rgba, &mut low_y);
    }
    assert!(
        low_y <= y_floor.get() + 1.0,
        "violet ladder must stay at or above floor {}, got y={low_y}",
        y_floor.get()
    );

    let mut h_all_below = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(640.0, 400.0))
        .build_ui(move |ui| {
            let day = DayPlot {
                id: "day-5h-all-below",
                title: "Wed 4",
                prev: None,
                next: None,
                start_hour: 0,
                start_min: 0,
                end_day: "Thu",
                end_hour: 0,
                end_min: 0,
                from: 0.0,
                to: 24.0,
                base: 100.0,
                floor: 0.0,
                high: 20.0,
                week_colour: SPRING_NIGHT.violet,
                used: &[[0.0, 2.0], [12.0, 10.0]],
                builds: &[],
                prwatch: &[],
                calendar: &[],
                allowed: &[],
                pause: &[],
                go_on: &[],
                steps: &[],
                zig: &[],
                extra: &[],
                extra_label: None,
                cross: None,
                room: None,
                hours: &[],
                totals: None,
                active_5h: Some(DayClip {
                    x0: 10.0,
                    x1: 15.0,
                    left_in: true,
                    right_in: true,
                    used: 50.0,
                }),
                five_h_ladder: &[[10.0, -15.0], [15.0, -15.0]],
                five_h_label: Some("5h limit · 90 %"),
                lit_line: None,
                show_gate_legend: false,
                note: "",
            };
            let _ = DayChart::show(ui, &day);
        });
    h_all_below.run_steps(2);
    assert!(
        h_all_below.query_by_label("5h limit").is_none(),
        "5h limit legend must hide when entire ladder is clipped"
    );
    assert!(
        h_all_below.query_by_label("5h limit · 90 %").is_none(),
        "5h limit label must hide when entire ladder is clipped"
    );
}
