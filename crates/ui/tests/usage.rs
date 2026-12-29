use egui::epaint::Shape;
use egui::{vec2, Color32, Context, Pos2, Rect};
use egui_kittest::kittest::Queryable;
use prw_ui::daychart::DayPlot;
use prw_ui::theme::{install, Tone, SPRING_NIGHT};
use prw_ui::usage::{figures, Figure, FigurePill};
use prw_ui::weekchart::{AxisTag, RunOut, SpendBand, WeekChart, WeekPlot, WindowLimit};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

fn set_up(ctx: &Context) {
    install(ctx, &SPRING_NIGHT);
    prw_ui::kit_harness::semibold_as_regular(ctx);
    egui_extras::install_image_loaders(ctx);
}

fn blank_week(id: &'static str) -> WeekPlot {
    WeekPlot {
        id,
        top: 104.0,
        week_colour: SPRING_NIGHT.amber,
        day_marks: vec![],
        lit_day: None,
        staircase: vec![],
        daily_ladder: vec![],
        week_line: vec![],
        quiet_from: None,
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
        run_out: None,
        five_h_limit: None,
        lit_line: None,
        tags: vec![],
    }
}

fn blank_day(id: &str) -> DayPlot<'_> {
    DayPlot {
        id,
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
        used: &[],
        builds: &[],
        prwatch: &[],
        calendar: &[],
        allowed: &[],
        pause: &[],
        go_on: &[],
        steps: &[],
        steps_name: "Builds stop",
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
    }
}

fn points_in(shapes: &[egui::epaint::ClippedShape], colour: Color32) -> Vec<Pos2> {
    fn walk(shape: &Shape, rgba: [u8; 4], out: &mut Vec<Pos2>) {
        match shape {
            Shape::LineSegment { points, stroke } if stroke.color.to_array() == rgba => {
                out.extend_from_slice(points);
            }
            Shape::Path(path) => {
                if let egui::epaint::ColorMode::Solid(c) = path.stroke.color {
                    if c.to_array() == rgba {
                        out.extend_from_slice(&path.points);
                    }
                }
            }
            Shape::Vec(list) => {
                for item in list {
                    walk(item, rgba, out);
                }
            }
            _ => {}
        }
    }
    let rgba = colour.to_array();
    let mut out = Vec::new();
    for clipped in shapes {
        walk(&clipped.shape, rgba, &mut out);
    }
    out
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
                day_marks: vec![(14.3, "Tue"), (28.6, "Wed"), (42.9, "Thu")],
                lit_day: Some([14.3, 28.6]),
                staircase: vec![[0.0, 20.0], [50.0, 20.0], [50.0, 40.0], [100.0, 40.0]],
                quiet_from: Some(92.0),
                allowed: Some([[14.3, 10.0], [28.6, 24.0]]),
                prwatch: vec![[0.0, 0.0], [40.0, 6.0]],
                builds: vec![[0.0, 0.0], [40.0, 20.0]],
                used: vec![[0.0, 0.0], [20.0, 24.0], [40.0, 48.0]],
                ahead: vec![[40.0, 48.0], [85.0, 100.0]],
                run_out: Some(RunOut {
                    x: 85.0,
                    label: "Sun 06:00".into(),
                }),
                tags: vec![AxisTag {
                    words: "20 %".into(),
                    colour: SPRING_NIGHT.red,
                    y: 20.0,
                }],
                ..blank_week("week-test")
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
    let mut h =
        prw_ui::kit_harness::builder(&SPRING_NIGHT, prw_ui::kit_harness::semibold_as_regular)
            .with_size(vec2(640.0, 260.0))
            .build_ui(move |ui| {
                assert_eq!(ui.visuals().override_text_color, Some(SPRING_NIGHT.text));
                let plot = WeekPlot {
                    used: vec![[0.0, 0.0], [20.0, 24.0]],
                    ..blank_week("week-restore")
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
                used: vec![[0.0, 0.0], [20.0, 24.0]],
                tags: vec![AxisTag {
                    words: "2.3 % until 07:00".into(),
                    colour: SPRING_NIGHT.red,
                    y: 20.0,
                }],
                ..blank_week("week-axis")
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
                day_marks: vec![(0.0, "Sun"), (50.0, "Wed")],
                used: vec![[0.0, 0.0], [20.0, 24.0]],
                ..blank_week("week-floor")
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
        day_marks: vec![
            (14.2, "Mon"),
            (28.5, "Tue"),
            (42.8, "Wed"),
            (57.1, "Thu"),
            (71.4, "Fri"),
            (85.6, "Sat"),
            (99.9, "Sun"),
        ],
        staircase: vec![[0.0, 13.0], [14.2, 13.0]],
        week_line: vec![[0.0, 0.0], [100.0, 100.0]],
        pause_line: vec![[0.0, 13.2], [14.2, 13.2]],
        spend: Some(SpendBand {
            base: vec![[0.0, 0.0], [10.0, 8.0]],
            top: vec![[0.0, 5.0], [10.0, 13.0]],
            label: "+5 %".into(),
            end: None,
        }),
        used: vec![[0.0, 0.0], [10.0, 12.0]],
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
        ..blank_week(id)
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
    use prw_ui::daychart::{DayChart, DayClip, DayHour, DayTotals};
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
                    prev: Some("Tue"),
                    next: Some("Thu"),
                    from: 28.5,
                    to: 42.8,
                    floor: 8.0,
                    high: 28.0,
                    week_colour: SPRING_NIGHT.green,
                    used: &[[28.5, 10.0], [36.0, 15.0], [42.8, 20.0]],
                    prwatch: &[[28.5, 4.0], [36.0, 6.0], [42.8, 8.0]],
                    calendar: &[[28.5, 28.5], [42.8, 42.8]],
                    allowed: &[[28.5, 10.0], [42.8, 24.0]],
                    pause: &[[28.5, 22.0], [42.8, 26.0]],
                    go_on: &[[28.5, 17.0], [42.8, 21.0]],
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
                    show_gate_legend: true,
                    note: "The week allowed 14.0 % that day.",
                    ..blank_day("usage-day-test")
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
    use prw_ui::daychart::{DayChart, DayHour, DayTotals};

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
                title: "Tue 3",
                next: Some("Wed"),
                start_hour: 9,
                end_day: "Wed",
                to: 8.928,
                floor: 10.0,
                high: 30.0,
                week_colour: SPRING_NIGHT.green,
                used: &[[0.0, 12.0], [8.928, 27.0]],
                prwatch: &[[0.0, 4.0], [8.928, 10.0]],
                calendar: &[[0.0, 0.0], [8.928, 8.928]],
                allowed: &[[0.0, 12.0], [8.928, 20.0]],
                hours: &hours,
                totals: Some(DayTotals {
                    total: 15.0,
                    prwatch: 6.0,
                    sessions: 9.0,
                    max_total: 1.0,
                    max_prwatch: 0.4,
                    max_sessions: 0.6,
                }),
                show_gate_legend: true,
                note: "Partial day.",
                ..blank_day("usage-partial-day-test")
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
    use prw_ui::daychart::{DayChart, DayHour};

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
                    title: "Mon 2",
                    start_hour: 7,
                    end_day: "Tue",
                    end_hour: 7,
                    to: 14.2857,
                    high: 10.0,
                    week_colour: SPRING_NIGHT.green,
                    used: &[[0.0, 0.0], [10.0, 4.0]],
                    builds,
                    prwatch: &[[0.0, 0.0], [10.0, 2.5]],
                    calendar: &[[0.0, 0.0], [14.2857, 14.2857]],
                    allowed: &[[0.0, 0.0], [14.2857, 14.2857]],
                    hours: &hours,
                    ..blank_day(if with_builds {
                        "day-with-builds"
                    } else {
                        "day-no-builds"
                    })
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
    use prw_ui::daychart::{DayChart, DayRoom};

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
                    title: "Mon 2",
                    start_hour: 7,
                    end_day: "Tue",
                    end_hour: 7,
                    to: 14.2857,
                    high: 10.0,
                    week_colour: SPRING_NIGHT.green,
                    used: &[[0.0, 0.0], [7.0, 4.0]],
                    calendar: &[[0.0, 0.0], [14.2857, 14.2857]],
                    allowed: &[[0.0, 0.0], [14.2857, 14.2857]],
                    steps,
                    extra,
                    extra_label: with_extras.then_some("Sonnet"),
                    cross: with_extras.then_some([12.0, 10.0]),
                    room: with_extras.then_some(DayRoom {
                        running: 0.5,
                        cost: 1.5,
                        fits: false,
                        ring: Some([10.0, 6.0]),
                    }),
                    ..blank_day(if with_extras {
                        "day-extras-on"
                    } else {
                        "day-extras-off"
                    })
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
    use prw_ui::daychart::DayChart;

    let y_max = Rc::new(Cell::new(0.0_f64));
    let y_max_out = Rc::clone(&y_max);
    let mut h = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(640.0, 400.0))
        .build_ui(move |ui| {
            let day = DayPlot {
                title: "Sun 20 Dec",
                start_min: 6,
                end_day: "Mon",
                end_min: 6,
                to: 14.2857,
                high: 1.0,
                week_colour: SPRING_NIGHT.green,
                used: &[[0.0, 0.0], [0.6, 1.0]],
                calendar: &[[0.0, 0.0], [14.2857, 14.2857]],
                allowed: &[[0.0, 0.0], [14.2857, 14.2857]],
                ..blank_day("day-fresh-week-scale")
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
    use prw_ui::daychart::{DayChart, DayClip};

    let plot_rect = Rc::new(Cell::new(Rect::NOTHING));
    let plot_rect_out = Rc::clone(&plot_rect);
    let mut h = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(640.0, 400.0))
        .build_ui(move |ui| {
            let day = DayPlot {
                title: "Sun 20 Dec",
                start_min: 6,
                end_day: "Mon",
                end_min: 6,
                to: 14.2857,
                high: 10.0,
                week_colour: SPRING_NIGHT.green,
                used: &[[0.0, 0.0], [1.0, 10.0]],
                calendar: &[[0.0, 0.0], [14.2857, 14.2857]],
                allowed: &[[0.0, 0.0], [14.2857, 14.2857]],
                active_5h: Some(DayClip {
                    x0: 0.0,
                    x1: 1.5,
                    left_in: true,
                    right_in: true,
                    used: 18.0,
                }),
                ..blank_day("day-5h-above")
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
    use prw_ui::daychart::{DayChart, DayHour};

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
                title: "Sun 20 Dec",
                start_min: 6,
                end_day: "Mon",
                end_min: 6,
                to: 14.2857,
                high: 10.0,
                week_colour: SPRING_NIGHT.green,
                used: &[[0.0, 0.0], [1.0, 2.0]],
                prwatch: &[[0.0, 0.0], [1.0, 1.0]],
                calendar: &[[0.0, 0.0], [14.2857, 14.2857]],
                allowed: &[[0.0, 0.0], [14.2857, 14.2857]],
                hours: &hours,
                ..blank_day("day-mid-hour-reset")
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
    use prw_ui::daychart::{DayChart, DayHour};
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
                prev: Some("Tue"),
                next: Some("Thu"),
                from: 28.5,
                to: 42.8,
                floor: 8.0,
                high: 26.0,
                week_colour: SPRING_NIGHT.green,
                used: &[[28.5, 10.0], [42.8, 18.0]],
                calendar: &[[28.5, 28.5], [42.8, 42.8]],
                allowed: &[[28.5, 10.0], [42.8, 25.0]],
                hours: &hours,
                ..blank_day("day-narrow-nav")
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
        week_line: vec![[0.0, 0.0], [100.0, 100.0]],
        ..blank_week("week-lit")
    };
    let normal = WeekChart::week_line_width(&base);
    let with_lit = WeekPlot {
        lit_line: Some("steps".into()),
        ..base
    };
    let follow_steps = WeekChart::week_line_width(&with_lit);
    assert!(
        follow_steps > normal,
        "steps hover brightens week_line when staircase is empty: {follow_steps} vs {normal}"
    );
    let with_staircase = WeekChart::week_line_width(&WeekPlot {
        id: "week-lit-off",
        staircase: vec![[0.0, 20.0], [100.0, 20.0]],
        ..with_lit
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
    use prw_ui::daychart::DayChart;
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
        !stroke_colours.contains(&SPRING_NIGHT.muted.to_array()),
        "At this pace dotted line must draw in week_colour, not t.muted"
    );
    assert!(
        stroke_colours.contains(&SPRING_NIGHT.amber.to_array()),
        "Week used and At this pace lines must draw in week_colour (amber)"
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

    let day_plot = |id, show_gate_legend| DayPlot {
        from: 28.5,
        to: 42.8,
        floor: 8.0,
        high: 28.0,
        used: &[[28.5, 10.0], [42.8, 20.0]],
        prwatch: &[[28.5, 4.0], [42.8, 8.0]],
        calendar: &[[28.5, 28.5], [42.8, 42.8]],
        allowed: &[[28.5, 10.0], [42.8, 24.0]],
        pause: &[[28.5, 22.0], [42.8, 26.0]],
        zig: &[[42.8, 20.0], [46.0, 24.0]],
        show_gate_legend,
        ..blank_day(id)
    };
    let mut day_h = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(640.0, 420.0))
        .build_ui(move |ui| {
            let day = day_plot("day-pause-distinct", false);
            let _ = DayChart::show(ui, &day);
        });
    day_h.run_steps(2);
    let mut day_colours = BTreeSet::new();
    for clipped in &day_h.output().shapes {
        walk_strokes(&clipped.shape, &mut day_colours);
    }
    assert!(
        day_colours.contains(&SPRING_NIGHT.violet.to_array()),
        "Day chart Pause line must draw in t.violet"
    );

    let mut day_legend_h = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(640.0, 420.0))
        .build_ui(move |ui| {
            let day = day_plot("day-pause-legend", true);
            let _ = DayChart::show(ui, &day);
        });
    day_legend_h.run_steps(2);
    assert!(
        day_legend_h.query_by_label("Pause").is_some(),
        "Day chart gate legend must show Pause"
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
                    week_colour: palette.amber,
                    day_marks: vec![(14.3, "Tue"), (28.6, "Wed"), (42.9, "Thu")],
                    week_line: vec![[38.0, 38.0], [100.0, 100.0]],
                    pause_line: vec![[0.0, 10.0], [45.0, 50.0]],
                    go_on_line: vec![[0.0, 7.0], [45.0, 47.0]],
                    prwatch: vec![[0.0, 0.0], [38.0, 8.0]],
                    builds: vec![[0.0, 0.0], [38.0, 15.0]],
                    used: vec![[0.0, 0.0], [38.0, 38.0]],
                    five_h_limit: Some(WindowLimit {
                        x0: 36.0,
                        x1: 39.0,
                        y: 46.0,
                        label: "5h limit · 46 %".into(),
                    }),
                    tags: vec![AxisTag {
                        words: "44.5 %".into(),
                        colour: palette.amber,
                        y: 44.5,
                    }],
                    ..blank_week("week-5h-limit")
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

    for palette in [&SPRING_NIGHT, &LIGHT] {
        let ladder: Vec<[f64; 2]> = (0..7u8)
            .flat_map(|d| {
                let x0 = f64::from(d) * (100.0 / 7.0);
                let x1 = (f64::from(d + 1) * (100.0 / 7.0)).min(100.0);
                [[x0, x1], [x1, x1]]
            })
            .collect();
        let plot_rect = Rc::new(Cell::new(Rect::NOTHING));
        let plot_rect_out = Rc::clone(&plot_rect);
        let mut h = prw_ui::kit_harness::builder(palette, set_up)
            .with_size(vec2(640.0, 300.0))
            .build_ui(move |ui| {
                ui.horizontal_wrapped(|ui| {
                    legend(
                        ui,
                        &[
                            Swatch::stepped("Daily budget", palette.amber_mark),
                            Swatch::dotted("Estimated usage", palette.faint),
                        ],
                    );
                });
                let plot = WeekPlot {
                    week_colour: palette.muted,
                    day_marks: vec![(14.3, "Mon"), (28.6, "Tue")],
                    staircase: vec![[0.0, 100.0], [100.0, 100.0]],
                    daily_ladder: ladder.clone(),
                    week_line: vec![[10.0, 8.0], [100.0, 100.0]],
                    used: vec![[0.0, 0.0], [10.0, 8.0]],
                    ahead: vec![[10.0, 8.0], [100.0, 52.0]],
                    ..blank_week("week-daily-ladder")
                };
                plot_rect_out.set(WeekChart::show(ui, &plot).response.rect);
            });
        h.run_steps(2);
        assert!(h.query_by_label("Daily budget").is_some());
        assert!(h.query_by_label("Estimated usage").is_some());

        let rect = plot_rect.get();
        let amber_points = points_in(&h.output().shapes, palette.amber_mark)
            .into_iter()
            .filter(|p| rect.contains(*p))
            .count();
        assert!(
            amber_points >= 14,
            "Daily budget ladder must draw 14 amber points inside plot, got {amber_points}"
        );

        let red = palette.red_mark.gamma_multiply(0.8);
        let red_points = points_in(&h.output().shapes, red).len();
        let mut h_no_stair = prw_ui::kit_harness::builder(palette, set_up)
            .with_size(vec2(640.0, 260.0))
            .build_ui(move |ui| {
                let plot = WeekPlot {
                    week_colour: palette.muted,
                    ..blank_week("week-hline-only")
                };
                let _ = WeekChart::show(ui, &plot);
            });
        h_no_stair.run_steps(2);
        let baseline_red = points_in(&h_no_stair.output().shapes, red).len();
        assert!(
            baseline_red > 0,
            "100.0 HLine must draw red points in baseline chart"
        );
        assert_eq!(
            red_points, baseline_red,
            "staircase at 100.0 must not duplicate the 100.0 HLine ({red_points} vs {baseline_red})"
        );
    }
}

#[test]
fn week_chart_keeps_100_hline_when_staircase_starts_after_zero() {
    let plot_rect = Rc::new(Cell::new(Rect::NOTHING));
    let plot_rect_out = Rc::clone(&plot_rect);
    let mut h = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(640.0, 260.0))
        .build_ui(move |ui| {
            let plot = WeekPlot {
                week_colour: SPRING_NIGHT.muted,
                staircase: vec![[40.0, 100.0], [100.0, 100.0]],
                week_line: vec![[40.0, 40.0], [100.0, 100.0]],
                used: vec![[0.0, 0.0], [40.0, 40.0]],
                ..blank_week("week-partial-staircase-100")
            };
            plot_rect_out.set(WeekChart::show(ui, &plot).response.rect);
        });
    h.run_steps(2);
    let left_x = points_in(&h.output().shapes, SPRING_NIGHT.red.gamma_multiply(0.8))
        .into_iter()
        .map(|p| p.x)
        .fold(f32::INFINITY, f32::min);
    let rect = plot_rect.get();
    assert!(
        left_x < rect.left() + rect.width() * 0.25,
        "100 % HLine must cover [0..40], min red x = {left_x} vs plot {rect:?}"
    );
}

#[test]
fn day_chart_clips_5h_ladder_and_hides_label_below_floor() {
    use prw_ui::daychart::{DayChart, DayClip, DayHour};

    let y_floor = Rc::new(Cell::new(0.0_f32));
    let y_floor_out = Rc::clone(&y_floor);
    let hours = [DayHour {
        hour: 0,
        total: 1.0,
        builds: 0.0,
        prwatch: 0.5,
        sessions: 0.5,
    }];
    let active_5h = Some(DayClip {
        x0: 10.0,
        x1: 15.0,
        left_in: true,
        right_in: true,
        used: 50.0,
    });
    let mut h_partial = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(640.0, 400.0))
        .build_ui(move |ui| {
            let day = DayPlot {
                used: &[[0.0, 0.0], [12.0, 10.0]],
                hours: &hours,
                active_5h,
                five_h_ladder: &[[10.0, -10.0], [15.0, -10.0], [15.0, 10.0], [20.0, 10.0]],
                five_h_label: Some("5h limit · 90 %"),
                ..blank_day("day-5h-partial-clip")
            };
            y_floor_out.set(DayChart::show(ui, &day).y_floor_px);
        });
    h_partial.run_steps(2);
    assert!(
        h_partial.query_by_label("5h limit · 90 %").is_none(),
        "label must hide when first rung is below floor"
    );
    let low_y = points_in(&h_partial.output().shapes, SPRING_NIGHT.violet)
        .into_iter()
        .map(|p| p.y)
        .fold(f32::NEG_INFINITY, f32::max);
    assert!(
        (low_y - y_floor.get()).abs() <= 1.0,
        "violet ladder must reach floor {} and go no lower, got y={low_y}",
        y_floor.get()
    );

    let mut h_visible = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(640.0, 400.0))
        .build_ui(move |ui| {
            let day = DayPlot {
                used: &[[0.0, 0.0], [12.0, 10.0]],
                hours: &hours,
                active_5h,
                five_h_ladder: &[[10.0, 10.0], [15.0, 10.0]],
                five_h_label: Some("5h limit · 90 %"),
                ..blank_day("day-5h-visible")
            };
            let _ = DayChart::show(ui, &day);
        });
    h_visible.run_steps(2);
    assert!(
        h_visible.query_by_label("5h limit").is_some(),
        "5h limit legend must show when ladder is inside plot"
    );
    assert!(
        h_visible.query_by_label("5h limit · 90 %").is_some(),
        "5h limit label must show when first rung is inside plot"
    );

    let mut h_all_below = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(640.0, 400.0))
        .build_ui(move |ui| {
            let day = DayPlot {
                base: 100.0,
                week_colour: SPRING_NIGHT.violet,
                used: &[[0.0, 2.0], [12.0, 10.0]],
                active_5h,
                five_h_ladder: &[[10.0, -15.0], [15.0, -15.0]],
                five_h_label: Some("5h limit · 90 %"),
                ..blank_day("day-5h-all-below")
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

#[test]
fn light_charts_and_stripe_button_use_mark_and_guide_colours() {
    use prw_ui::daychart::{DayChart, DayHour};
    use prw_ui::fivehourchart::{FiveHourChart, FiveHourPlot};
    use prw_ui::icons::Icon;
    use prw_ui::stripebutton::{StripeButton, StripeColours};
    use prw_ui::tabs::TabMark;
    use prw_ui::themes::{LIGHT, SPRING};

    fn circles(shape: &Shape, out: &mut Vec<Color32>) {
        match shape {
            Shape::Circle(c) => out.push(c.fill),
            Shape::Vec(list) => list.iter().for_each(|s| circles(s, out)),
            _ => {}
        }
    }

    for p in [&LIGHT, &SPRING] {
        let mut h = prw_ui::kit_harness::builder(p, |ctx| {
            prw_ui::kit_harness::semibold_as_regular(ctx);
            egui_extras::install_image_loaders(ctx);
        })
        .with_size(vec2(640.0, 260.0))
        .build_ui(move |ui| {
            let plot = WeekPlot {
                week_colour: p.green_mark,
                daily_ladder: vec![[0.0, 14.0], [14.0, 14.0]],
                week_line: vec![[0.0, 0.0], [100.0, 100.0]],
                pause_line: vec![[0.0, 10.0], [100.0, 100.0]],
                go_on_line: vec![[0.0, 5.0], [100.0, 95.0]],
                prwatch: vec![[0.0, 0.0], [40.0, 10.0]],
                builds: vec![[0.0, 0.0], [40.0, 20.0]],
                used: vec![[0.0, 0.0], [40.0, 35.0]],
                ahead: vec![[40.0, 35.0], [100.0, 90.0]],
                ..blank_week("light-week-marks")
            };
            let _ = WeekChart::show(ui, &plot);
        });
        h.run_steps(2);
        let shapes = &h.output().shapes;
        assert!(
            !points_in(shapes, p.guide).is_empty(),
            "Calendar uses guide"
        );
        assert!(
            !points_in(shapes, p.amber_mark).is_empty(),
            "daily_ladder uses amber_mark"
        );
        assert!(
            !points_in(shapes, p.mark(p.builds)).is_empty(),
            "builds and week_line use mark(builds)"
        );
        assert!(
            !points_in(shapes, p.prwatch_mark).is_empty(),
            "prwatch uses prwatch_mark"
        );
        assert!(
            !points_in(shapes, p.violet_mark).is_empty(),
            "pause uses violet_mark"
        );
        assert!(
            !points_in(shapes, p.green_mark).is_empty(),
            "go_on and week_colour use green_mark"
        );
        assert!(
            points_in(shapes, p.muted).is_empty(),
            "dotted ahead must match week_colour, not muted"
        );
    }

    let hours = [DayHour {
        hour: 0,
        total: 4.0,
        builds: 1.5,
        prwatch: 1.0,
        sessions: 1.5,
    }];
    let mut day_h = prw_ui::kit_harness::builder(&LIGHT, |ctx| {
        prw_ui::kit_harness::semibold_as_regular(ctx);
        egui_extras::install_image_loaders(ctx);
    })
    .with_size(vec2(640.0, 420.0))
    .build_ui(move |ui| {
        let day = DayPlot {
            from: 0.0,
            to: 24.0,
            floor: 0.0,
            high: 30.0,
            week_colour: LIGHT.green_mark,
            used: &[[0.0, 0.0], [12.0, 12.0]],
            builds: &[[0.0, 0.0], [12.0, 4.0]],
            prwatch: &[[0.0, 0.0], [12.0, 8.0]],
            calendar: &[[0.0, 0.0], [24.0, 24.0]],
            pause: &[[0.0, 10.0], [24.0, 28.0]],
            go_on: &[[0.0, 5.0], [24.0, 22.0]],
            hours: &hours,
            show_gate_legend: true,
            ..blank_day("light-day-marks")
        };
        let _ = DayChart::show(ui, &day);
    });
    day_h.run_steps(2);
    let day_shapes = &day_h.output().shapes;
    assert!(
        !points_in(day_shapes, LIGHT.guide).is_empty(),
        "DayChart Calendar uses guide"
    );
    assert!(
        !points_in(day_shapes, LIGHT.violet_mark).is_empty(),
        "DayChart pause uses violet_mark"
    );
    assert!(
        !points_in(day_shapes, LIGHT.green_mark).is_empty(),
        "DayChart go_on uses green_mark"
    );

    let ticks = [
        "09:00".into(),
        "10:00".into(),
        "11:00".into(),
        "12:00".into(),
        "13:00".into(),
        "14:00".into(),
    ];
    let mut fh_h = prw_ui::kit_harness::builder(&LIGHT, |ctx| {
        prw_ui::kit_harness::semibold_as_regular(ctx);
        egui_extras::install_image_loaders(ctx);
    })
    .with_size(vec2(640.0, 320.0))
    .build_ui(move |ui| {
        let fh = FiveHourPlot {
            id: "light-5h-marks",
            start_ms: 0,
            now_h: 2.5,
            used: 60.0,
            pace_now: 50.0,
            reset_hm: "14:00",
            ticks: &ticks,
            used_pts: &[[0.0, 0.0], [2.5, 60.0]],
            builds_pts: &[[0.0, 0.0], [2.5, 20.0]],
            prwatch_pts: &[[0.0, 0.0], [2.5, 35.0]],
            has_split: true,
            summary: "60 % of 5h window used",
        };
        let _ = FiveHourChart::show(ui, &fh);
    });
    fh_h.run_steps(2);
    assert!(
        !points_in(&fh_h.output().shapes, LIGHT.amber_mark).is_empty(),
        "FiveHourChart over-pace line uses amber_mark"
    );

    let mut stripe_h = prw_ui::kit_harness::builder(&LIGHT, |ctx| {
        egui_extras::install_image_loaders(ctx);
    })
    .with_size(vec2(120.0, 100.0))
    .build_ui(|ui| {
        for (name, mark) in [("Wait", TabMark::Waits), ("Unread", TabMark::Unread)] {
            StripeButton {
                icon: Icon::Plus,
                name,
                label: None,
                width: prw_ui::theme::TOOL_BUTTON,
                badge: None,
                mark,
                colours: StripeColours::plain(&LIGHT),
            }
            .show(ui, false, egui::Sense::click());
        }
    });
    stripe_h.run_steps(2);
    let mut dot_fills = Vec::new();
    for clipped in &stripe_h.output().shapes {
        circles(&clipped.shape, &mut dot_fills);
    }
    assert!(
        dot_fills.contains(&LIGHT.amber_mark),
        "StripeButton Waits dot uses amber_mark, got {dot_fills:?}"
    );
    assert!(
        dot_fills.contains(&LIGHT.blue_mark),
        "StripeButton Unread dot uses blue_mark, got {dot_fills:?}"
    );
}

#[test]
fn figures_wrap_long_values_and_notes_within_docked_width() {
    let docked = 440.0_f32;
    let long_note = "at this week's pace with extra detail that must wrap inside a docked right rail without overflowing";
    let figs = vec![
        Figure {
            name: "5-hour window".into(),
            value: "45 %".into(),
            tone: Tone::Plain,
            pills: vec![],
            note: "Resets 15:00".into(),
        },
        Figure {
            name: "Runs out".into(),
            value: "Not before Mon 07:00".into(),
            tone: Tone::Green,
            pills: vec![],
            note: long_note.into(),
        },
    ];
    let mut h = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(docked, 400.0))
        .build_ui(move |ui| figures(ui, &figs));
    h.run_steps(2);
    let note_rect = h.get_by_label(long_note).rect();
    assert!(
        note_rect.right() <= docked + 1.0,
        "KPI note {note_rect:?} overflows docked width {docked}"
    );
}

#[test]
fn shared_daily_ladder_steps_monotonically_from_zero_to_hundred() {
    let ladder = WeekChart::daily_ladder();
    assert_eq!(ladder.len(), 14);
    assert!((ladder[0][0] - 0.0).abs() < 1e-9);
    assert!((ladder[0][1] - 100.0 / 7.0).abs() < 1e-6);
    assert_eq!(ladder[13], [100.0, 100.0]);
    for d in 0..7usize {
        let a = ladder[d * 2];
        let b = ladder[d * 2 + 1];
        assert!(
            (a[1] - b[1]).abs() < 1e-9,
            "day {d} flat shelf: {a:?} {b:?}"
        );
        assert!(a[0] < b[0], "day {d} x advances");
        if d > 0 {
            let prev = ladder[d * 2 - 1];
            assert!((a[0] - prev[0]).abs() < 1e-9, "day {d} vertical riser");
            assert!(a[1] > prev[1], "day {d} rises");
        }
    }
}

#[test]
fn shared_usage_panel_renders_at_docked_width_with_daily_budget_optional_builds_and_day_drill_down()
{
    use prw_ui::collision::{assert_no_collisions, watch};
    use prw_ui::usage::Mark;
    use prw_ui::usagepanel::{
        week_interactive, week_legend, DayHit, FollowControl, FollowToggle, ModePicker,
        OtherSourceRow, UsageChartView, UsagePanel, WeekLegendLabels,
    };

    let labels = WeekLegendLabels {
        week_line: "The week's line",
        staircase: "Workdays",
        staircase_always: false,
        ahead: "At this pace",
        ring: "PR Watch goes on",
        extra: "Extra usage",
    };

    let mut no_builds = blank_week("panel-no-builds");
    no_builds.daily_ladder = WeekChart::daily_ladder();
    no_builds.prwatch = vec![[0.0, 0.0], [40.0, 12.0]];
    no_builds.used = vec![[0.0, 0.0], [40.0, 36.0]];
    let app_swatches = week_legend(&no_builds, &labels, &SPRING_NIGHT);
    assert!(app_swatches.iter().any(|s| s.name == "Daily budget"
        && s.kind == Mark::Stepped
        && s.colour == SPRING_NIGHT.amber_mark));
    assert!(app_swatches.iter().all(|s| s.name != "Builds"));

    let mut with_builds = blank_week("panel-with-builds");
    with_builds.daily_ladder = WeekChart::daily_ladder();
    with_builds.builds = vec![[0.0, 0.0], [40.0, 18.0]];
    with_builds.used = vec![[0.0, 0.0], [40.0, 36.0]];
    let dev_swatches = week_legend(&with_builds, &labels, &SPRING_NIGHT);
    assert!(dev_swatches.iter().any(|s| s.name == "Builds"));

    let docked = 440.0_f32;
    let picked_view = Rc::new(Cell::new(None::<UsageChartView>));
    let picked_view_in = Rc::clone(&picked_view);
    let clicked_day = Rc::new(Cell::new(None::<i64>));
    let clicked_day_in = Rc::clone(&clicked_day);
    let plot_rect = Rc::new(Cell::new(Rect::NOTHING));
    let plot_rect_in = Rc::clone(&plot_rect);

    let mut h = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(docked, 760.0))
        .build_ui(move |ui| {
            watch(ui.ctx());
            let figs = sample_figures();
            let options = ["Whole week", "Workdays", "Calendar"];
            let other = [OtherSourceRow {
                name: "Antigravity Gemini".into(),
                words: "12 % week used".into(),
                colour: SPRING_NIGHT.muted,
            }];
            let mut plot = blank_week("panel-docked-440");
            plot.daily_ladder = WeekChart::daily_ladder();
            plot.used = vec![[0.0, 0.0], [50.0, 42.0]];
            plot.prwatch = vec![[0.0, 0.0], [50.0, 14.0]];
            let swatches = week_legend(&plot, &labels, &SPRING_NIGHT);
            let panel = UsagePanel {
                figures: &figs,
                error: None,
                view: UsageChartView::Week,
                has_5h: true,
                mode: Some(ModePicker {
                    label: "PR Watch may use",
                    id: "panel-docked-mode",
                    selected: "Calendar",
                    options: &options,
                    notes: &[],
                    enabled: true,
                    follow: Some(FollowToggle {
                        label: "Follow the week's line",
                        hover: "",
                        on: false,
                        enabled: true,
                        control: FollowControl::CheckBox,
                    }),
                }),
                week_legend: Some(&swatches),
                other_sources_title: None,
                other_sources_id: "panel-docked-other",
                other_sources: &other,
                separate_sections: false,
            };
            let out = panel.show(
                ui,
                &mut (),
                |ui, _, ()| {
                    let hit = week_interactive(
                        ui,
                        egui::Id::unique("panel-docked-lit"),
                        &mut plot,
                        |x| {
                            (0.0..=100.0).contains(&x).then_some(DayHit {
                                start: 1_700_000_000,
                                from: 0.0,
                                to: 100.0,
                                allowed: None,
                            })
                        },
                        |_, _, _| {},
                    );
                    plot_rect_in.set(hit.response.rect);
                    if let Some(day) = hit.clicked_day {
                        clicked_day_in.set(Some(day));
                    }
                },
                |_, ()| {},
            );
            if let Some(v) = out.view_picked {
                picked_view_in.set(Some(v));
            }
        });
    h.run_steps(2);
    assert_no_collisions(
        &h.ctx,
        &h.output().shapes,
        Rect::from_min_size(egui::Pos2::ZERO, vec2(docked, 760.0)),
    );
    assert!(h.query_by_label("Daily budget").is_some());
    assert!(h.query_by_label("Builds").is_none());
    assert!(
        !points_in(&h.output().shapes, SPRING_NIGHT.amber_mark).is_empty(),
        "daily_ladder amber staircase painted"
    );

    let center = plot_rect.get().center();
    h.hover_at(center);
    h.run_steps(2);
    h.event(egui::Event::PointerButton {
        pos: center,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    h.step();
    h.event(egui::Event::PointerButton {
        pos: center,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    h.run_steps(2);
    assert_eq!(clicked_day.get(), Some(1_700_000_000));

    h.get_by_label("Day").click();
    h.run_steps(2);
    assert_eq!(picked_view.get(), Some(UsageChartView::Day));
}

#[test]
fn week_chart_spend_label_does_not_panic_in_narrow_frames() {
    for width in 60u16..=180 {
        let mut h = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
            .with_size(vec2(f32::from(width), 260.0))
            .build_ui(move |ui| {
                let plot = WeekPlot {
                    spend: Some(SpendBand {
                        base: vec![[0.0, 0.0], [50.0, 40.0]],
                        top: vec![[0.0, 10.0], [50.0, 50.0]],
                        label: "+12.5 %".into(),
                        end: None,
                    }),
                    used: vec![[0.0, 0.0], [50.0, 45.0]],
                    ..blank_week("week-narrow-spend")
                };
                let _ = WeekChart::show(ui, &plot);
            });
        h.run_steps(2);
    }
}

#[test]
fn week_chart_shifted_spend_label_stays_inside_left_inset() {
    let plot_rect = Rc::new(Cell::new(Rect::NOTHING));
    let plot_rect_in = Rc::clone(&plot_rect);
    let label = "Spend +12.5 %";
    let mut h = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(170.0, 260.0))
        .build_ui(move |ui| {
            let plot = WeekPlot {
                spend: Some(SpendBand {
                    base: vec![[0.0, 0.0], [60.0, 40.0]],
                    top: vec![[0.0, 10.0], [60.0, 50.0]],
                    label: label.into(),
                    end: Some(RunOut {
                        x: 55.0,
                        label: "Thu 12:00".into(),
                    }),
                }),
                used: vec![[0.0, 0.0], [55.0, 45.0]],
                ..blank_week("week-shifted-spend")
            };
            let out = WeekChart::show(ui, &plot);
            plot_rect_in.set(out.response.rect);
        });
    h.run_steps(2);
    let frame = plot_rect.get();
    let texts = painted_texts(&h, &[label]);
    assert_eq!(texts.len(), 1, "expected spend label to be painted");
    let (_, rect) = &texts[0];
    assert!(
        rect.left() >= frame.left() + 6.0 - 0.5,
        "shifted spend label {rect:?} crossed left inset of {frame:?}"
    );
    assert!(
        rect.right() <= frame.right() - 6.0 + 0.5,
        "shifted spend label {rect:?} crossed right inset of {frame:?}"
    );
}

#[test]
fn week_chart_vline_label_does_not_panic_when_taller_than_frame() {
    let tall_label = vec!["Sun 06:00"; 20].join("\n");
    let mut h = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(320.0, 260.0))
        .build_ui(move |ui| {
            let plot = WeekPlot {
                run_out: Some(RunOut {
                    x: 80.0,
                    label: tall_label.clone(),
                }),
                spend: Some(SpendBand {
                    base: vec![[0.0, 0.0], [50.0, 40.0]],
                    top: vec![[0.0, 10.0], [50.0, 50.0]],
                    label: "+12.5 %".into(),
                    end: Some(RunOut {
                        x: 60.0,
                        label: tall_label.clone(),
                    }),
                }),
                used: vec![[0.0, 0.0], [50.0, 45.0]],
                ..blank_week("week-short-frame")
            };
            let _ = WeekChart::show(ui, &plot);
        });
    h.run_steps(2);
}
