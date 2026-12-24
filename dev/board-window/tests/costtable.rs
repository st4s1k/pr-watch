use crate::common;
use common::{fold, running, saved, set, settle, texts_and_dots, H, WIDE};
use eframe::egui::accesskit::Role;
use egui_kittest::kittest::{By, NodeT, Queryable};
use prw_dev::costchart::hover_lines;
use prw_dev::costtable::{CostTable, ESTIMATES_SOURCE};
use prw_dev::reader::estimate::CostUnit;
use prw_dev::reader::itemcosts::{ChartRow, History, SizeRow};
use prw_dev::reader::settings::Rest;
use prw_dev::reader::sources::{Pool, Step, Way};
use prw_dev::session::masters::Masters;
use prw_dev::Recorder;
use serde_json::{json, Value};

const NONE: &str = "No item shipped since the record began.";

fn row(size: &str, items: usize, estimate: &str, real: &str) -> SizeRow {
    SizeRow {
        source: String::new(),
        size: size.into(),
        items,
        estimate: estimate.into(),
        real: real.into(),
    }
}

fn source_row(source: Step, size: &str, items: usize, estimate: &str, real: &str) -> SizeRow {
    SizeRow {
        source: source.short_name().into(),
        size: size.into(),
        items,
        estimate: estimate.into(),
        real: real.into(),
    }
}

fn four() -> Vec<SizeRow> {
    vec![
        row("S", 3, "1.5 %", "2 %"),
        row("M", 12, "10.5 %", "12.25 %"),
        row("L", 0, "–", "–"),
        row("XL", 0, "–", "–"),
    ]
}

fn with_rows(rows: &[SizeRow]) -> Value {
    let mut r = saved();
    set(&mut r, |s| {
        s.on = Masters::two(s.on.is_on(Step::Api), false);
        s.rests.clear();
    });
    r["item_costs"] = json!(rows);
    r["item_history"] = json!({});
    r
}

fn painted_words(h: &H) -> Vec<String> {
    texts_and_dots(h).0.into_iter().map(|t| t.words).collect()
}

fn said(h: &H, words: &str) -> bool {
    painted_words(h).iter().any(|w| w == words)
}

fn combo_value(h: &H, name: &str) -> String {
    h.query_all(By::new().role(Role::ComboBox).label(name))
        .next()
        .unwrap_or_else(|| panic!("no combo {name}"))
        .accesskit_node()
        .value()
        .unwrap_or_default()
}

fn summary(step: Step, rows: &[SizeRow]) -> Vec<String> {
    CostTable::summary(step, rows)
        .into_iter()
        .map(|f| {
            if f.what.is_empty() {
                f.value
            } else {
                format!("{} {}", f.value, f.what)
            }
        })
        .collect()
}

#[test]
fn the_header_sums_up_the_sizes_that_shipped() {
    assert_eq!(
        summary(Step::Subscription, &[]),
        ["Claude subscription", "0 shipped"]
    );
    assert_eq!(
        summary(Step::Subscription, &[row("S", 0, "–", "–")]),
        ["Claude subscription", "0 shipped"]
    );
    assert_eq!(
        summary(Step::Subscription, &four()),
        ["Claude subscription", "S 1.5 %", "M 10.5 %"]
    );
}

#[test]
fn the_estimates_fold_is_closed_until_opened_and_then_shows_every_column_in_full() {
    let rec = Recorder::new();
    let mut h = running(with_rows(&four()), &rec, WIDE);
    assert!(said(&h, "Estimates"));
    assert!(!said(&h, "Estimate"), "the table is drawn in a closed fold");
    assert!(said(&h, "1.5 %"), "{:?}", painted_words(&h));
    assert!(!said(&h, "est 1.5 % · real 2 %"), "{:?}", painted_words(&h));
    fold(&mut h, "Estimates");
    for want in [
        "Size",
        "Shipped, 14 days",
        "Estimate",
        "Real",
        "10.5 %",
        "12.25 %",
    ] {
        assert!(said(&h, want), "{want} is cut: {:?}", painted_words(&h));
    }
    assert!(!said(&h, "est 1.5 % · real 2 %"), "{:?}", painted_words(&h));
}

#[test]
fn with_no_row_on_record_the_fold_holds_one_grey_line_and_no_table() {
    let rec = Recorder::new();
    let mut h = running(with_rows(&[]), &rec, WIDE);
    assert!(!said(&h, NONE), "the line is drawn in a closed fold");
    fold(&mut h, "Estimates");
    assert!(said(&h, NONE), "{:?}", painted_words(&h));
    assert!(!said(&h, "Estimate"));
}

fn chart_row(estimate: Option<f64>, real: Option<f64>, error: Option<f64>) -> ChartRow {
    ChartRow {
        id: "an-item".into(),
        size: "M".into(),
        shipped: "2026-12-04T10:00:00Z".into(),
        estimate,
        real,
        error,
    }
}

#[test]
fn the_error_line_signs_both_medians() {
    use prw_dev::costchart::error_line;
    let h = |median, last10| History {
        median,
        last10,
        ..History::default()
    };
    assert_eq!(
        error_line(&h(Some(18.2), Some(9.0))),
        "Error: median +18 %, last 10 +9 %"
    );
    assert_eq!(
        error_line(&h(Some(-5.0), Some(0.0))),
        "Error: median -5 %, last 10 +0 %"
    );
    assert_eq!(error_line(&h(None, None)), "Error: median –, last 10 –");
}

#[test]
fn hover_lines_name_the_item_and_say_not_measured() {
    assert_eq!(
        hover_lines(
            &chart_row(Some(0.24), Some(0.31), Some(29.0)),
            CostUnit::ClaudeWeekPct
        ),
        [
            "an-item",
            "Size M · shipped 4 Dec",
            "Estimate 0.24 %",
            "Real 0.31 %",
            "Error +29 %"
        ]
    );
    assert_eq!(
        hover_lines(&chart_row(Some(0.24), None, None), CostUnit::ClaudeWeekPct),
        [
            "an-item",
            "Size M · shipped 4 Dec",
            "Estimate 0.24 %",
            "Real: not measured"
        ]
    );
}

#[test]
fn an_open_fold_with_history_draws_the_charts_and_the_error_line() {
    let rec = Recorder::new();
    let mut r = with_rows(&four());
    r["item_history"] = json!({
        Step::Subscription.short_name(): {
            "unit": "ClaudeWeekPct",
            "rows": [
                chart_row(Some(0.24), Some(0.31), Some(29.0)),
                chart_row(Some(0.24), None, None)
            ],
            "median": 29.0,
            "last10": 29.0
        }
    });
    let mut h = running(r, &rec, WIDE);
    fold(&mut h, "Estimates");
    assert!(
        said(&h, "Error: median +29 %, last 10 +29 %"),
        "{:?}",
        painted_words(&h)
    );
}

#[test]
fn default_pick_follows_current_source_and_holds_across_redraws() {
    let rec = Recorder::new();
    let ahead = jiff::Timestamp::now().as_second() + 3600;
    let agy_claude = Step::Agy(Pool::Claude, Way::Subscription);
    let agy_gemini = Step::Agy(Pool::Gemini, Way::Subscription);
    let rows = vec![
        source_row(Step::Subscription, "S", 2, "1.5 %", "2 %"),
        source_row(agy_claude, "S", 1, "4 %", "5 %"),
        source_row(agy_gemini, "S", 1, "3 %", "4 %"),
    ];
    let make_read = |antigravity_on: bool, rest_agy_claude: bool| {
        let mut r = with_rows(&rows);
        set(&mut r, |s| {
            s.orders.build = vec![agy_claude, agy_gemini, Step::Subscription, Step::Api];
            s.orders.mirror = false;
            s.on = Masters::two(s.on.is_on(Step::Api), antigravity_on);
            s.on = Masters::two(true, s.on.any_agy());
            s.rests.clear();
            if rest_agy_claude {
                s.rests.insert(
                    agy_claude.word().into(),
                    Rest {
                        until: Ok(Some(ahead)),
                        why: "billing".into(),
                    },
                );
            }
        });
        r
    };

    let mut h = running(make_read(true, true), &rec, WIDE);
    fold(&mut h, "Estimates");
    assert_eq!(combo_value(&h, ESTIMATES_SOURCE), agy_gemini.short_name());

    let mut hoff = running(make_read(false, true), &rec, WIDE);
    fold(&mut hoff, "Estimates");
    assert_eq!(
        combo_value(&hoff, ESTIMATES_SOURCE),
        Step::Subscription.short_name()
    );

    h.get_by_label(ESTIMATES_SOURCE).click();
    settle(&mut h);
    h.query_all(
        By::new()
            .role(Role::Button)
            .label(Step::Subscription.short_name()),
    )
    .next()
    .expect("Claude subscription option")
    .click();
    settle(&mut h);
    assert_eq!(
        combo_value(&h, ESTIMATES_SOURCE),
        Step::Subscription.short_name()
    );

    h.state_mut()
        .reading(Ok(std::sync::Arc::new(prw_dev::snapshot::Snapshot::of(
            &make_read(true, false),
        ))));
    settle(&mut h);
    assert_eq!(
        combo_value(&h, ESTIMATES_SOURCE),
        Step::Subscription.short_name()
    );

    let mut fresh = running(make_read(true, false), &rec, WIDE);
    fold(&mut fresh, "Estimates");
    assert_eq!(
        combo_value(&fresh, ESTIMATES_SOURCE),
        agy_claude.short_name()
    );
}

#[test]
fn dropdown_lists_sources_with_rows_and_current_source() {
    let rec = Recorder::new();
    let agy_gemini = Step::Agy(Pool::Gemini, Way::Subscription);
    let agy_claude = Step::Agy(Pool::Claude, Way::Subscription);
    let rows = vec![
        source_row(Step::Subscription, "S", 2, "1 %", "1.2 %"),
        source_row(Step::Subscription, "M", 3, "4 %", "5 %"),
        source_row(agy_gemini, "S", 2, "200k tokens", "250k tokens"),
    ];
    let mut r = with_rows(&rows);
    set(&mut r, |s| {
        s.orders.build = vec![Step::Api, Step::Subscription, agy_gemini];
        s.orders.mirror = false;
        s.on = Masters::two(true, s.on.any_agy());
    });

    let mut h = running(r, &rec, WIDE);
    fold(&mut h, "Estimates");
    h.get_by_label(ESTIMATES_SOURCE).click();
    settle(&mut h);

    let desc_of = |label: &str| {
        h.query_all(By::new().role(Role::Button).label(label))
            .next()
            .and_then(|n| n.accesskit_node().description())
    };
    assert_eq!(
        desc_of(Step::Subscription.short_name()).as_deref(),
        Some("5 shipped")
    );
    assert_eq!(
        desc_of(agy_gemini.short_name()).as_deref(),
        Some("2 shipped")
    );
    assert_eq!(
        desc_of(Step::Api.short_name()).as_deref(),
        Some("0 shipped")
    );
    assert_eq!(desc_of(agy_claude.short_name()), None);
    assert_eq!(
        desc_of(Step::Agy(Pool::Claude, Way::Api).short_name()),
        None
    );
    assert_eq!(
        desc_of(Step::Agy(Pool::Gemini, Way::Api).short_name()),
        None
    );
}

#[test]
fn table_and_chart_show_only_picked_source_without_source_column() {
    let rec = Recorder::new();
    let rows = vec![
        source_row(Step::Subscription, "S", 3, "1.5 %", "2 %"),
        source_row(Step::Subscription, "M", 0, "–", "–"),
        source_row(Step::Subscription, "L", 0, "–", "–"),
        source_row(Step::Subscription, "XL", 0, "–", "–"),
        source_row(Step::Api, "S", 2, "$2.50", "$3.00"),
        source_row(Step::Api, "M", 0, "–", "–"),
        source_row(Step::Api, "L", 0, "–", "–"),
        source_row(Step::Api, "XL", 0, "–", "–"),
    ];
    let mut r = with_rows(&rows);
    r["item_history"] = json!({
        Step::Subscription.short_name(): {
            "unit": "ClaudeWeekPct",
            "rows": [chart_row(Some(0.24), Some(0.31), Some(29.0))],
            "median": 29.0,
            "last10": 29.0
        },
        Step::Api.short_name(): {
            "unit": "Dollars",
            "rows": [chart_row(Some(2.50), Some(2.75), Some(10.0))],
            "median": 10.0,
            "last10": 10.0
        }
    });

    let mut h = running(r, &rec, WIDE);
    fold(&mut h, "Estimates");
    for want in [
        "Size",
        "Shipped, 14 days",
        "Estimate",
        "Real",
        "1.5 %",
        "2 %",
    ] {
        assert!(said(&h, want), "missing {want}: {:?}", painted_words(&h));
    }
    assert!(!said(&h, "$2.50"));
    let texts = texts_and_dots(&h).0;
    let header_y = texts
        .iter()
        .find(|t| t.words == "Shipped, 14 days")
        .expect("Estimates table header")
        .rect
        .center()
        .y;
    assert!(
        !texts
            .iter()
            .any(|t| t.words == "Source" && (t.rect.center().y - header_y).abs() < 4.0),
        "Estimates table should not have a Source column header"
    );
    assert!(said(&h, "Error: median +29 %, last 10 +29 %"));

    h.get_by_label(ESTIMATES_SOURCE).click();
    settle(&mut h);
    h.query_all(By::new().role(Role::Button).label(Step::Api.short_name()))
        .next()
        .expect("Claude API credit option")
        .click();
    settle(&mut h);

    assert!(said(&h, "$2.50"));
    assert!(said(&h, "$3.00"));
    assert!(!said(&h, "1.5 %"));
    assert!(said(&h, "Error: median +10 %, last 10 +10 %"));
    assert!(said(&h, "$0.10"));
    assert!(said(&h, "$10"));

    assert_eq!(
        hover_lines(
            &chart_row(Some(1.5), Some(2.25), Some(50.0)),
            CostUnit::Dollars
        )[2..4],
        ["Estimate $1.50", "Real $2.25"]
    );
    assert_eq!(
        hover_lines(
            &chart_row(Some(5.0), Some(6.5), Some(30.0)),
            CostUnit::QuotaPct
        )[2..4],
        ["Estimate 5 %", "Real 6.5 %"]
    );
    assert_eq!(
        hover_lines(
            &chart_row(Some(0.5), Some(1.2), Some(140.0)),
            CostUnit::Tokens
        )[2..4],
        ["Estimate 500k tokens", "Real 1.2M tokens"]
    );
}

#[test]
fn empty_source_shows_zeros_dashes_empty_chart_and_note() {
    let rec = Recorder::new();
    let rows = vec![source_row(Step::Subscription, "S", 2, "1.5 %", "2 %")];
    let mut r = with_rows(&rows);
    set(&mut r, |s| {
        s.orders.build = vec![Step::Api, Step::Subscription];
        s.orders.mirror = false;
        s.on = Masters::two(true, s.on.any_agy());
    });

    let mut h = running(r, &rec, WIDE);
    fold(&mut h, "Estimates");
    for want in [
        "Size",
        "Shipped, 14 days",
        "Estimate",
        "Real",
        "0",
        "–",
        "$0.10",
        "$1",
        "$10",
        "$100",
        "over",
        "under",
        "median –",
        "No item shipped on Claude API credit in 14 days.",
    ] {
        assert!(said(&h, want), "missing {want}: {:?}", painted_words(&h));
    }
    assert!(
        !painted_words(&h)
            .iter()
            .any(|w| w.starts_with("Error: median")),
        "{:?}",
        painted_words(&h)
    );
}

fn estimates_line(h: &H) -> Vec<String> {
    let texts = texts_and_dots(h).0;
    let y = texts
        .iter()
        .find(|t| t.words == "Estimates")
        .expect("Estimates header")
        .rect
        .center()
        .y;
    let mut row: Vec<_> = texts
        .into_iter()
        .filter(|t| (t.rect.center().y - y).abs() < 4.0)
        .collect();
    row.sort_by(|a, b| a.rect.min.x.total_cmp(&b.rect.min.x));
    row.into_iter().map(|t| t.words).collect()
}

#[test]
fn folded_line_shows_only_the_source_in_use() {
    let rec = Recorder::new();
    let agy_claude = Step::Agy(Pool::Claude, Way::Subscription);
    let rows = vec![
        source_row(agy_claude, "S", 2, "4 %", "5 %"),
        source_row(Step::Subscription, "S", 3, "1.5 %", "2 %"),
    ];
    let h = running(with_rows(&rows), &rec, WIDE);
    let line = estimates_line(&h);
    assert_eq!(
        line,
        [
            "Estimates",
            Step::Subscription.short_name(),
            "S",
            "1.5 %",
            "Auto-scale workers",
        ]
    );
}

#[test]
fn folded_line_follows_the_source_picked_in_the_dropdown() {
    let rec = Recorder::new();
    let agy_claude = Step::Agy(Pool::Claude, Way::Subscription);
    let rows = vec![
        source_row(agy_claude, "S", 2, "4 %", "5 %"),
        source_row(Step::Subscription, "S", 3, "1.5 %", "2 %"),
    ];
    let mut h = running(with_rows(&rows), &rec, WIDE);
    fold(&mut h, "Estimates");
    h.get_by_label(ESTIMATES_SOURCE).click();
    settle(&mut h);
    h.query_all(By::new().role(Role::Button).label(agy_claude.short_name()))
        .next()
        .expect("Antigravity Claude option")
        .click();
    settle(&mut h);
    fold(&mut h, "Estimates");
    let line = estimates_line(&h);
    assert_eq!(
        line,
        [
            "Estimates",
            agy_claude.short_name(),
            "S",
            "4 %",
            "Auto-scale workers",
        ]
    );
}

#[test]
fn folded_line_shows_zero_shipped_for_an_empty_source() {
    let rec = Recorder::new();
    let rows = vec![source_row(Step::Subscription, "S", 2, "1.5 %", "2 %")];
    let mut r = with_rows(&rows);
    set(&mut r, |s| {
        s.orders.build = vec![Step::Api, Step::Subscription];
        s.orders.mirror = false;
        s.on = Masters::two(true, s.on.any_agy());
    });
    let h = running(r, &rec, WIDE);
    let line = estimates_line(&h);
    assert_eq!(
        line,
        [
            "Estimates",
            Step::Api.short_name(),
            "0",
            "shipped",
            "Auto-scale workers",
        ]
    );
}

#[test]
fn auto_scale_switch_on_estimates_header_toggles_and_syncs_with_runners() {
    use common::wait_for;
    let rec = Recorder::new();
    let mut h = running(with_rows(&four()), &rec, WIDE);
    let by_switch = || By::new().label("Auto-scale workers").role(Role::Switch);
    assert_eq!(
        h.query_all(by_switch()).count(),
        2,
        "Runners and Estimates both have Auto-scale workers"
    );
    h.query_all(by_switch()).nth(1).unwrap().click();
    wait_for(&mut h, &rec, 1);
    assert_eq!(rec.calls(), ["set-setting autoScaleWorkers true"]);
    assert!(
        h.query_all(by_switch())
            .all(|s| s.accesskit_node().toggled() == Some(eframe::egui::accesskit::Toggled::True)),
        "both switches stay in sync"
    );
}

#[test]
fn both_estimate_charts_name_their_heights_in_full_ink() {
    use prw_dev::costchart::CostChart;
    use prw_ui::collision::{assert_no_collisions, watch};
    use prw_ui::theme::SPRING_NIGHT;

    let size = eframe::egui::vec2(420.0, 300.0);
    let history = History {
        rows: vec![
            chart_row(Some(0.2), Some(0.3), Some(50.0)),
            chart_row(Some(0.5), Some(0.4), Some(-20.0)),
        ],
        median: Some(15.0),
        last10: Some(15.0),
        ..History::default()
    };
    let mut h = prw_ui::kit_harness::builder(&SPRING_NIGHT, prw_dev::fonts::Fonts::install)
        .with_size(size)
        .build_ui(move |ui| {
            watch(ui.ctx());
            CostChart::show(ui, &history);
        });
    h.run_steps(3);
    let painted = |wanted: &str| -> Vec<(eframe::egui::Color32, eframe::egui::Rect)> {
        h.output()
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                eframe::egui::Shape::Text(text) if text.galley.text() == wanted => Some((
                    text.override_text_color.unwrap_or(text.fallback_color),
                    text.visual_bounding_rect(),
                )),
                _ => None,
            })
            .collect()
    };
    for height in ["0.01 %", "0.1 %", "1 %", "10 %", "0 %", "+200 %"] {
        let inks: Vec<_> = painted(height).iter().map(|(ink, _)| *ink).collect();
        assert_eq!(inks, [SPRING_NIGHT.faint], "{height}");
    }
    let guides = |high: f32| {
        h.output()
            .shapes
            .iter()
            .filter(|clipped| match &clipped.shape {
                eframe::egui::Shape::LineSegment { points, .. } => {
                    points.iter().all(|at| (at.y - high).abs() < 1.0)
                        && (points[1].x - points[0].x).abs() > size.x / 2.0
                }
                _ => false,
            })
            .count()
    };
    let middle = |height: &str| painted(height)[0].1.center().y;
    let (zero, two_hundred) = (middle("0 %"), middle("+200 %"));
    for hundreds in [-1.0, 0.0, 1.0, 2.0, 3.0] {
        let high = zero + (two_hundred - zero) / 2.0 * hundreds;
        assert_eq!(guides(high), 1, "the line at {hundreds}00 %");
    }
    assert_no_collisions(
        &h.ctx,
        &h.output().shapes,
        eframe::egui::Rect::from_min_size(eframe::egui::Pos2::ZERO, size),
    );
    if let Ok(folder) = std::env::var("BOARD_PICTURES") {
        h.render()
            .unwrap()
            .save(format!("{folder}/cost.png"))
            .unwrap();
    }
}
