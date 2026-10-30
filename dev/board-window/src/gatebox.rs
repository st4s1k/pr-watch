// "Builds may use"'s number boxes: for the picked choice each number it holds as a box (egui's DragValue between two
// 22 pt step buttons) with its words after it (the maintainer, 2026-10-30: "usage modes are not configurable I think,
// there are no inputs which were previously in the claude mod version"). A step, or a typed number kept with Enter or
// by leaving the box, runs one `gate-set` with that one key; Escape drops it; a drag changes nothing, so no write
// comes for each frame. The old board's boxes: devboard/hooks/gatebox.tsx, BuildsMay.tsx boxesOf.
use crate::controls::quiet;
use crate::curve::{
    pause_cal, shape_of, BUDGET, CORNER, FREE_DAY, FREE_HOUR, KEEP, KEEP_DAY, PAUSE_START, RATE, START, UNDER,
};
use crate::gate::{calendar_of, mode_now, points_of, resume_of, GAP};
use crate::gatewords::paused;
use crate::icons::Icon;
use crate::run::cmd;
use crate::theme::{Tone, TEXT3};
use crate::Board;
use eframe::egui::{DragValue, Key, RichText, Ui, WidgetInfo};
use jiff::tz::TimeZone;
use serde_json::{json, Map, Value};

const BOX: f32 = 40.0; // a box is this wide at least, so the words after the boxes line up
const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/// What follows a box's number
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unit {
    Pct,
    None,
    Day,  // 1 Monday to 7 Sunday, shown as the day's name
    Hour, // 0 to 23, shown as "17:00"
}

/// One box: gate-set's `key`, the number now, its range and step, its unit and words; `then` is a number in the words
/// after them, green
pub struct Spec {
    pub key: &'static str,
    pub value: f64,
    pub lo: f64,
    pub hi: f64,
    pub step: f64,
    pub unit: Unit,
    pub words: String,
    pub then: Option<String>,
}

/// A number in the board's words: whole without ".0", else one decimal
pub fn tenth(n: f64) -> String {
    let n = (n * 10.0).round() / 10.0;
    if n.fract() == 0.0 { format!("{}", n as i64) } else { format!("{n:.1}") }
}

fn spec(key: &'static str, value: f64, hi: f64, words: &str) -> Spec {
    Spec { key, value, lo: 0.0, hi, step: 1.0, unit: Unit::Pct, words: words.into(), then: None }
}

/// The boxes of the gate's choice `mode`, from the read's usage `u`; none for the whole week and auto (daily)
pub fn specs(mode: &str, u: &Value, tz: &TimeZone) -> Vec<Spec> {
    let n = |field: &str, or: f64| u[field].as_f64().unwrap_or(or);
    let corner = Spec {
        step: 0.1,
        unit: Unit::None,
        ..spec("corner", n("gate_corner", CORNER), 1.0, "corner: 0 sharp, 1 soft")
    };
    match mode {
        "workdays" => vec![spec("keep_day", n("gate_keep_day", KEEP_DAY), 20.0, "for each work day left")],
        "share" => vec![Spec {
            step: 0.5,
            ..spec("keep", n("gate_keep_set", KEEP), 100.0, "kept for your own work")
        }],
        "calendar" => calendar(u, tz, corner),
        "budget" => vec![spec("budget", n("gate_budget_set", BUDGET), 100.0, "of the week, spread evenly")],
        "rate" => vec![spec("rate", n("gate_rate", RATE), 100.0, "a day, no catching up")],
        "auto" => vec![
            spec("start", n("gate_start", START), 100.0, "a day at first"),
            spec("under", n("gate_under", UNDER), 100.0, "under the calendar"),
            corner,
            Spec {
                lo: 1.0,
                unit: Unit::Day,
                ..spec("free_day", n("gate_free_day", FREE_DAY), 7.0, "builds free from this day")
            },
            Spec { unit: Unit::Hour, ..spec("free_hour", n("gate_free_hour", FREE_HOUR), 23.0, "on, no limit") },
        ],
        _ => vec![],
    }
}

/// The calendar's four: the pause points (with where it pauses now), the gap (with where builds go on), then the
/// curve's start and corner
fn calendar(u: &Value, tz: &TimeZone, corner: Spec) -> Vec<Spec> {
    let cal = calendar_of(u, tz);
    let on = cal.map(|cal| tenth(pause_cal(&shape_of(u), cal, points_of(u) - resume_of(u))));
    let points = spec("points", points_of(u), 50.0, &format!("ahead at most{}", paused(u, tz)));
    let gap = Spec {
        then: on.map(|n| format!("{n}\u{a0}%")),
        words: if cal.is_some() { "lower to go on: at".into() } else { "lower to go on".into() },
        ..spec("gap", u["gate_gap"].as_f64().unwrap_or(GAP), points.value, "")
    };
    let start = Spec {
        hi: 10.0,
        unit: Unit::None,
        ..spec("pause_start", u["gate_pause_start"].as_f64().unwrap_or(PAUSE_START), 10.0, "times the calendar's pace at first")
    };
    vec![points, gap, start, corner]
}

/// A number to the step, in tenths
fn snap(n: f64, step: f64) -> f64 {
    let n = (n / step).round() * step;
    (n * 10.0).round() / 10.0
}

/// The picked choice's boxes, one row each: the step down, the number, the step up, then the words
pub fn boxes(ui: &mut Ui, b: &mut Board, u: &Value, tz: &TimeZone) {
    for s in specs(&mode_now(u), u, tz) {
        ui.horizontal_wrapped(|ui| row(ui, b, &s));
    }
}

fn row(ui: &mut Ui, b: &mut Board, s: &Spec) {
    let mut v = s.value;
    if quiet(ui, b, Icon::Down, "Down", &s.words, s.value > s.lo, vec![]) {
        write(b, s, s.value - s.step);
    }
    if number(ui, s, &mut v) {
        write(b, s, v);
    }
    if quiet(ui, b, Icon::Up, "Up", &s.words, s.value < s.hi, vec![]) {
        write(b, s, s.value + s.step);
    }
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0; // a space between words, not a gap
        ui.label(RichText::new(&s.words).color(TEXT3));
        if let Some(then) = &s.then {
            ui.label(RichText::new(then).color(Tone::Good.colour()));
        }
    });
}

/// The number box: a click types, a drag changes nothing; named by its words for screen readers and tests. True when
/// a typed number was kept: egui keeps the typed text when Escape leaves the box, so that one is not counted
fn number(ui: &mut Ui, s: &Spec, v: &mut f64) -> bool {
    let shown = DragValue::new(v)
        .range(s.lo..=s.hi)
        .speed(0.0)
        .clamp_existing_to_range(false) // drawing a number outside its range must not write one
        .update_while_editing(false);
    let shown = match s.unit {
        Unit::Pct => shown.suffix("\u{a0}%").custom_formatter(|n, _| tenth(n)),
        Unit::None => shown.custom_formatter(|n, _| tenth(n)),
        Unit::Day => shown.custom_formatter(|n, _| day_name(n)).custom_parser(day_of),
        Unit::Hour => shown.custom_formatter(|n, _| format!("{:02}:00", n as i64)).custom_parser(hour_of),
    };
    let (id, res) = ui
        .scope(|ui| {
            ui.spacing_mut().interact_size.x = BOX;
            (ui.next_auto_id(), ui.add(shown))
        })
        .inner;
    res.widget_info(|| {
        let mut info = WidgetInfo::drag_value(true, *v);
        info.label = Some(s.words.clone());
        info
    });
    // egui applies the typed text a frame after Escape left the box: the frame after the Escape does not count
    let (editing, dropped) = (id.with("editing"), id.with("dropped"));
    let was = ui.data(|d| d.get_temp::<bool>(editing)) == Some(true);
    let skip = ui.data_mut(|d| d.remove_temp::<bool>(dropped)) == Some(true);
    if was && ui.input(|i| i.key_pressed(Key::Escape)) {
        ui.data_mut(|d| d.insert_temp(dropped, true));
    }
    let now = ui.memory(|m| m.has_focus(id));
    ui.data_mut(|d| d.insert_temp(editing, now));
    res.changed() && !skip
}

pub fn day_name(n: f64) -> String {
    DAYS[(n as usize).clamp(1, 7) - 1].to_string()
}

/// "Fri" or "5": the day's number
fn day_of(text: &str) -> Option<f64> {
    let text = text.trim();
    let name = text.get(..3).unwrap_or("");
    let named = DAYS.iter().position(|d| d.eq_ignore_ascii_case(name));
    named.map(|i| i as f64 + 1.0).or_else(|| text.parse().ok())
}

/// "17:00" or "17": the hour
fn hour_of(text: &str) -> Option<f64> {
    text.split(':').next()?.trim().parse().ok()
}

/// One number kept: snapped to the step, in its range, one `gate-set` with its key; nothing when it is the number it was
fn write(b: &mut Board, s: &Spec, n: f64) {
    let n = snap(n, s.step).clamp(s.lo, s.hi);
    if n == s.value {
        return;
    }
    let value = if n.fract() == 0.0 { json!(n as i64) } else { json!(n) }; // 9, not 9.0
    let mut keys = Map::new();
    keys.insert(s.key.to_string(), value);
    let args = Value::Object(keys).to_string();
    b.press(format!("{}: {}", s.key, tenth(n)), cmd(&["gate-set", &args]));
}
