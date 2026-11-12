// "Builds may use"'s grid: for the picked choice each number it holds is one row, its label on the left, its control
// on the right (gaterow.rs), a hover text on the row (the maintainer, 2026-10-30: "usage modes are not configurable I
// think, there are no inputs which were previously in the claude mod version"). A change, whatever the control,
// runs one `gate-set` with that one key. The old board's boxes were devboard/hooks/gatebox.tsx and BuildsMay.tsx boxesOf.
use crate::curve::{pause_cal, shape_of};
use crate::gate::{calendar_of, points_of, resume_of};
use crate::gatewords::paused;
use crate::limits::{light, line_of};
use crate::parts::fill;
use crate::reader::gaterule::Mode;
use crate::reader::usage::Usage;
use crate::run::cmd;
use crate::theme::{Tone, RED, TEXT2, TEXT3};
use crate::Board;
use eframe::egui::{Label, RichText, Sense, Ui};
use jiff::tz::TimeZone;
use serde_json::{json, Map, Value};

pub const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/// What kind of control a number gets
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unit {
    Pct,
    None,
    Day,  // 1 Monday to 7 Sunday, shown as the day's name
    Hour, // 0 to 23, shown as "17:00"
}

/// One row: gate-set's `key`, the number now, its range and step, its unit; the `label` on the left, the `hover` text,
/// the dim `note` after the control, `then`, a number after the note, green, and `bad`, why gate.json's number could not be
/// read, in red
pub struct Spec {
    pub key: &'static str,
    pub value: f64,
    pub lo: f64,
    pub hi: f64,
    pub step: f64,
    pub unit: Unit,
    pub label: &'static str,
    pub hover: &'static str,
    pub note: String,
    pub then: Option<String>,
    pub bad: Option<String>,
}

/// A number in the board's words: whole without ".0", else one decimal
pub fn tenth(n: f64) -> String {
    let n = (n * 10.0).round() / 10.0;
    if n.fract() == 0.0 { format!("{}", n as i64) } else { format!("{n:.1}") }
}

fn spec(key: &'static str, value: f64, hi: f64, label: &'static str, hover: &'static str) -> Spec {
    Spec { key, value, lo: 0.0, hi, step: 1.0, unit: Unit::Pct, label, hover, note: String::new(), then: None, bad: None }
}

/// The rows of the gate's choice `mode`, from the read's usage `u`; none for the whole week and auto (daily). A row whose number
/// gate.json holds wrongly says why
pub fn specs(mode: Mode, u: &Usage, tz: &TimeZone) -> Vec<Spec> {
    let rows = rows(mode, u, tz);
    rows.into_iter().map(|s| Spec { bad: u.gate.bad.get(s.key).cloned(), ..s }).collect()
}

fn rows(mode: Mode, u: &Usage, tz: &TimeZone) -> Vec<Spec> {
    let g = &u.gate;
    let corner = Spec {
        step: 0.1,
        unit: Unit::None,
        ..spec(
            "corner",
            g.corner,
            1.0,
            "Corner",
            "How the curve turns where it meets the calendar: 0 is sharp, 1 is soft.",
        )
    };
    match mode {
        Mode::Workdays => vec![spec(
            "keep_day",
            g.keep_day,
            20.0,
            "Kept for each work day left",
            "For each work day left, this share of the week stays yours.",
        )],
        Mode::Share => vec![Spec {
            step: 0.5,
            ..spec(
                "keep",
                g.keep,
                100.0,
                "Kept for your own work",
                "This share of the week always stays yours.",
            )
        }],
        Mode::Calendar => calendar(u, tz, corner),
        Mode::Budget => vec![Spec {
            note: "of the week, spread evenly".into(),
            ..spec(
                "budget",
                g.budget,
                100.0,
                "Budget",
                "The builds' share of the week, spread evenly over its days.",
            )
        }],
        Mode::Rate => vec![
            spec(
                "rate_start",
                g.rate_start,
                100.0,
                "Start at",
                "How much of the week the builds may use at the week's start.",
            ),
            spec(
                "rate",
                g.rate,
                100.0,
                "A day",
                "How much more of the week the builds may use each day; room not used is still there the next day.",
            ),
        ],
        Mode::Auto => vec![
            spec(
                "start",
                g.start,
                100.0,
                "At first, a day",
                "How much of the week the builds may use each day at first, before the calendar sets the pace.",
            ),
            spec(
                "under",
                g.under,
                100.0,
                "Under the calendar",
                "How far under the calendar's line the builds are kept.",
            ),
            corner,
            Spec {
                lo: 1.0,
                unit: Unit::Day,
                ..spec(
                    "free_day",
                    g.free_day,
                    7.0,
                    "Free from",
                    "Builds are free from this day of the week on.",
                )
            },
            Spec {
                unit: Unit::Hour,
                ..spec(
                    "free_hour",
                    g.free_hour,
                    23.0,
                    "No limit at",
                    "From this hour on that day the builds have no limit.",
                )
            },
        ],
        Mode::Whole | Mode::AutoDaily => vec![],
    }
}

/// The calendar's four: the pause points (with where it pauses now), the gap (with where builds go on), then the
/// curve's start and corner
fn calendar(u: &Usage, tz: &TimeZone, corner: Spec) -> Vec<Spec> {
    let cal = calendar_of(u, tz);
    let on = cal.map(|cal| tenth(pause_cal(&shape_of(&u.gate), cal, points_of(u) - resume_of(u))));
    let points = Spec {
        note: paused(u, tz).trim_start_matches(": ").into(),
        ..spec(
            "points",
            points_of(u),
            50.0,
            "Ahead at most",
            "How far ahead of the calendar's line the builds may go before they pause.",
        )
    };
    let gap = Spec {
        then: on.map(|n| format!("{n}\u{a0}%")),
        note: if cal.is_some() { "at".into() } else { String::new() },
        ..spec(
            "gap",
            u.gate.gap,
            points.value,
            "Lower to go on",
            "How far under the pause point the builds must fall before they go on.",
        )
    };
    let start = Spec {
        hi: 10.0,
        unit: Unit::None,
        note: "times the calendar's pace".into(),
        ..spec(
            "pause_start",
            u.gate.pause_start,
            10.0,
            "At first",
            "How many times the calendar's pace the builds may go at first.",
        )
    };
    vec![points, gap, start, corner]
}

/// A number to the step, in tenths
pub(crate) fn snap(n: f64, step: f64) -> f64 {
    let n = (n / step).round() * step;
    (n * 10.0).round() / 10.0
}

/// The picked choice's rows: the label, then the control with its note
pub fn grid(ui: &mut Ui, b: &mut Board, u: &Usage, tz: &TimeZone) {
    let specs = specs(u.gate.mode, u, tz);
    if specs.is_empty() {
        light(ui.ctx(), None);
        return;
    }
    let mut pointed = None; // the line the row under the pointer sets: it is drawn thicker on the charts
    crate::parts::grid(ui, "gate rows", 2, |ui| {
        for s in specs {
            let label = ui.add(Label::new(RichText::new(s.label).color(TEXT2)).sense(Sense::hover())).on_hover_text(s.hover);
            let row = ui.horizontal(|ui| {
                fill(ui);
                crate::gaterow::control(ui, b, &s);
                ui.scope(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0; // a space between words, not a gap
                    ui.label(RichText::new(&s.note).color(TEXT3));
                    if let Some(then) = &s.then {
                        ui.label(RichText::new(then).color(Tone::Good.colour()));
                    }
                    if let Some(why) = &s.bad {
                        ui.label(RichText::new(why).color(RED)); // gate.json holds it wrongly: why, where the number would be
                    }
                });
            })
            .response
            .on_hover_text(s.hover);
            if label.hovered() || row.hovered() {
                pointed = line_of(u.gate.mode, s.key);
            }
            ui.end_row();
        }
    });
    light(ui.ctx(), pointed);
}

pub fn day_name(n: f64) -> String {
    DAYS[(n as usize).clamp(1, 7) - 1].to_string()
}

/// One number kept: snapped to the step, in its range, one `gate-set` with its key; nothing when it is the number it was
pub(crate) fn write(b: &mut Board, s: &Spec, n: f64) {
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
