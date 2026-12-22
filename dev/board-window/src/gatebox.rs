use crate::controls::{dot, Controls};
use crate::curve::{pause_cal, shape_in};
use crate::gate::{calendar_of, now_ms, points_of};
use crate::gatewords::GateWords;
use crate::limits::Limits;
use crate::parts::fill;
use crate::pause::PauseLine;
use crate::reader::gaterule::{Mode, SPEND_LANES};
use crate::reader::usage::Usage;
use crate::run::cmd;
use crate::spend::{end_ms, lane_eta_snap, read_key, sloping, spend_now, when_hm, SLOPE_MS};
use crate::status::plural;
use crate::whole::Whole;
use crate::Board;
use eframe::egui::{vec2, Align, Id, Label, Layout, RichText, Sense, Ui};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan};
use prw_ui::gatecontrols::{GateControls, GateSpec, GateUnit};
use prw_ui::theme::{self, Tone, CONTROL_HIGH};
use prw_ui::usage::keep_beside_list;
use serde_json::{json, Map, Value};
use std::borrow::Cow;

const UNTILS: [(&str, &str); 5] = [
    ("tools", "the tools lane is empty"),
    ("app", "the app lane is empty"),
    ("bugs", "the bugs lane is empty"),
    ("tests", "the tests lane is empty"),
    ("time", "a time"),
];

const SPEND_UNTIL: &str = "spend until";

const HOURS: [&str; 24] = [
    "00:00", "01:00", "02:00", "03:00", "04:00", "05:00", "06:00", "07:00", "08:00", "09:00",
    "10:00", "11:00", "12:00", "13:00", "14:00", "15:00", "16:00", "17:00", "18:00", "19:00",
    "20:00", "21:00", "22:00", "23:00",
];

pub struct Spec {
    pub key: &'static str,
    pub value: f64,
    pub lo: f64,
    pub hi: f64,
    pub step: f64,
    pub unit: GateUnit,
    pub label: &'static str,
    pub hover: &'static str,
    pub note: String,
    pub then: Option<String>,
    pub bad: Option<String>,
}

impl Spec {
    fn gate_spec(&self, amber: bool, read_only: bool) -> GateSpec {
        GateSpec {
            key: self.key,
            line_key: None,
            value: self.value,
            lo: self.lo,
            hi: self.hi,
            step: self.step,
            unit: self.unit,
            label: self.label,
            hover: self.hover,
            note: Cow::Owned(self.note.clone()),
            then: self.then.clone(),
            bad: self.bad.clone(),
            read_only,
            amber,
        }
    }

    pub fn control(&self, ui: &mut Ui, b: &mut Board) {
        if let Some(next) = GateControls::row_control(ui, &self.gate_spec(false, false)) {
            write(b, self, next);
        }
    }

    fn field_edit(&self, ui: &mut Ui, amber: bool, read_only: bool) -> Option<f64> {
        GateControls::numeric(ui, &self.gate_spec(amber, read_only))
    }
}

pub fn tenth(n: f64) -> String {
    GateControls::tenth(n)
}

fn spec(key: &'static str, value: f64, hi: f64, label: &'static str, hover: &'static str) -> Spec {
    Spec {
        key,
        value,
        lo: 0.0,
        hi,
        step: 1.0,
        unit: GateUnit::Pct,
        label,
        hover,
        note: String::new(),
        then: None,
        bad: None,
    }
}

pub fn specs(mode: Mode, u: &Usage, tz: &TimeZone) -> Vec<Spec> {
    let rows = rows(mode, u, tz);
    rows.into_iter()
        .map(|s| Spec {
            bad: u.gate.bad.get(s.key).cloned(),
            ..s
        })
        .collect()
}

fn rows(mode: Mode, u: &Usage, tz: &TimeZone) -> Vec<Spec> {
    match mode {
        Mode::Workdays => vec![spec(
            "keep_day",
            u.gate.keep_day,
            20.0,
            "Kept for each work day left",
            "Kept a work day only until this week has own use to measure.",
        )],
        Mode::Calendar => calendar(u, tz),
        Mode::Whole => vec![],
    }
}

fn calendar(u: &Usage, tz: &TimeZone) -> Vec<Spec> {
    let cal = calendar_of(u, tz);
    let on = cal.map(|cal| tenth(pause_cal(&shape_in(u), cal, PauseLine::gap_of(u))));
    let points = Spec {
        note: GateWords::paused(u, tz).trim_start_matches(": ").into(),
        ..spec(
            "points",
            u.gate.points,
            50.0,
            "Ahead at most",
            "How far ahead of the calendar's line the builds may go before they pause.",
        )
    };
    let spend = spec(
        "spend",
        spend_now(&u.gate, now_ms(u, tz)),
        50.0,
        "Spend now",
        "Lift the pause line until a lane is empty or a time, then slope back over 12 hours.",
    );
    let gap = Spec {
        then: on.map(|n| format!("{n}\u{a0}%")),
        note: if cal.is_some() {
            "at".into()
        } else {
            String::new()
        },
        ..spec(
            "gap",
            u.gate.gap,
            if u.gate.follow_line {
                50.0
            } else {
                points_of(u)
            },
            "Lower to go on",
            "How far under the pause point the builds must fall before they go on.",
        )
    };
    let start = Spec {
        hi: 10.0,
        unit: GateUnit::None,
        note: "times the calendar's pace".into(),
        ..spec(
            "pause_start",
            u.gate.pause_start,
            10.0,
            "At first",
            "How many times the calendar's pace the builds may go at first.",
        )
    };
    let corner = Spec {
        step: 0.1,
        unit: GateUnit::None,
        ..spec(
            "corner",
            u.gate.corner,
            10.0,
            "Corner",
            "How the curve turns where it meets the calendar: 0 is sharp, 10 is softest.",
        )
    };
    if u.gate.follow_line {
        return vec![gap];
    }
    vec![points, spend, gap, start, corner]
}

fn until_label(key: &str) -> &'static str {
    UNTILS
        .iter()
        .find(|(k, _)| *k == key)
        .map_or(UNTILS[0].1, |(_, label)| *label)
}

fn until_key(label: &str) -> &'static str {
    UNTILS
        .iter()
        .find(|(_, l)| *l == label)
        .map_or(UNTILS[0].0, |(k, _)| *k)
}

fn default_time_ms(now: i64, tz: &TimeZone) -> i64 {
    let base = Timestamp::from_millisecond(now)
        .ok()
        .map(|t| t.to_zoned(tz.clone()));
    base.and_then(|z| {
        let next = z.checked_add(1.hour()).ok()?;
        next.date()
            .at(next.hour(), 0, 0, 0)
            .to_zoned(tz.clone())
            .ok()
            .map(|t| t.timestamp().as_millisecond())
    })
    .unwrap_or(now + 3600 * 1000)
}

fn time_days(now: i64, tz: &TimeZone) -> Vec<(String, jiff::civil::Date)> {
    let Some(start) = Timestamp::from_millisecond(now)
        .ok()
        .map(|t| t.to_zoned(tz.clone()).date())
    else {
        return vec![];
    };
    (0..7)
        .filter_map(|d| {
            let day = start.checked_add(d.days()).ok()?;
            Some((day.strftime("%a").to_string(), day))
        })
        .collect()
}

fn in_words(now: i64, at: i64) -> String {
    let mins = ((at - now).max(0) + 30_000) / 60_000;
    if mins < 60 {
        format!("in {mins} min")
    } else {
        format!("in {} h", (mins + 30) / 60)
    }
}

fn refused_id() -> Id {
    Id::unique("board-window-spend-refused")
}

fn write_spend(
    ui: &Ui,
    b: &mut Board,
    u: &Usage,
    s: &Spec,
    n: f64,
    until: &str,
    spend_at: Option<i64>,
) {
    let n = snap(n, s.step).clamp(s.lo, s.hi);
    if n == 0.0 {
        ui.ctx().data_mut(|d| d.remove::<String>(refused_id()));
        if u.gate.spend > 0.0 {
            b.press("spend: 0", cmd(&["gate-set", r#"{"spend":0}"#]));
        }
        return;
    }
    if SPEND_LANES.contains(&until)
        && b.snap
            .lane(read_key(until))
            .is_none_or(|l| l.queue.rows.is_empty())
    {
        ui.ctx()
            .data_mut(|d| d.insert_temp(refused_id(), until.to_string()));
        return;
    }
    ui.ctx().data_mut(|d| d.remove::<String>(refused_id()));
    let value = if n.fract() == 0.0 {
        json!(Whole::of(n))
    } else {
        json!(n)
    };
    let mut keys = Map::new();
    keys.insert("spend".into(), value);
    keys.insert("spend_until".into(), json!(until));
    if until == "time" {
        if let Some(at) = spend_at {
            keys.insert("spend_at".into(), json!(at));
        }
    }
    let args = Value::Object(keys).to_string();
    b.press(format!("spend: {}", tenth(n)), cmd(&["gate-set", &args]));
}

fn amber_line(ui: &mut Ui, t: &theme::Palette, words: String) {
    ui.end_row();
    ui.horizontal(|ui| {
        dot(ui, t.amber, true);
        ui.add(Label::new(RichText::new(words).color(t.amber)).wrap());
    });
}

fn spend_row(ui: &mut Ui, b: &mut Board, u: &Usage, tz: &TimeZone, s: &Spec) {
    let t = theme::tokens(ui.ctx());
    let now = now_ms(u, tz);
    let slope = sloping(&u.gate, now);
    let active = s.value > 0.0;
    let until = b
        .picks
        .get(SPEND_UNTIL)
        .map(String::as_str)
        .filter(|k| !k.is_empty())
        .or_else(|| (!u.gate.spend_until.is_empty()).then_some(u.gate.spend_until.as_str()))
        .unwrap_or("tools")
        .to_string();
    let target_ms = b
        .picks
        .get("spend at")
        .and_then(|t| t.parse::<i64>().ok())
        .or(u.gate.spend_at)
        .filter(|at| *at > now)
        .unwrap_or_else(|| default_time_ms(now, tz));
    let refused_lane = ui.ctx().data(|d| d.get_temp::<String>(refused_id()));
    let refused = match refused_lane {
        Some(lane) if lane == until => Some(format!("The {lane} lane is empty now.")),
        Some(_) => {
            ui.ctx().data_mut(|d| d.remove::<String>(refused_id()));
            None
        }
        None => None,
    };
    let amber = (active && !slope) || refused.is_some();
    if let Some(next) = s.field_edit(ui, amber, slope) {
        write_spend(ui, b, u, s, next, &until, Some(target_ms));
    }
    if slope {
        if let Some(end) = end_ms(&u.gate) {
            let gone = when_hm(end + SLOPE_MS, tz);
            amber_line(ui, t, format!("sloping back, gone at {gone}"));
        }
        return;
    }
    keep_beside_list(ui, "until", SPEND_UNTIL);
    ui.label(RichText::new("until").color(t.faint));
    let labels: Vec<&str> = UNTILS.iter().map(|(_, l)| *l).collect();
    let prev_override = ui.visuals().override_text_color;
    if !active && refused.is_none() {
        ui.visuals_mut().override_text_color = Some(t.faint);
    }
    let picked = Controls::dropdown(ui, SPEND_UNTIL, until_label(&until), &labels, &[]);
    ui.visuals_mut().override_text_color = prev_override;
    if let Some(label) = picked {
        let next_until = until_key(&label);
        b.picks.insert(SPEND_UNTIL.into(), next_until.into());
        ui.ctx().data_mut(|d| d.remove::<String>(refused_id()));
        if active {
            write_spend(ui, b, u, s, u.gate.spend, next_until, Some(target_ms));
        }
        return;
    }
    if until == "time" {
        let days = time_days(now, tz);
        let cur = Timestamp::from_millisecond(target_ms)
            .ok()
            .map(|t| t.to_zoned(tz.clone()));
        let day_shown = cur
            .as_ref()
            .map_or_else(|| "Fri".into(), |z| z.strftime("%a").to_string());
        let hour_shown = cur
            .as_ref()
            .map_or_else(|| "18:00".into(), |z| z.strftime("%H:%M").to_string());
        let day_names: Vec<&str> = days.iter().map(|(n, _)| n.as_str()).collect();
        let mut new_at = None;
        if let Some(d_label) = Controls::dropdown(ui, "spend day", &day_shown, &day_names, &[]) {
            if let (Some((_, date)), Some(z)) =
                (days.iter().find(|(n, _)| *n == d_label), cur.as_ref())
            {
                if let Ok(zoned) = date.at(z.hour(), z.minute(), 0, 0).to_zoned(tz.clone()) {
                    new_at = Some(zoned.timestamp().as_millisecond());
                }
            }
        }
        if let Some(h_label) = Controls::dropdown(ui, "spend time", &hour_shown, &HOURS, &[]) {
            if let (Some(h), Some(z)) = (
                h_label.get(..2).and_then(|s| s.parse::<i8>().ok()),
                cur.as_ref(),
            ) {
                if let Ok(zoned) = z.date().at(h, 0, 0, 0).to_zoned(tz.clone()) {
                    new_at = Some(zoned.timestamp().as_millisecond());
                }
            }
        }
        if let Some(at) = new_at {
            b.picks.insert("spend at".into(), at.to_string());
            if active {
                write_spend(ui, b, u, s, u.gate.spend, "time", Some(at));
            }
        }
        ui.add(Label::new(RichText::new(in_words(now, target_ms)).color(t.faint)).wrap());
        return;
    }
    if let Some(why) = refused {
        ui.add(Label::new(RichText::new(why).color(t.red)).wrap());
    } else if active {
        let (count, eta) = lane_eta_snap(&b.snap, u, &until, tz);
        amber_line(ui, t, lane_left(count, eta, tz));
    }
    if let Some(why) = &s.bad {
        ui.add(Label::new(RichText::new(why).color(t.red)).wrap());
    }
}

fn lane_left(count: usize, eta: Option<i64>, tz: &TimeZone) -> String {
    let left = format!("{} left", plural(count, "item", "items"));
    match eta {
        Some(at) => format!("Lane empty about {}, {left}", when_hm(at, tz)),
        None => left,
    }
}

pub(crate) fn snap(n: f64, step: f64) -> f64 {
    GateControls::snap(n, step)
}

pub fn grid(ui: &mut Ui, b: &mut Board, u: &Usage, tz: &TimeZone) {
    let t = theme::tokens(ui.ctx());
    let specs = specs(u.gate.mode, u, tz);
    if specs.is_empty() {
        Limits::light(ui.ctx(), None);
        return;
    }
    let mut pointed = None;
    crate::parts::grid(ui, "gate rows", 2, |ui| {
        for s in specs {
            let label = ui
                .with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.allocate_ui_with_layout(
                        vec2(ui.spacing().interact_size.x, CONTROL_HIGH),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.add(
                                Label::new(RichText::new(s.label).color(t.muted))
                                    .sense(Sense::hover()),
                            )
                        },
                    )
                    .inner
                })
                .inner
                .on_hover_text(s.hover);
            let row = ui
                .vertical(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        fill(ui);
                        if s.key == "spend" {
                            spend_row(ui, b, u, tz, &s);
                        } else {
                            s.control(ui, b);
                            ui.add(Label::new(RichText::new(&s.note).color(t.faint)).wrap());
                            if let Some(then) = &s.then {
                                ui.add(
                                    Label::new(RichText::new(then).color(Tone::Green.colour(t)))
                                        .wrap(),
                                );
                            }
                            if let Some(why) = &s.bad {
                                ui.add(Label::new(RichText::new(why).color(t.red)).wrap());
                            }
                        }
                    });
                })
                .response
                .on_hover_text(s.hover);
            if label.hovered() || row.hovered() {
                pointed = Limits::line_of(s.key);
            }
            ui.end_row();
        }
    });
    Limits::light(ui.ctx(), pointed);
}

pub(crate) fn write(b: &mut Board, s: &Spec, n: f64) {
    let n = snap(n, s.step).clamp(s.lo, s.hi);
    if (n - s.value).abs() < f64::EPSILON {
        return;
    }
    let value = if n.fract() == 0.0 {
        json!(Whole::of(n))
    } else {
        json!(n)
    };
    let mut keys = Map::new();
    keys.insert(s.key.to_string(), value);
    let args = Value::Object(keys).to_string();
    b.press(
        format!("{}: {}", s.key, tenth(n)),
        cmd(&["gate-set", &args]),
    );
}
