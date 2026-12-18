use crate::controls::Controls;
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
use crate::whole::Whole;
use crate::Board;
use eframe::egui::{
    self, accesskit::Role, vec2, Align, Color32, CornerRadius, DragValue, Id, Key, Label, Layout,
    Rect, Response, RichText, Sense, Shape, Slider, Stroke, StrokeKind, Ui, UiBuilder, WidgetInfo,
};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan};
use prw_ui::icons::Icon;
use prw_ui::theme::{self, Tone, CONTROL_CORNER, CONTROL_HIGH};
use serde_json::{json, Map, Value};

const FIELD: f32 = 74.0;
const ARROWS: f32 = 14.0;

const UNTILS: [(&str, &str); 5] = [
    ("tools", "the tools lane is empty"),
    ("app", "the app lane is empty"),
    ("bugs", "the bugs lane is empty"),
    ("tests", "the tests lane is empty"),
    ("time", "a time"),
];

const HOURS: [&str; 24] = [
    "00:00", "01:00", "02:00", "03:00", "04:00", "05:00", "06:00", "07:00", "08:00", "09:00",
    "10:00", "11:00", "12:00", "13:00", "14:00", "15:00", "16:00", "17:00", "18:00", "19:00",
    "20:00", "21:00", "22:00", "23:00",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unit {
    Pct,
    None,
}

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

impl Spec {
    pub fn control(&self, ui: &mut Ui, b: &mut Board) {
        match (self.key, self.unit) {
            ("corner", _) => self.corner(ui, b),
            _ => self.field(ui, b),
        }
    }

    fn held(ui: &Ui, id: Id) -> Option<f64> {
        ui.data(|d| d.get_temp::<f64>(id))
    }

    fn dragging(&self, ui: &Ui, b: &mut Board, res: &Response, id: Id, v: f64) {
        if res.dragged() {
            ui.data_mut(|d| d.insert_temp(id, snap(v, self.step)));
        } else if res.drag_stopped() {
            ui.data_mut(|d| d.remove_temp::<f64>(id));
            write(b, self, v);
        }
    }

    fn corner(&self, ui: &mut Ui, b: &mut Board) {
        let t = theme::tokens(ui.ctx());
        let key = ui.scope_id().with(self.key);
        let mut v = Self::held(ui, key).unwrap_or(self.value);
        ui.label(RichText::new("Sharp").color(t.faint));
        ui.spacing_mut().slider_width = 92.0;
        let res = ui.add(
            Slider::new(&mut v, self.lo..=self.hi)
                .step_by(self.step)
                .show_value(false)
                .trailing_fill(true),
        );
        ui.label(RichText::new("Soft").color(t.faint));
        ui.label(RichText::new(tenth(v)).color(t.text));
        res.widget_info(|| WidgetInfo::slider(true, v, self.label));
        self.dragging(ui, b, &res, key, v);
        if res.changed() && !res.dragged() && !res.drag_stopped() {
            write(b, self, v);
        }
    }

    fn field(&self, ui: &mut Ui, b: &mut Board) {
        if let Some(next) = self.field_edit(ui, false, false) {
            write(b, self, next);
        }
    }

    fn field_edit(&self, ui: &mut Ui, amber: bool, read_only: bool) -> Option<f64> {
        let t = theme::tokens(ui.ctx());
        let key = ui.scope_id().with(self.key);
        let mut v = Self::held(ui, key).unwrap_or(self.value);
        let (rect, _) = ui.allocate_exact_size(vec2(FIELD, CONTROL_HIGH), Sense::hover());
        let frame = ui.painter().add(Shape::Noop);
        let text = if read_only {
            rect
        } else {
            Rect::from_min_max(rect.min, rect.max - vec2(ARROWS, 0.0))
        };
        let mut inner = ui.new_child(
            UiBuilder::new()
                .max_rect(text)
                .layout(Layout::left_to_right(Align::Center)),
        );
        Self::plain(&mut inner);
        let round = CornerRadius::same(CONTROL_CORNER);
        if read_only {
            let label = format!("+{}\u{a0}%", tenth(self.value));
            inner.centered_and_justified(|ui| {
                ui.label(RichText::new(label).color(t.muted));
            });
            ui.painter().set(
                frame,
                Shape::Rect(egui::epaint::RectShape::new(
                    rect,
                    round,
                    t.raised,
                    Stroke::new(1.0, t.edge),
                    StrokeKind::Inside,
                )),
            );
            return None;
        }
        if amber {
            inner.visuals_mut().override_text_color = Some(t.amber);
        }
        let is_spend = self.key == "spend";
        let shown = DragValue::new(&mut v)
            .range(self.lo..=self.hi)
            .speed(self.step * 0.2)
            .clamp_existing_to_range(false)
            .update_while_editing(false)
            .custom_formatter(move |n, _| {
                if is_spend && n > 0.0 {
                    format!("+{}", tenth(n))
                } else {
                    tenth(n)
                }
            });
        let res = inner.add_sized(
            text.size(),
            if self.unit == Unit::Pct {
                shown.suffix("\u{a0}%")
            } else {
                shown
            },
        );
        res.widget_info(|| {
            let mut info = WidgetInfo::drag_value(true, v);
            info.label = Some(self.label.into());
            info
        });
        let kept = Self::typed(ui, &res);
        let focus = ui.memory(|m| m.has_focus(res.id));
        let (fill, edge) = match (focus, amber, res.hovered()) {
            (true, _, _) => (t.bg, t.blue),
            (_, true, _) => (t.raised, t.amber),
            (_, _, true) => (t.raised, t.raised_edge),
            _ => (t.raised, t.edge),
        };
        ui.painter().set(
            frame,
            Shape::Rect(egui::epaint::RectShape::new(
                rect,
                round,
                fill,
                Stroke::new(1.0, edge),
                StrokeKind::Inside,
            )),
        );
        let divide = Stroke::new(1.0, edge.gamma_multiply(0.6));
        ui.painter()
            .vline(rect.right() - ARROWS, rect.y_range().shrink(3.0), divide);
        let by = self.arrows(ui, rect);
        if by != 0.0 {
            return Some(self.value + by * self.step);
        }
        if res.dragged() {
            ui.data_mut(|d| d.insert_temp(key, snap(v, self.step)));
            return None;
        }
        if res.drag_stopped() {
            ui.data_mut(|d| d.remove_temp::<f64>(key));
            return Some(v);
        }
        if kept {
            return Some(v);
        }
        None
    }

    fn plain(ui: &mut Ui) {
        let vis = ui.visuals_mut();
        for w in [
            &mut vis.widgets.inactive,
            &mut vis.widgets.hovered,
            &mut vis.widgets.active,
        ] {
            w.bg_fill = Color32::TRANSPARENT;
            w.weak_bg_fill = Color32::TRANSPARENT;
            w.bg_stroke = Stroke::NONE;
        }
        ui.spacing_mut().interact_size = vec2(0.0, CONTROL_HIGH);
    }

    fn arrows(&self, ui: &mut Ui, field: Rect) -> f64 {
        let t = theme::tokens(ui.ctx());
        let up = Rect::from_min_max(field.right_top() - vec2(ARROWS, 0.0), field.right_center());
        let down = Rect::from_min_max(
            field.right_center() - vec2(ARROWS, 0.0),
            field.right_bottom(),
        );
        let mut by = 0.0;
        for (r, icon, way, name) in [(up, Icon::Up, 1.0, "up"), (down, Icon::Down, -1.0, "down")] {
            let res = ui.interact(r, ui.scope_id().with((self.key, name)), Sense::click());
            res.widget_info(|| {
                WidgetInfo::labeled(Role::Button, true, format!("{} {name}", self.label))
            });
            if res.hovered() {
                ui.painter()
                    .rect_filled(r.shrink(1.0), CornerRadius::same(2), t.hover);
            }
            icon.image(10.0)
                .tint(t.muted)
                .paint_at(ui, Rect::from_center_size(r.center(), vec2(10.0, 10.0)));
            if res.clicked() {
                by = way;
            }
        }
        by
    }

    fn typed(ui: &mut Ui, res: &Response) -> bool {
        let (editing, dropped) = (res.id.with("editing"), res.id.with("dropped"));
        let was = ui.data(|d| d.get_temp::<bool>(editing)) == Some(true);
        let skip = ui.data_mut(|d| d.remove_temp::<bool>(dropped)) == Some(true);
        if was && ui.input(|i| i.key_pressed(Key::Escape)) {
            ui.data_mut(|d| d.insert_temp(dropped, true));
        }
        let now = ui.memory(|m| m.has_focus(res.id));
        ui.data_mut(|d| d.insert_temp(editing, now));
        res.changed() && !skip
    }
}

pub fn tenth(n: f64) -> String {
    let n = (n * 10.0).round() / 10.0;
    if n.fract() == 0.0 {
        format!("{}", Whole::of(n))
    } else {
        format!("{n:.1}")
    }
}

fn spec(key: &'static str, value: f64, hi: f64, label: &'static str, hover: &'static str) -> Spec {
    Spec {
        key,
        value,
        lo: 0.0,
        hi,
        step: 1.0,
        unit: Unit::Pct,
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
    let corner = Spec {
        step: 0.1,
        unit: Unit::None,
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

fn spend_row(ui: &mut Ui, b: &mut Board, u: &Usage, tz: &TimeZone, s: &Spec) {
    let t = theme::tokens(ui.ctx());
    let now = now_ms(u, tz);
    let slope = sloping(&u.gate, now);
    let active = s.value > 0.0;
    let until = b
        .picks
        .get("spend until")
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
            ui.label(RichText::new(format!("sloping back, gone at {gone}")).color(t.faint));
        }
        return;
    }
    ui.label(RichText::new("until").color(t.faint));
    let labels: Vec<&str> = UNTILS.iter().map(|(_, l)| *l).collect();
    let picked = ui
        .scope(|ui| {
            if !active && refused.is_none() {
                ui.visuals_mut().override_text_color = Some(t.faint);
            }
            Controls::dropdown(ui, "spend until", until_label(&until), &labels, &[])
        })
        .inner;
    if let Some(label) = picked {
        let next_until = until_key(&label);
        b.picks.insert("spend until".into(), next_until.into());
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
        ui.label(RichText::new(in_words(now, target_ms)).color(t.faint));
        return;
    }
    if let Some(why) = refused {
        ui.label(RichText::new(why).color(t.red));
    } else if active {
        let (count, eta) = lane_eta_snap(&b.snap, u, &until, tz);
        let status = match eta {
            Some(at) => format!("{count} left, about {}", when_hm(at, tz)),
            None => format!("{count} left"),
        };
        ui.label(RichText::new(status).color(t.faint));
    }
    if let Some(why) = &s.bad {
        ui.label(RichText::new(why).color(t.red));
    }
}

pub(crate) fn snap(n: f64, step: f64) -> f64 {
    let n = (n / step).round() * step;
    (n * 10.0).round() / 10.0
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
                .add(Label::new(RichText::new(s.label).color(t.muted)).sense(Sense::hover()))
                .on_hover_text(s.hover);
            let row = ui
                .horizontal(|ui| {
                    fill(ui);
                    if s.key == "spend" {
                        spend_row(ui, b, u, tz, &s);
                    } else {
                        s.control(ui, b);
                        ui.scope(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            ui.label(RichText::new(&s.note).color(t.faint));
                            if let Some(then) = &s.then {
                                ui.label(RichText::new(then).color(Tone::Green.colour(t)));
                            }
                            if let Some(why) = &s.bad {
                                ui.label(RichText::new(why).color(t.red));
                            }
                        });
                    }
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
