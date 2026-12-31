use egui::accesskit::Role;
use egui::epaint::{ClippedShape, Shape};
use egui::{pos2, vec2, Color32, Context, Pos2, Rect, Sense, Ui, Vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use prw_ui::collision::{assert_no_collisions, watch};
use prw_ui::daychart::{DayChart, DayHour, DayPlot};
use prw_ui::fivehourchart::{FiveHourChart, FiveHourPlot};
use prw_ui::gatecontrols::{GateControls, GateSpec, GateUnit};
use prw_ui::theme::{install, Tone, SPRING_NIGHT};
use prw_ui::usage::{figures, keep_beside, Figure, FigurePill};
use prw_ui::weekchart::{RunOut, SpendBand, WeekChart, WeekPlot, WindowLimit};
use std::cell::Cell;
use std::rc::Rc;

const NARROW: f32 = 420.0;
const HIGH: f32 = 420.0;
const DASH: f32 = 20.0;

fn set_up(ctx: &Context) {
    install(ctx, &SPRING_NIGHT);
    prw_ui::kit_harness::semibold_as_regular(ctx);
    egui_extras::install_image_loaders(ctx);
    watch(ctx);
}

fn drawn(width: f32, draw: impl FnMut(&mut Ui) + 'static) -> Harness<'static> {
    let mut h = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(width, HIGH))
        .build_ui(draw);
    h.run_steps(2);
    h
}

fn words(h: &Harness<'_>) -> Vec<(String, Rect, Color32)> {
    h.output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Text(text) => Some((
                text.galley.text().to_string(),
                text.visual_bounding_rect(),
                text.override_text_color.unwrap_or(text.fallback_color),
            )),
            _ => None,
        })
        .collect()
}

fn shown(h: &Harness<'_>, wanted: &str) -> (Rect, Color32) {
    let all = words(h);
    let found = all.iter().find(|(text, ..)| text == wanted);
    let (_, rect, ink) = found.unwrap_or_else(|| panic!("no {wanted:?} in {all:?}"));
    (*rect, *ink)
}

fn crosses(rect: Rect, a: Pos2, b: Pos2) -> bool {
    (0..=200u8)
        .map(|k| a.lerp(b, f32::from(k) / 200.0))
        .any(|at| rect.contains(at))
}

fn dashed_through(shapes: &[ClippedShape], rect: Rect) -> usize {
    shapes
        .iter()
        .filter(|clipped| match &clipped.shape {
            Shape::LineSegment { points, .. } => {
                points[0].distance(points[1]) < DASH && crosses(rect, points[0], points[1])
            }
            _ => false,
        })
        .count()
}

fn lines_through(shapes: &[ClippedShape], rect: Rect) -> usize {
    shapes
        .iter()
        .filter(|clipped| match &clipped.shape {
            Shape::LineSegment { points, .. } => {
                points[0].distance(points[1]) < DASH && crosses(rect, points[0], points[1])
            }
            Shape::Path(path) if !path.closed => path
                .points
                .windows(2)
                .any(|pair| crosses(rect, pair[0], pair[1])),
            _ => false,
        })
        .count()
}

fn day(hours: &[DayHour]) -> DayPlot<'_> {
    DayPlot {
        id: "day-labels",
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
        floor: 10.0,
        high: 30.0,
        week_colour: SPRING_NIGHT.green,
        used: &[[28.5, 10.0], [36.0, 20.0]],
        builds: &[],
        prwatch: &[],
        calendar: &[],
        allowed: &[],
        pause: &[],
        go_on: &[],
        steps: &[],
        steps_name: "Workdays",
        zig: &[],
        extra: &[],
        extra_label: None,
        cross: None,
        room: None,
        hours,
        totals: None,
        active_5h: None,
        five_h_ladder: &[],
        five_h_label: None,
        lit_line: None,
        show_gate_legend: true,
        note: "",
    }
}

fn five_hours(now_h: f64, used: f64) -> Harness<'static> {
    drawn(NARROW, move |ui| {
        let ticks = ["09:00", "10:00", "11:00", "12:00", "13:00", "14:00"].map(String::from);
        let _ = FiveHourChart::show(
            ui,
            &FiveHourPlot {
                id: "five-labels",
                start_ms: 0,
                now_h,
                used,
                pace_now: now_h * 20.0,
                reset_hm: "14:00",
                ticks: &ticks,
                used_pts: &[[0.0, 0.0], [now_h, used]],
                builds_pts: &[],
                prwatch_pts: &[],
                has_split: false,
                summary: "",
            },
        );
    })
}

fn week(id: &'static str) -> WeekPlot {
    WeekPlot {
        id,
        top: 104.0,
        week_colour: SPRING_NIGHT.amber,
        day_marks: vec![(14.3, "Tue"), (28.6, "Wed")],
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
        used: vec![[0.0, 0.0], [10.0, 40.0]],
        ahead: vec![],
        run_out: None,
        five_h_limit: None,
        lit_line: None,
        tags: vec![],
    }
}

#[test]
fn no_hour_name_is_cut_at_the_right_edge_of_a_day() {
    for start_min in [1, 6, 30, 59] {
        let right = Rc::new(Cell::new(0.0_f32));
        let seen = Rc::clone(&right);
        let h = drawn(NARROW, move |ui| {
            let plot = DayPlot {
                start_min,
                ..day(&[])
            };
            seen.set(DayChart::show(ui, &plot).response.rect.right());
        });
        let names: Vec<_> = words(&h)
            .into_iter()
            .filter(|w| w.0.len() == 2 && w.0.parse::<u8>().is_ok())
            .collect();
        assert!(names.iter().any(|w| w.0 == "12"), "{names:?}");
        for (name, rect, _) in names {
            assert!(
                rect.right() <= right.get(),
                "{name} ends at {} past the chart's edge {}, from minute {start_min}",
                rect.right(),
                right.get()
            );
        }
    }
}

#[test]
fn a_day_with_the_week_used_up_says_100_once() {
    let h = drawn(NARROW, |ui| {
        let _ = DayChart::show(
            ui,
            &DayPlot {
                floor: 100.0,
                high: 101.0,
                used: &[[28.5, 100.0], [36.0, 100.0]],
                ..day(&[])
            },
        );
    });
    let hundreds = words(&h).iter().filter(|w| w.0 == "100 %").count();
    assert_eq!(hundreds, 1);
}

#[test]
fn a_day_high_in_the_week_fills_the_chart_as_a_low_one_does() {
    let room_above = |floor: f64| {
        let out = Rc::new(Cell::new(0.0_f64));
        let seen = Rc::clone(&out);
        drawn(NARROW, move |ui| {
            let high = floor + 10.0;
            let shown = DayChart::show(
                ui,
                &DayPlot {
                    floor,
                    high,
                    used: &[],
                    ..day(&[])
                },
            );
            seen.set(shown.y_max - high);
        });
        out.get()
    };
    assert!((room_above(90.0) - room_above(0.0)).abs() < 1e-6);
}

#[test]
fn the_hours_of_a_narrow_day_are_as_strong_as_of_a_wide_one() {
    for width in [320.0, NARROW, 1200.0] {
        let h = drawn(width, |ui| {
            let _ = DayChart::show(ui, &day(&[]));
        });
        for hour in ["00", "03", "12", "21"] {
            assert_eq!(
                shown(&h, hour).1,
                SPRING_NIGHT.faint,
                "{hour} at {width} px"
            );
        }
        assert_no_collisions(
            &h.ctx,
            &h.output().shapes,
            Rect::from_min_size(Pos2::ZERO, vec2(width, HIGH)),
        );
    }
}

#[test]
fn the_hours_of_a_narrow_5h_window_are_as_strong_as_the_percents() {
    let h = five_hours(2.0, 20.0);
    for hour in ["09:00", "12:00", "13:00"] {
        assert_eq!(shown(&h, hour).1, SPRING_NIGHT.faint, "{hour}");
    }
}

#[test]
fn no_line_runs_through_the_share_at_the_5h_line_s_end() {
    for (now_h, used) in [
        (0.4, 2.0),
        (0.4, 30.0),
        (1.0, 14.0),
        (1.5, 45.0),
        (2.5, 44.0),
        (2.5, 52.0),
        (3.0, 100.0),
        (3.5, 93.0),
        (4.8, 60.0),
        (4.8, 97.0),
    ] {
        let h = five_hours(now_h, used);
        let (label, _) = shown(&h, &format!("{used:.0} %"));
        assert_eq!(
            lines_through(&h.output().shapes, label.shrink(1.0)),
            0,
            "{used} % after {now_h} h"
        );
        let hour = shown(&h, "09:00").0;
        assert!(label.right() < NARROW && label.bottom() < hour.top());
    }
}

#[test]
fn each_hour_stands_between_the_day_and_its_bars() {
    let hours: Vec<DayHour> = (0..24)
        .map(|hour| DayHour {
            hour,
            total: 2.0,
            builds: 0.0,
            prwatch: 1.0,
            sessions: 1.0,
        })
        .collect();
    let edges = Rc::new(Cell::new((0.0_f32, 0.0_f32)));
    let seen = Rc::clone(&edges);
    let h = drawn(NARROW, move |ui| {
        let out = DayChart::show(ui, &day(&hours));
        seen.set((out.y_floor_px, out.y_strip_px.expect("the hours show")));
    });
    let (label, _) = shown(&h, "Each hour");
    let (floor, strip) = edges.get();
    assert!(
        label.top() >= floor && label.bottom() <= strip,
        "{label:?} between {floor} and {strip}"
    );
}

#[test]
fn a_day_s_legend_names_only_the_lines_it_draws() {
    let bare = drawn(NARROW, |ui| {
        let _ = DayChart::show(ui, &day(&[]));
    });
    for name in ["Calendar", "The week allows", "Workdays"] {
        assert!(bare.query_by_label(name).is_none(), "{name}");
    }
    let full = drawn(NARROW, |ui| {
        let _ = DayChart::show(
            ui,
            &DayPlot {
                calendar: &[[28.5, 11.0], [42.8, 25.0]],
                allowed: &[[28.5, 10.0], [42.8, 24.0]],
                steps: &[[28.5, 22.0], [42.8, 22.0]],
                ..day(&[])
            },
        );
    });
    for name in ["Calendar", "The week allows", "Workdays"] {
        assert!(full.query_by_label(name).is_some(), "{name}");
    }
}

#[test]
fn back_to_the_week_looks_like_a_link() {
    let h = drawn(1200.0, |ui| {
        ui.visuals_mut().override_text_color = Some(SPRING_NIGHT.text);
        let _ = DayChart::show(ui, &day(&[]));
    });
    assert_eq!(shown(&h, "Back to the week").1, SPRING_NIGHT.blue);
}

#[test]
fn runs_out_is_read_whole_however_early_the_week_runs_out() {
    for x in [3.0, 20.0, 60.0, 97.0] {
        let plot_rect = Rc::new(Cell::new(Rect::NOTHING));
        let seen = Rc::clone(&plot_rect);
        let h = drawn(NARROW, move |ui| {
            let mut plot = week("week-out");
            plot.run_out = Some(RunOut {
                x,
                label: "Thu 15:30".into(),
            });
            seen.set(WeekChart::show(ui, &plot).response.rect);
        });
        let (label, _) = shown(&h, "Runs out Thu 15:30");
        let frame = plot_rect.get();
        assert!(
            label.left() >= frame.left() && label.right() <= frame.right(),
            "at {x}: {label:?} in {frame:?}"
        );
    }
}

#[test]
fn the_line_that_ends_a_spend_does_not_run_through_its_share() {
    for end in [31.0, 97.0] {
        let h = drawn(NARROW, move |ui| {
            let mut plot = week("week-spend-end");
            plot.used.clear();
            plot.spend = Some(SpendBand {
                base: vec![[end - 1.0, 40.0], [end, 40.5]],
                top: vec![[end - 1.0, 50.0], [end, 50.5]],
                label: "+10 %".into(),
                end: Some(RunOut {
                    x: end,
                    label: String::new(),
                }),
            });
            let _ = WeekChart::show(ui, &plot);
        });
        let (share, _) = shown(&h, "+10 %");
        assert_eq!(
            lines_through(&h.output().shapes, share),
            0,
            "{end}: {share:?}"
        );
    }
}

#[test]
fn the_spend_label_and_the_5h_limit_stand_apart() {
    let h = drawn(NARROW, |ui| {
        let mut plot = week("week-spend-limit");
        plot.spend = Some(SpendBand {
            base: vec![[30.0, 40.0], [60.0, 60.0]],
            top: vec![[30.0, 50.0], [60.0, 70.0]],
            label: "+10 %".into(),
            end: None,
        });
        plot.five_h_limit = Some(WindowLimit {
            x0: 28.0,
            x1: 31.0,
            y: 52.0,
            label: "5h limit · 52 %".into(),
        });
        let _ = WeekChart::show(ui, &plot);
    });
    let (spend, _) = shown(&h, "+10 %");
    let (limit, _) = shown(&h, "5h limit · 52 %");
    assert!(!spend.intersects(limit), "{spend:?} over {limit:?}");
}

fn held_week() -> Vec<Figure> {
    ["This week", "Calendar"]
        .map(|name| Figure {
            name: name.into(),
            value: "62.0 %".into(),
            tone: Tone::Plain,
            pills: vec![FigurePill {
                words: "Waits: week line · goes on about Thu 09:10".into(),
                tone: Tone::Amber,
                hover: String::new(),
            }],
            note: "Resets Mon 07:00".into(),
        })
        .to_vec()
}

#[test]
fn a_long_pill_stays_inside_its_pane() {
    for width in [220.0, NARROW] {
        let h = drawn(width, |ui| figures(ui, &held_week()));
        let frame = Rect::from_min_size(pos2(0.0, 0.0), vec2(width, HIGH));
        assert_no_collisions(&h.ctx, &h.output().shapes, frame);
        for clipped in &h.output().shapes {
            if let Shape::Rect(one) = &clipped.shape {
                assert!(one.rect.right() <= width, "{:?} at {width}", one.rect);
            }
        }
    }
}

#[test]
fn stacked_figures_stand_apart() {
    let h = drawn(NARROW, |ui| figures(ui, &held_week()));
    let all = words(&h);
    let note = all.iter().find(|w| w.0 == "Resets Mon 07:00");
    let name = all.iter().find(|w| w.0 == "Calendar");
    let gap = name.expect("a second name").1.top() - note.expect("a first note").1.bottom();
    assert!(gap >= prw_ui::theme::SMALL_GAP, "{gap}");
}

#[test]
fn a_name_kept_beside_its_control_shares_its_middle_and_breaks_a_row_only_for_good() {
    const CONTROL: Vec2 = vec2(120.0, prw_ui::theme::CONTROL_HIGH);
    let rects = |width: f32| {
        let out = Rc::new(Cell::new([Rect::NOTHING; 3]));
        let seen = Rc::clone(&out);
        drawn(width, move |ui| {
            ui.horizontal_wrapped(|ui| {
                let before = ui.label("before").rect;
                keep_beside(ui, "until", CONTROL.x);
                let name = ui.label("until").rect;
                let control = ui.allocate_exact_size(CONTROL, Sense::hover()).0;
                seen.set([before, name, control]);
            });
        });
        out.get()
    };
    let [before, name, control] = rects(200.0);
    assert!(
        name.top() > before.bottom(),
        "{name:?} goes under {before:?}"
    );
    assert!((name.center().y - control.center().y).abs() < 1.0);
    let [before, name, _] = rects(150.0);
    assert!(
        (name.center().y - before.center().y).abs() < 1.0,
        "no row has room for both, so the name stays"
    );
}

fn corner(value: f64) -> GateSpec {
    GateSpec {
        key: "corner",
        line_key: None,
        value,
        lo: 0.0,
        hi: 10.0,
        step: 0.1,
        unit: GateUnit::None,
        label: "Corner",
        hover: "",
        note: "".into(),
        then: None,
        bad: None,
        read_only: false,
        amber: false,
    }
}

fn corner_row(width: f32, value: f64) -> Harness<'static> {
    drawn(width, move |ui| {
        ui.horizontal_wrapped(|ui| {
            let _ = GateControls::row_control(ui, &corner(value));
        });
    })
}

#[test]
fn the_corner_s_number_stays_beside_its_slider() {
    for width in [200.0, NARROW] {
        for value in ["0", "0.5", "4.4", "10"] {
            let h = corner_row(width, value.parse().unwrap());
            let (sharp, number) = (shown(&h, "Sharp").0, shown(&h, value).0);
            assert!(
                (sharp.center().y - number.center().y).abs() < 4.0 && number.right() <= width,
                "{width}: {sharp:?} {number:?}"
            );
        }
    }
}

#[test]
fn the_corner_s_number_and_track_keep_up_with_a_drag() {
    let mut h = corner_row(200.0, 0.0);
    let track = |h: &Harness<'_>| h.get_by_role_and_label(Role::Slider, "Corner").rect();
    let before = track(&h);
    h.drag_at(before.left_center());
    h.step();
    h.hover_at(before.center());
    h.step();
    let value = h
        .get_by_role_and_label(Role::Slider, "Corner")
        .accesskit_node()
        .numeric_value()
        .unwrap();
    assert!(value > 1.0, "the drag moved it: {value}");
    shown(&h, &GateControls::tenth(value));
    assert_eq!(
        track(&h),
        before,
        "the track keeps its width under the pointer"
    );
}

#[test]
fn week_chart_day_hover_and_quiet_band_show_on_spring_light() {
    let spring = &prw_ui::themes::SPRING;
    let mut h = prw_ui::kit_harness::builder(spring, |ctx| {
        prw_ui::kit_harness::semibold_as_regular(ctx);
        egui_extras::install_image_loaders(ctx);
    })
    .with_size(vec2(NARROW, HIGH))
    .build_ui(|ui| {
        let mut plot = week("week-spring-bands");
        plot.lit_day = Some([14.3, 28.6]);
        plot.quiet_from = Some(71.4);
        let _ = WeekChart::show(ui, &plot);
    });
    h.run_steps(2);
    let hover_fill = prw_ui::theme::day_hover(spring);
    let quiet_fill = prw_ui::theme::quiet_band(spring);
    assert_ne!(prw_ui::theme::over(hover_fill, spring.bg), spring.bg);
    assert_ne!(prw_ui::theme::over(quiet_fill, spring.bg), spring.bg);
    let has_fill = |want: Color32| {
        h.output()
            .shapes
            .iter()
            .any(|clipped| match &clipped.shape {
                Shape::Rect(rect) => rect.fill == want,
                Shape::Mesh(mesh) => mesh.vertices.iter().any(|v| v.color == want),
                _ => false,
            })
    };
    assert!(has_fill(hover_fill), "Spring day hover band painted");
    assert!(has_fill(quiet_fill), "Spring quiet band painted");
}

#[test]
fn narrow_week_chart_keeps_run_out_and_spend_end_labels_clear_of_lines() {
    for x in [15.0, 85.0] {
        let plot_rect = Rc::new(Cell::new(Rect::NOTHING));
        let seen = Rc::clone(&plot_rect);
        let h = drawn(210.0, move |ui| {
            let mut plot = week("week-narrow-runout");
            plot.used.clear();
            plot.run_out = Some(RunOut {
                x,
                label: "Thu 15:30".into(),
            });
            seen.set(WeekChart::show(ui, &plot).response.rect);
        });
        let (label, _) = shown(&h, "Runs out Thu 15:30");
        let frame = plot_rect.get();
        assert!(
            label.left() >= frame.left() && label.right() <= frame.right(),
            "run_out at {x}: {label:?} in {frame:?}"
        );
        assert_eq!(
            dashed_through(&h.output().shapes, label.expand(3.0)),
            0,
            "run_out at {x} must keep clearance from dashed line"
        );
    }
    for x in [20.0, 70.0] {
        let plot_rect = Rc::new(Cell::new(Rect::NOTHING));
        let seen = Rc::clone(&plot_rect);
        let h = drawn(210.0, move |ui| {
            let mut plot = week("week-narrow-spend-end");
            plot.used.clear();
            plot.spend = Some(SpendBand {
                base: vec![[x - 5.0, 40.0], [x, 42.0]],
                top: vec![[x - 5.0, 50.0], [x, 52.0]],
                label: String::new(),
                end: Some(RunOut {
                    x,
                    label: "Fri 18:00".into(),
                }),
            });
            seen.set(WeekChart::show(ui, &plot).response.rect);
        });
        let (label, _) = shown(&h, "Fri 18:00");
        let frame = plot_rect.get();
        assert!(
            label.left() >= frame.left() && label.right() <= frame.right(),
            "spend.end at {x}: {label:?} in {frame:?}"
        );
        assert_eq!(
            dashed_through(&h.output().shapes, label.expand(3.0)),
            0,
            "spend.end at {x} must keep clearance from dashed line"
        );
    }
}

#[test]
fn week_chart_axis_tags_and_hover_pill_read_in_every_theme() {
    let mut short = Vec::new();
    for scheme in prw_ui::themes::Scheme::ALL {
        let p = scheme.palette;
        let marks = [
            ("amber_mark", p.amber_mark, 80.0),
            ("green_mark", p.green_mark, 60.0),
            ("red_mark", p.red_mark, 40.0),
            ("violet_mark", p.violet_mark, 20.0),
        ];
        let plot_rect = Rc::new(Cell::new(Rect::NOTHING));
        let seen = Rc::clone(&plot_rect);
        let mut h = prw_ui::kit_harness::builder(p, |ctx| {
            prw_ui::kit_harness::semibold_as_regular(ctx);
            egui_extras::install_image_loaders(ctx);
        })
        .with_size(vec2(NARROW, HIGH))
        .build_ui(move |ui| {
            let mut plot = week("week-contrast");
            plot.week_colour = p.amber_mark;
            plot.tags = marks
                .iter()
                .map(|(name, colour, y)| prw_ui::weekchart::AxisTag {
                    words: (*name).into(),
                    colour: *colour,
                    y: *y,
                })
                .collect();
            seen.set(WeekChart::show(ui, &plot).response.rect);
        });
        h.run_steps(2);
        h.hover_at(plot_rect.get().center());
        h.run_steps(2);

        for (name, _, _) in marks {
            let (_, ink) = shown(&h, name);
            let got = prw_ui::theme::contrast(ink, p.bg);
            if got < 4.5 {
                short.push(format!(
                    "{}: axis tag {name} on bg is {got:.2}:1 (< 4.5:1)",
                    scheme.name
                ));
            }
        }

        let pill_rect = h
            .output()
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                Shape::Rect(r) if r.fill == p.raised && r.stroke.color == p.amber_mark => {
                    Some(r.rect)
                }
                _ => None,
            })
            .unwrap_or_else(|| {
                panic!(
                    "{}: expected hover pill with raised fill and amber_mark border",
                    scheme.name
                )
            });

        let pill_ink = words(&h)
            .into_iter()
            .find_map(|(_, r, ink)| pill_rect.intersects(r).then_some(ink))
            .unwrap_or_else(|| {
                panic!(
                    "{}: expected hover pill text inside {pill_rect:?}",
                    scheme.name
                )
            });
        let got = prw_ui::theme::contrast(pill_ink, p.raised);
        if got < 4.5 {
            short.push(format!(
                "{}: hover pill text on raised is {got:.2}:1 (< 4.5:1)",
                scheme.name
            ));
        }
    }
    assert!(short.is_empty(), "{}", short.join("\n"));
}
