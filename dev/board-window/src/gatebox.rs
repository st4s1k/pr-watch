use crate::curve::{pause_cal, shape_in};
use crate::gate::{calendar_of, points_of};
use crate::gatewords::GateWords;
use crate::icons::Icon;
use crate::limits::Limits;
use crate::parts::fill;
use crate::pause::PauseLine;
use crate::reader::gaterule::Mode;
use crate::reader::usage::Usage;
use crate::run::cmd;
use crate::theme::{
    Tone, ACCENT, CONTROL_CORNER, CONTROL_HIGH, LINE, RAISED, RED, SURFACE, TEXT, TEXT2, TEXT3,
};
use crate::whole::Whole;
use crate::Board;
use eframe::egui::{
    self, accesskit::Role, vec2, Align, Color32, CornerRadius, DragValue, Id, Key, Label, Layout,
    Rect, Response, RichText, Sense, Shape, Slider, Stroke, StrokeKind, Ui, UiBuilder, WidgetInfo,
};
use jiff::tz::TimeZone;
use serde_json::{json, Map, Value};

const FIELD: f32 = 74.0;
const ARROWS: f32 = 14.0;
const HOT: Color32 = Color32::from_rgb(0x5d, 0x66, 0x7a);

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
        let key = ui.scope_id().with(self.key);
        let mut v = Self::held(ui, key).unwrap_or(self.value);
        ui.label(RichText::new("Sharp").color(TEXT3));
        ui.spacing_mut().slider_width = 92.0;
        let res = ui.add(
            Slider::new(&mut v, self.lo..=self.hi)
                .step_by(self.step)
                .show_value(false)
                .trailing_fill(true),
        );
        ui.label(RichText::new("Soft").color(TEXT3));
        ui.label(RichText::new(tenth(v)).color(TEXT));
        res.widget_info(|| WidgetInfo::slider(true, v, self.label));
        self.dragging(ui, b, &res, key, v);
        if res.changed() && !res.dragged() && !res.drag_stopped() {
            write(b, self, v);
        }
    }

    fn field(&self, ui: &mut Ui, b: &mut Board) {
        let key = ui.scope_id().with(self.key);
        let mut v = Self::held(ui, key).unwrap_or(self.value);
        let (rect, _) = ui.allocate_exact_size(vec2(FIELD, CONTROL_HIGH), Sense::hover());
        let frame = ui.painter().add(Shape::Noop);
        let text = Rect::from_min_max(rect.min, rect.max - vec2(ARROWS, 0.0));
        let mut inner = ui.new_child(
            UiBuilder::new()
                .max_rect(text)
                .layout(Layout::left_to_right(Align::Center)),
        );
        Self::plain(&mut inner);
        let shown = DragValue::new(&mut v)
            .range(self.lo..=self.hi)
            .speed(self.step * 0.2)
            .clamp_existing_to_range(false)
            .update_while_editing(false)
            .custom_formatter(|n, _| tenth(n));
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
        let (fill, edge) = match (focus, res.hovered()) {
            (true, _) => (SURFACE, ACCENT),
            (_, true) => (RAISED, HOT),
            _ => (RAISED, LINE),
        };
        let round = CornerRadius::same(CONTROL_CORNER);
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
            write(b, self, self.value + by * self.step);
        }
        self.dragging(ui, b, &res, key, v);
        if kept && !res.dragged() && !res.drag_stopped() {
            write(b, self, v);
        }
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
                ui.painter().rect_filled(
                    r.shrink(1.0),
                    CornerRadius::same(2),
                    Color32::from_white_alpha(18),
                );
            }
            icon.image(10.0, TEXT2)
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
            points_of(u),
            50.0,
            "Ahead at most",
            "How far ahead of the calendar's line the builds may go before they pause.",
        )
    };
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
                points.value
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
    vec![points, gap, start, corner]
}

pub(crate) fn snap(n: f64, step: f64) -> f64 {
    let n = (n / step).round() * step;
    (n * 10.0).round() / 10.0
}

pub fn grid(ui: &mut Ui, b: &mut Board, u: &Usage, tz: &TimeZone) {
    let specs = specs(u.gate.mode, u, tz);
    if specs.is_empty() {
        Limits::light(ui.ctx(), None);
        return;
    }
    let mut pointed = None;
    crate::parts::grid(ui, "gate rows", 2, |ui| {
        for s in specs {
            let label = ui
                .add(Label::new(RichText::new(s.label).color(TEXT2)).sense(Sense::hover()))
                .on_hover_text(s.hover);
            let row = ui
                .horizontal(|ui| {
                    fill(ui);
                    s.control(ui, b);
                    ui.scope(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.label(RichText::new(&s.note).color(TEXT3));
                        if let Some(then) = &s.then {
                            ui.label(RichText::new(then).color(Tone::Good.colour()));
                        }
                        if let Some(why) = &s.bad {
                            ui.label(RichText::new(why).color(RED));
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
    if n == s.value {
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
