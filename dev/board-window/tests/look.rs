use crate::common;
use common::{pixels, saved};
use eframe::egui::{self, Rect};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use jiff::Timestamp;
use prw_dev::reader::gaterule::{Mode, MODES};
use prw_dev::reader::quota::{Limit, Quota, QuotaReading, Span};
use prw_dev::reader::settings::{Rest, Settings};
use prw_dev::reader::sources::{Pool, Step, Way};
use prw_dev::reader::usage::Usage;
use prw_dev::{drawn, Board};

fn harness(b: Board, width: f32, high: f32, ppp: f32) -> Harness<'static, Board> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(width, high))
        .with_pixels_per_point(ppp)
        .with_render_cursor(false)
        .build_ui_state(|ui, b: &mut Board| b.ui(ui), b);
    h.run_steps(6);
    h
}

fn board(fold: &[&str]) -> Board {
    let mut b = Board::new(saved());
    for f in fold {
        b.fold(f);
    }
    b
}

fn tall(h: &mut Harness<'static, Board>) {
    let foot = drawn(&h.ctx)
        .iter()
        .map(|d| d.frame.max.y)
        .fold(0.0, f32::max);
    let w = h.ctx.content_rect().width();
    h.set_size(egui::vec2(w, foot + 60.0));
    h.run_steps(4);
}

fn card(h: &Harness<'static, Board>, key: &str) -> Rect {
    drawn(&h.ctx)
        .into_iter()
        .find(|d| d.key == key)
        .map_or(Rect::NOTHING, |d| d.frame)
}

fn shot(harness: &mut Harness<'static, Board>, folder: &str, name: &str, around: Option<Rect>) {
    let img = harness.render().expect("render");
    let ppp = harness.ctx.pixels_per_point();
    let rect = around
        .map_or(harness.ctx.content_rect(), |r| r.expand(16.0))
        .intersect(harness.ctx.content_rect());
    let (x, y) = (pixels(rect.min.x * ppp), pixels(rect.min.y * ppp));
    let wide = pixels(rect.width() * ppp).min(img.width() - x);
    let high = pixels(rect.height() * ppp).min(img.height() - y);
    image::imageops::crop_imm(&img, x, y, wide, high)
        .to_image()
        .save(format!("{folder}/{name}.png"))
        .expect("save");
}

fn parts_pictures(folder: &str) {
    let mut h = Harness::builder()
        .with_size(egui::vec2(900.0, 1100.0))
        .with_pixels_per_point(2.0)
        .with_render_cursor(false)
        .build_ui_state(
            |ui, b: &mut Board| prw_dev::partsheet::sheet(ui, b),
            board(&[]),
        );
    h.run_steps(6);
    shot(&mut h, folder, "look-parts", None);
    for part in drawn(&h.ctx)
        .into_iter()
        .filter(|d| d.key.starts_with("PART "))
    {
        h.hover_at(part.frame.center());
        h.run_steps(4);
        let name: String = part.key[5..]
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { '-' })
            .collect();
        shot(
            &mut h,
            folder,
            &format!("look-parts-hover-{name}"),
            Some(part.frame),
        );
    }
}

#[test]
fn pictures() {
    let Ok(f) = std::env::var("BOARD_PICTURES") else {
        return;
    };
    let f = f.as_str();
    let mut h = harness(board(&[]), 1100.0, 900.0, 1.0);
    tall(&mut h);
    shot(&mut h, f, "look-whole", None);
    parts_pictures(f);

    let mut h = harness(board(&[]), 1100.0, 1250.0, 2.0);
    shot(&mut h, f, "look-top", None);

    let mut h = harness(
        board(&[
            "SETTINGS",
            "NOTIFICATIONS",
            "ERRORS",
            "SESSIONS",
            "USAGE",
            "RELEASED",
            "FEATURES",
            "BUGS",
            "TESTS",
            "REFACTOR",
        ]),
        1100.0,
        1500.0,
        2.0,
    );
    let upto = Rect::from_min_max(
        egui::pos2(0.0, 0.0),
        egui::pos2(1100.0, card(&h, "SESSIONS").max.y),
    );
    shot(&mut h, f, "look-open", Some(upto));

    let mut h = harness(
        board(&["RUNNERS", "USAGE", "RELEASED"]),
        1100.0,
        1700.0,
        2.0,
    );
    let queue = card(&h, "FEATURES QUEUE");
    h.hover_at(egui::pos2(queue.center().x, queue.min.y + 110.0));
    h.run_steps(4);
    shot(&mut h, f, "look-lanes", None);

    let mut h = harness(board(&["RUNNERS"]), 1100.0, 1100.0, 2.0);
    let chart = card(&h, "WEEK CHART");
    h.hover_at(chart.lerp_inside(egui::vec2(0.3, 0.5)));
    h.run_steps(4);
    let usage = card(&h, "USAGE");
    shot(&mut h, f, "look-chart-hover", Some(usage));

    let mut h = harness(board(&[]), 640.0, 1400.0, 2.0);
    shot(&mut h, f, "look-narrow", None);

    limit_pictures(f);
}

fn mode_read(mode: Mode, past: bool) -> serde_json::Value {
    let mut read: serde_json::Value =
        serde_json::from_str(include_str!("../fixtures/usage.json")).unwrap();
    let mut u: Usage = serde_json::from_value(read["usage"].clone()).unwrap();
    let g = &mut u.gate;
    (g.mode, g.points, g.gap, g.pause_start, g.corner) = (mode, 10.0, 2.0, 2.0, 1.0);
    g.keep_day = 8.0;
    u.keep = (mode == Mode::Workdays).then_some(10.0);
    read["usage"] = serde_json::json!(u);
    if past {
        let series = &mut read["usage"]["series"]["Ok"];
        let n = series["points"].as_array().unwrap().len();
        series["points"][n - 1][1] = serde_json::json!(100.0);
        let x = series["points"][n - 1][0].as_f64().unwrap();
        series["extra"] = serde_json::json!([[x - 5.0, 100.0], [x - 2.0, 104.0], [x, 112.0]]);
    }
    prw_dev::chart::Chart::fill_in(
        &mut read,
        &jiff::tz::TimeZone::get("Europe/Athens").expect("the zone"),
    );
    read
}

fn limit_pictures(f: &str) {
    let all: Vec<(String, Mode, bool)> = MODES
        .iter()
        .map(|m| (m.key().to_string(), *m, false))
        .chain([("past".to_string(), Mode::Calendar, true)])
        .collect();
    for (key, mode, past) in all {
        for (view, chart) in [("week", "WEEK CHART"), ("day", "DAY CHART")] {
            let mut b = Board::new(mode_read(mode, past));
            b.fold("RUNNERS");
            if view == "day" {
                b.picks.insert("chart".into(), "Day".into());
            }
            let mut h = harness(b, 1100.0, 1100.0, 2.0);
            let around = card(&h, chart);
            shot(
                &mut h,
                f,
                &format!("look-{view}-{key}"),
                Some(around.expand2(egui::vec2(60.0, 40.0))),
            );
        }
    }
}

#[test]
fn measures() {
    if std::env::var("BOARD_MEASURE").is_err() {
        return;
    }
    let size = |r: Rect| format!("{:.0} x {:.0}", r.width(), r.height());
    let fitts = |from: egui::Pos2, to: Rect| {
        let d = from.distance(to.center());
        format!(
            "{d:.0} pt, {:.1} bits",
            (d / to.width().min(to.height()) + 1.0).log2()
        )
    };
    for width in [1100.0, 640.0, 1700.0] {
        let h = harness(board(&[]), width, 900.0, 1.0);
        println!("== {width} wide, 900 high, as it opens");
        for d in drawn(&h.ctx).iter().filter(|d| !d.key.contains(' ')) {
            let seen = if d.frame.min.y < 900.0 {
                "in the first screen"
            } else {
                ""
            };
            println!(
                "{:<14} {:>5.0} to {:>5.0} {seen}",
                d.key, d.frame.min.y, d.frame.max.y
            );
        }
        let (cards, chart) = (
            drawn(&h.ctx)
                .iter()
                .fold(Rect::NOTHING, |r, d| r.union(d.frame)),
            card(&h, "WEEK CHART"),
        );
        println!(
            "The cards: {:.0} to {:.0}, the week chart {:.0} wide",
            cards.min.x,
            cards.max.x,
            chart.width()
        );
        let state = h
            .get_all_by_label("Waits for room until 17:35")
            .next()
            .map(|n| n.rect());
        let pause = h.get_all_by_label("Pause").next().map(|n| n.rect());
        if let (Some(s), Some(p)) = (state, pause) {
            println!("A runner's Pause from its state: {}", fitts(s.center(), p));
        }
        let all = h
            .get_all_by_label("Pause")
            .map(|n| n.rect())
            .collect::<Vec<_>>();
        println!(
            "Pause buttons: {}",
            all.iter()
                .map(|r| format!("{} at {:.0},{:.0}", size(*r), r.min.x, r.min.y))
                .collect::<Vec<_>>()
                .join("; ")
        );
        let session = h.query_all_by_label("Session").next().map(|n| n.rect());
        println!("Session: {}", session.map(size).unwrap_or_default());
    }
    let h = harness(
        board(&["RUNNERS", "USAGE", "RELEASED"]),
        1100.0,
        1700.0,
        1.0,
    );
    let next = h
        .get_all_by_label("Next page")
        .next()
        .map_or(Rect::NOTHING, |n| n.rect());
    println!("Next page: {}", size(next));
    let fold = drawn(&h.ctx)
        .into_iter()
        .find(|d| d.key == "FEATURES")
        .map_or(Rect::NOTHING, |d| d.frame);
    println!(
        "A lane's header, the fold target: {} wide, 34 high",
        fold.width().round()
    );
}

fn pool_limits(used: u8, five: u8, refill: i64) -> Vec<Limit> {
    let at = |secs: i64| {
        Timestamp::from_second(secs)
            .map(|t| t.to_string())
            .unwrap_or_default()
    };
    vec![
        Limit {
            family: "Claude".into(),
            span: Span::FiveHours,
            left: Some(f64::from(100 - five)),
            refill: at(refill - 5 * 24 * 3600),
        },
        Limit {
            family: "Claude".into(),
            span: Span::Week,
            left: Some(f64::from(100 - used)),
            refill: at(refill),
        },
    ]
}

#[derive(Clone, Copy)]
enum Wait {
    None,
    Rest,
    All,
}

struct PoolCase {
    used: u8,
    five: u8,
    history: [(i64, u8); 4],
}

impl Wait {
    fn pool(self) -> PoolCase {
        match self {
            Wait::None => PoolCase {
                used: 61,
                five: 34,
                history: [(10, 6), (30, 21), (50, 38), (64, 52)],
            },
            Wait::Rest => PoolCase {
                used: 100,
                five: 100,
                history: [(10, 9), (30, 35), (50, 70), (64, 100)],
            },
            Wait::All => PoolCase {
                used: 85,
                five: 34,
                history: [(10, 8), (30, 30), (50, 58), (64, 78)],
            },
        }
    }
}

fn clear_next_build(read: &mut serde_json::Value, until: &str) {
    let paused = if until.is_empty() {
        serde_json::Value::Null
    } else {
        serde_json::json!({ "until": until, "next_look": "" })
    };
    for lane in read["runners"]
        .as_object_mut()
        .into_iter()
        .flatten()
        .map(|(_, v)| v)
    {
        if lane["Ok"].is_object() {
            lane["Ok"]["paused"] = paused.clone();
        }
    }
}

fn usage_card_case(f: &str, name: &str, wait: Wait) {
    let week = 7 * 24 * 3600;
    let now = Timestamp::now().as_second();
    let refill = now + week * 3 / 10;
    let pool = Step::Agy(Pool::Claude, Way::Subscription);
    let case = wait.pool();
    let mut settings = Settings {
        on: prw_dev::session::masters::Masters::two(false, true),
        ..Settings::default()
    };
    settings.orders.build = vec![pool, Step::Subscription];
    settings.orders.plan = settings.orders.build.clone();
    let mut held = serde_json::Map::new();
    let mut next_build = String::new();
    let mut claude_week = None;
    match wait {
        Wait::None => {}
        Wait::Rest => {
            settings.rests.insert(
                pool.word().into(),
                Rest {
                    until: Ok(Some(refill)),
                    why: String::new(),
                },
            );
        }
        Wait::All => {
            let back = Timestamp::from_second(now + 12 * 3600)
                .expect("a time")
                .to_zoned(jiff::tz::TimeZone::system());
            let until = back.strftime("%a %H:%M").to_string();
            settings.held.week_full = true;
            settings
                .held
                .pools
                .push(prw_dev::reader::settings::HeldPool {
                    step: pool,
                    goes_on: None,
                });
            held.insert(
                pool.word().into(),
                serde_json::json!({ "until": until, "next_look": "" }),
            );
            next_build = until;
            claude_week = Some(100.0);
        }
    }
    let mut read = mode_read(Mode::Calendar, false);
    read["settings"] = serde_json::json!(settings);
    read["usage"]["pools"] = serde_json::Value::Object(held);
    read["usage"]["held"] = serde_json::Value::Null;
    if let Some(full) = claude_week {
        read["usage"]["line"]["Ok"]["week"] = serde_json::json!(full);
        read["usage"]["line"]["Ok"]["week_used"] = serde_json::json!(full);
    }
    clear_next_build(&mut read, &next_build);
    read["quota"] = serde_json::json!(Quota {
        at: now,
        limits: pool_limits(case.used, case.five, refill),
        error: None,
    });
    let history: Vec<QuotaReading> = case
        .history
        .into_iter()
        .map(|(gone, used)| QuotaReading {
            at: refill - week + week * gone / 100,
            limits: pool_limits(used, 10, refill),
        })
        .collect();
    read["quota_history"] = serde_json::json!(history);
    prw_dev::chart::Chart::fill_in(
        &mut read,
        &jiff::tz::TimeZone::get("Europe/Athens").expect("the zone"),
    );
    let mut b = Board::new(read);
    b.fold("RUNNERS");
    let mut h = harness(b, 1100.0, 1100.0, 2.0);
    tall(&mut h);
    let usage = card(&h, "USAGE");
    shot(&mut h, f, name, Some(usage));
}

#[test]
fn usage_card_picture() {
    let Ok(f) = std::env::var("BOARD_PICTURES") else {
        return;
    };
    usage_card_case(&f, "usage-card", Wait::None);
    usage_card_case(&f, "usage-card-resting", Wait::Rest);
    usage_card_case(&f, "usage-card-all-wait", Wait::All);
}
