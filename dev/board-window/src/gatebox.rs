// "Builds may use"'s grid: for the picked choice each number it holds is one row, its label on the left, its control
// on the right (Spec::control), a hover text on the row (the maintainer, 2026-10-30: "usage modes are not configurable I
// think, there are no inputs which were previously in the claude mod version"). A change, whatever the control,
// runs one `gate-set` with that one key. The old board's boxes were devboard/hooks/gatebox.tsx and BuildsMay.tsx boxesOf.
use crate::controls::Controls;
use crate::curve::{pause_cal, shape_of};
use crate::gate::{calendar_of, points_of, resume_of};
use crate::gatewords::GateWords;
use crate::icons::Icon;
use crate::limits::Limits;
use crate::parts::fill;
use crate::reader::gaterule::Mode;
use crate::reader::usage::Usage;
use crate::run::cmd;
use crate::theme::{
    regular, Tone, ACCENT, BODY, CONTROL_CORNER, CONTROL_HIGH, LINE, RAISED, RED, SURFACE, TEXT,
    TEXT2, TEXT3,
};
use crate::Board;
use eframe::egui::{
    self, accesskit::Role, vec2, Align, Color32, CornerRadius, DragValue, Id, Key, Label, Layout,
    Rect, Response, RichText, Sense, Shape, Slider, Stroke, StrokeKind, Ui, UiBuilder, WidgetInfo,
};
use jiff::tz::TimeZone;
use serde_json::{json, Map, Value};

pub const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const FIELD: f32 = 74.0; // a field is this wide
const ARROWS: f32 = 14.0; // its two arrows, inside its right end
const FROM: f32 = 52.0; // a start toggle ("Monday", "Now") is this wide
const DAY: f32 = 33.0; // a day's toggle is this wide
const HOT: Color32 = Color32::from_rgb(0x5d, 0x66, 0x7a); // a field's or toggle's edge under the pointer

/// What kind of control a number gets
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unit {
    Pct,
    None,
    Day,  // 1 Monday to 7 Sunday, shown as the day's name
    Hour, // 0 to 23, shown as "17:00"
    From, // 0 the week's start, 1 now: a two-part toggle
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
    /// Greyed out: the row does not apply now
    pub off: bool,
}

impl Spec {
    /// The row's control, the right one for its number (the maintainer, 2026-10-30, variant B of the controls
    /// sheet): a % or plain number is a field (drag, type, or its arrows inside); the corner a Sharp–Soft slider;
    /// the day seven toggles; the hour a dropdown. Each keeps its change as one `gate-set` (`write`): a drag or a
    /// slide writes when it is let go, not for each frame.
    pub fn control(&self, ui: &mut Ui, b: &mut Board) {
        match (self.key, self.unit) {
            ("corner", _) => self.corner(ui, b),
            (_, Unit::Day) => self.days(ui, b),
            (_, Unit::Hour) => self.hour(ui, b),
            (_, Unit::From) => self.from(ui, b),
            _ => self.field(ui, b),
        }
    }

    /// The number kept while a drag runs, so the gate hears of it once, when the drag is let go
    fn held(ui: &Ui, id: Id) -> Option<f64> {
        ui.data(|d| d.get_temp::<f64>(id))
    }

    /// A drag or a slide: shown while it runs, written once when it is let go
    fn dragging(&self, ui: &Ui, b: &mut Board, res: &Response, id: Id, v: f64) {
        if res.dragged() {
            ui.data_mut(|d| d.insert_temp(id, snap(v, self.step))); // the number it will be, not a tenth between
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
            write(b, self, v); // a click or a key
        }
    }

    /// Seven joined toggles, the day now lit; a click writes that day
    fn days(&self, ui: &mut Ui, b: &mut Board) {
        let was = ui.spacing().item_spacing.x;
        ui.spacing_mut().item_spacing.x = 0.0;
        for (i, name) in DAYS.iter().enumerate() {
            let day = i as f64 + 1.0;
            let (rect, res) = ui.allocate_exact_size(vec2(DAY, CONTROL_HIGH), Sense::click());
            let lit = self.value == day;
            res.widget_info(|| {
                WidgetInfo::selected(Role::Button, true, lit, format!("{} {name}", self.label))
            });
            let (a, z) = (
                if i == 0 { CONTROL_CORNER } else { 0 },
                if i == 6 { CONTROL_CORNER } else { 0 },
            );
            let round = CornerRadius {
                nw: a,
                sw: a,
                ne: z,
                se: z,
            };
            let (fill, edge, text) = match (lit, res.hovered()) {
                (true, _) => (ACCENT.gamma_multiply(0.24), ACCENT, ACCENT),
                (_, true) => (Color32::from_rgb(0x38, 0x3f, 0x4d), HOT, TEXT),
                _ => (RAISED, LINE, TEXT2),
            };
            ui.painter().rect_filled(rect, round, fill);
            ui.painter()
                .rect_stroke(rect, round, Stroke::new(1.0, edge), StrokeKind::Inside);
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                name,
                regular(BODY),
                text,
            );
            if res.clicked() {
                write(b, self, day);
            }
        }
        ui.spacing_mut().item_spacing.x = was;
    }

    /// The rate's start: two toggles side by side, "Monday" and "Now"
    fn from(&self, ui: &mut Ui, b: &mut Board) {
        let was = ui.spacing().item_spacing.x;
        ui.spacing_mut().item_spacing.x = 0.0;
        for (i, name) in ["Monday", "Now"].iter().enumerate() {
            let (rect, res) = ui.allocate_exact_size(vec2(FROM, CONTROL_HIGH), Sense::click());
            let lit = self.value == i as f64;
            res.widget_info(|| {
                WidgetInfo::selected(Role::Button, true, lit, format!("{} {name}", self.label))
            });
            let (a, z) = (
                if i == 0 { CONTROL_CORNER } else { 0 },
                if i == 1 { CONTROL_CORNER } else { 0 },
            );
            let round = CornerRadius {
                nw: a,
                sw: a,
                ne: z,
                se: z,
            };
            let (fill, edge, text) = match (lit, res.hovered()) {
                (true, _) => (ACCENT.gamma_multiply(0.24), ACCENT, ACCENT),
                (_, true) => (Color32::from_rgb(0x38, 0x3f, 0x4d), HOT, TEXT),
                _ => (RAISED, LINE, TEXT2),
            };
            ui.painter().rect_filled(rect, round, fill);
            ui.painter()
                .rect_stroke(rect, round, Stroke::new(1.0, edge), StrokeKind::Inside);
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                name,
                regular(BODY),
                text,
            );
            if res.clicked() {
                write(b, self, i as f64);
            }
        }
        ui.spacing_mut().item_spacing.x = was;
    }

    fn hour(&self, ui: &mut Ui, b: &mut Board) {
        let hours: Vec<String> = (0..24).map(|h| format!("{h:02}:00")).collect();
        let shown = format!("{:02}:00", self.value as i64);
        if let Some(pick) = Controls::dropdown(ui, &self.label.to_lowercase(), &shown, &hours, &[])
        {
            write(b, self, pick[..2].parse().unwrap_or(self.value)); // "09:00" is 9
        }
    }

    /// A field: one frame with the number in it (egui's DragValue) and two small arrows inside its right end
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
            .clamp_existing_to_range(false) // drawing a number outside its range must not write one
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

    /// The field draws its own frame: egui's boxes in it have none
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

    /// The two arrows at the right end of the field: 1.0 when up was pressed, -1.0 for down, else 0.0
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

    /// True when a typed number was kept: egui keeps the typed text when Escape leaves the box, so that one is not counted
    fn typed(ui: &mut Ui, res: &Response) -> bool {
        // egui applies the typed text a frame after Escape left the box: the frame after the Escape does not count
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

/// A number in the board's words: whole without ".0", else one decimal
pub fn tenth(n: f64) -> String {
    let n = (n * 10.0).round() / 10.0;
    if n.fract() == 0.0 {
        format!("{}", n as i64)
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
        off: false,
    }
}

/// The rows of the gate's choice `mode`, from the read's usage `u`; none for the whole week. A row whose number
/// gate.json holds wrongly says why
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
            Spec {
                unit: Unit::From,
                hi: 1.0,
                note: if g.from_now() { GateWords::from_now_note(u, tz) } else { String::new() },
                ..spec(
                    "rate_now",
                    g.rate_now,
                    1.0,
                    "From",
                    "Where the line starts: the week's start, or the builds' use now (it starts again when the rate changes).",
                )
            },
            Spec {
                off: g.from_now(),
                ..spec(
                    "rate_start",
                    g.rate_start,
                    100.0,
                    "Start at",
                    "How much of the week the builds may use at the week's start.",
                )
            },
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
        Mode::AutoDaily => vec![spec(
            "floor",
            g.floor,
            100.0,
            "Builds keep at least",
            "The builds always keep this share of the week; your own work can never take more than the rest.",
        )],
        Mode::Whole | Mode::Line => vec![],
    }
}

/// The calendar's four: the pause points (with where it pauses now), the gap (with where builds go on), then the
/// curve's start and corner
fn calendar(u: &Usage, tz: &TimeZone, corner: Spec) -> Vec<Spec> {
    let cal = calendar_of(u, tz);
    let on = cal.map(|cal| {
        tenth(pause_cal(
            &shape_of(&u.gate),
            cal,
            points_of(u) - resume_of(u),
        ))
    });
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
        Limits::light(ui.ctx(), None);
        return;
    }
    let mut pointed = None; // the line the row under the pointer sets: it is drawn thicker on the charts
    crate::parts::grid(ui, "gate rows", 2, |ui| {
        for s in specs {
            let label = ui
                .add(Label::new(RichText::new(s.label).color(TEXT2)).sense(Sense::hover()))
                .on_hover_text(s.hover);
            let row = ui
                .horizontal(|ui| {
                    fill(ui);
                    ui.add_enabled_ui(!s.off, |ui| s.control(ui, b));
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
                pointed = Limits::line_of(u.gate.mode, s.key);
            }
            ui.end_row();
        }
    });
    Limits::light(ui.ctx(), pointed);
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
    let value = if n.fract() == 0.0 {
        json!(n as i64)
    } else {
        json!(n)
    }; // 9, not 9.0
    let mut keys = Map::new();
    keys.insert(s.key.to_string(), value);
    let args = Value::Object(keys).to_string();
    b.press(
        format!("{}: {}", s.key, tenth(n)),
        cmd(&["gate-set", &args]),
    );
}
