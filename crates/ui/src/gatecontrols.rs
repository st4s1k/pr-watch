use crate::icons::Icon;
use crate::parts::{fill, grid, text_width};
use crate::theme::{self, regular, Tone, BODY, CONTROL_CORNER, CONTROL_HIGH};
use crate::whole::Whole;
use egui::{
    self, accesskit::Role, layers::ShapeIdx, vec2, Align, Color32, CornerRadius, DragValue, Id,
    Key, Label, Layout, Rect, Response, RichText, Sense, Shape, Slider, Stroke, StrokeKind, Ui,
    UiBuilder, WidgetInfo,
};

use std::borrow::Cow;

const FIELD: f32 = 74.0;
const ARROWS: f32 = 14.0;
const SLIDER_WIDE: f32 = 92.0;
const SLIDER_LEAST: f32 = 40.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GateUnit {
    Pct,
    None,
}

#[derive(Clone, Debug)]
pub struct GateSpec {
    pub key: &'static str,
    pub line_key: Option<&'static str>,
    pub value: f64,
    pub lo: f64,
    pub hi: f64,
    pub step: f64,
    pub unit: GateUnit,
    pub label: &'static str,
    pub hover: &'static str,
    pub note: Cow<'static, str>,
    pub then: Option<String>,
    pub bad: Option<String>,
    pub read_only: bool,
    pub amber: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GateChange {
    pub key: &'static str,
    pub value: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GateEvent {
    pub changed: Option<GateChange>,
    pub hovered_line: Option<&'static str>,
}

pub struct GateControls;

impl GateControls {
    pub fn tenth(n: f64) -> String {
        let n = (n * 10.0).round() / 10.0;
        if n.fract() == 0.0 {
            format!("{}", Whole::of(n))
        } else {
            format!("{n:.1}")
        }
    }

    pub fn snap(n: f64, step: f64) -> f64 {
        let n = (n / step).round() * step;
        (n * 10.0).round() / 10.0
    }

    fn held(ui: &Ui, id: Id) -> Option<f64> {
        ui.data(|d| d.get_temp::<f64>(id))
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
        ui.spacing_mut().interact_size = vec2(theme::NO_GAP, CONTROL_HIGH);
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

    fn arrows(ui: &mut Ui, spec: &GateSpec, field: Rect) -> f64 {
        let t = theme::tokens(ui.ctx());
        let forced = theme::forced_hover(ui.ctx());
        let up = Rect::from_min_max(field.right_top() - vec2(ARROWS, 0.0), field.right_center());
        let down = Rect::from_min_max(
            field.right_center() - vec2(ARROWS, 0.0),
            field.right_bottom(),
        );
        let mut by = 0.0;
        for (r, icon, way, name) in [(up, Icon::Up, 1.0, "up"), (down, Icon::Down, -1.0, "down")] {
            let res = ui.interact(r, ui.scope_id().with((spec.key, name)), Sense::click());
            res.widget_info(|| {
                WidgetInfo::labeled(
                    Role::Button,
                    ui.is_enabled(),
                    format!("{} {name}", spec.label),
                )
            });
            if res.hovered() || (forced && name == "up") {
                ui.painter().rect_filled(
                    r.shrink(theme::KIT_STROKE),
                    CornerRadius::same(theme::ARROW_CORNER),
                    t.hover,
                );
            }
            icon.image(theme::ARROW_ICON).tint(t.muted).paint_at(
                ui,
                Rect::from_center_size(r.center(), vec2(theme::ARROW_ICON, theme::ARROW_ICON)),
            );
            if res.clicked() {
                by = way;
            }
        }
        by
    }

    pub fn numeric(ui: &mut Ui, spec: &GateSpec) -> Option<f64> {
        let key = ui.scope_id().with(spec.key);
        let mut v = Self::held(ui, key).unwrap_or(spec.value);
        let (rect, _) = ui.allocate_exact_size(vec2(FIELD, CONTROL_HIGH), Sense::hover());
        let frame = ui.painter().add(Shape::Noop);
        let text = if spec.read_only {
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
        if spec.read_only {
            Self::read_only_numeric(ui, &mut inner, frame, rect, spec.value);
            return None;
        }
        let res = Self::drag_value(&mut inner, spec, &mut v, text);
        let kept = Self::typed(ui, &res);
        Self::paint_numeric_frame(ui, frame, rect, spec, &res);
        let by = Self::arrows(ui, spec, rect);
        if by != 0.0 {
            return Some(
                Self::snap(spec.value + by * spec.step, spec.step).clamp(spec.lo, spec.hi),
            );
        }
        Self::commit_drag(ui, key, spec, &res, v, kept)
    }

    fn read_only_numeric(ui: &Ui, inner: &mut Ui, frame: ShapeIdx, rect: Rect, value: f64) {
        let t = theme::tokens(ui.ctx());
        let label = format!("+{}\u{a0}%", Self::tenth(value));
        inner.centered_and_justified(|ui| {
            ui.label(RichText::new(label).color(t.muted));
        });
        Self::paint_frame(ui, frame, rect, t.raised, t.raised_edge);
    }

    fn drag_value(inner: &mut Ui, spec: &GateSpec, v: &mut f64, text: Rect) -> Response {
        if spec.amber {
            inner.visuals_mut().override_text_color = Some(theme::tokens(inner.ctx()).amber);
        }
        let is_spend = spec.key == "spend";
        let shown = DragValue::new(v)
            .range(spec.lo..=spec.hi)
            .speed(spec.step * 0.2)
            .clamp_existing_to_range(false)
            .update_while_editing(false)
            .custom_formatter(move |n, _| {
                if is_spend && n > 0.0 {
                    format!("+{}", Self::tenth(n))
                } else {
                    Self::tenth(n)
                }
            });
        let res = inner.add_sized(
            text.size(),
            if spec.unit == GateUnit::Pct {
                shown.suffix("\u{a0}%")
            } else {
                shown
            },
        );
        let value = *v;
        let enabled = inner.is_enabled();
        res.widget_info(|| {
            let mut info = WidgetInfo::drag_value(enabled, value);
            info.label = Some(spec.label.into());
            info
        });
        res
    }

    fn paint_numeric_frame(ui: &Ui, frame: ShapeIdx, rect: Rect, spec: &GateSpec, res: &Response) {
        let t = theme::tokens(ui.ctx());
        let focus = ui.memory(|m| m.has_focus(res.id));
        let hovered = res.hovered() || theme::forced_hover(ui.ctx());
        let (fill, edge) = match (focus, spec.amber, hovered) {
            (true, _, _) => (t.bg, t.focus),
            (_, true, _) => (t.raised, t.amber),
            (_, _, true) => (t.hover, t.muted),
            _ => (t.raised, t.raised_edge),
        };
        Self::paint_frame(ui, frame, rect, fill, edge);
        let divide = Stroke::new(theme::KIT_STROKE, t.edge);
        ui.painter().vline(
            rect.right() - ARROWS,
            rect.y_range().shrink(theme::INLINE_LINE_GAP),
            divide,
        );
    }

    fn paint_frame(ui: &Ui, frame: ShapeIdx, rect: Rect, fill: Color32, edge: Color32) {
        ui.painter().set(
            frame,
            Shape::Rect(egui::epaint::RectShape::new(
                rect,
                CornerRadius::same(CONTROL_CORNER),
                fill,
                Stroke::new(theme::KIT_STROKE, edge),
                StrokeKind::Inside,
            )),
        );
    }

    fn commit_drag(
        ui: &mut Ui,
        key: Id,
        spec: &GateSpec,
        res: &Response,
        v: f64,
        committed: bool,
    ) -> Option<f64> {
        if res.dragged() {
            ui.data_mut(|d| d.insert_temp(key, Self::snap(v, spec.step)));
            return None;
        }
        if res.drag_stopped() {
            ui.data_mut(|d| d.remove_temp::<f64>(key));
            return Some(Self::snap(v, spec.step).clamp(spec.lo, spec.hi));
        }
        committed.then(|| Self::snap(v, spec.step).clamp(spec.lo, spec.hi))
    }

    pub fn slider(ui: &mut Ui, spec: &GateSpec) -> Option<f64> {
        let t = theme::tokens(ui.ctx());
        let key = ui.scope_id().with(spec.key);
        let mut v = Self::held(ui, key).unwrap_or(spec.value);
        let widest = Self::tenth(spec.hi - spec.step);
        let words: f32 = ["Sharp", "Soft", &widest]
            .map(|w| text_width(ui.ctx(), w, regular(BODY)) + ui.spacing().item_spacing.x)
            .iter()
            .sum();
        ui.spacing_mut().slider_width =
            (ui.max_rect().width() - words).clamp(SLIDER_LEAST, SLIDER_WIDE);
        ui.label(RichText::new("Sharp").color(t.faint));
        let res = ui
            .scope(|ui| {
                ui.visuals_mut().widgets.inactive.bg_fill = t.raised_edge;
                ui.add(
                    Slider::new(&mut v, spec.lo..=spec.hi)
                        .step_by(spec.step)
                        .show_value(false)
                        .trailing_fill(true),
                )
            })
            .inner;
        ui.label(RichText::new("Soft").color(t.faint));
        ui.label(RichText::new(Self::tenth(v)).color(t.text));
        res.widget_info(|| WidgetInfo::slider(ui.is_enabled(), v, spec.label));
        Self::commit_drag(ui, key, spec, &res, v, res.changed())
    }

    pub fn row_control(ui: &mut Ui, spec: &GateSpec) -> Option<f64> {
        if spec.key == "corner" {
            Self::slider(ui, spec)
        } else {
            Self::numeric(ui, spec)
        }
    }

    pub fn custom_row(
        ui: &mut Ui,
        label: &str,
        hover: &str,
        line_key: Option<&'static str>,
        body: impl FnOnce(&mut Ui),
    ) -> Option<&'static str> {
        let t = theme::tokens(ui.ctx());
        let label_resp = ui
            .with_layout(Layout::top_down(Align::Min), |ui| {
                ui.allocate_ui_with_layout(
                    vec2(ui.spacing().interact_size.x, CONTROL_HIGH),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.add(
                            Label::new(RichText::new(label).color(t.muted)).sense(Sense::hover()),
                        )
                    },
                )
                .inner
            })
            .inner;
        let label_resp = if hover.is_empty() {
            label_resp
        } else {
            crate::widgets::tooltip(label_resp, hover)
        };
        let row_resp = ui
            .vertical(|ui| {
                ui.horizontal_wrapped(|ui| {
                    fill(ui);
                    body(ui);
                });
            })
            .response;
        let row_resp = if hover.is_empty() {
            row_resp
        } else {
            crate::widgets::tooltip(row_resp, hover)
        };
        ui.end_row();
        (label_resp.hovered() || row_resp.hovered())
            .then_some(line_key)
            .flatten()
    }

    pub fn grid(ui: &mut Ui, id: &str, specs: &[GateSpec]) -> GateEvent {
        if specs.is_empty() {
            return GateEvent::default();
        }
        grid(ui, id, 2, |ui| Self::rows(ui, specs))
    }

    pub fn rows(ui: &mut Ui, specs: &[GateSpec]) -> GateEvent {
        let t = theme::tokens(ui.ctx());
        let mut event = GateEvent::default();
        for spec in specs {
            let hovered = Self::custom_row(ui, spec.label, spec.hover, spec.line_key, |ui| {
                if let Some(next) = Self::row_control(ui, spec) {
                    if (next - spec.value).abs() >= f64::EPSILON {
                        event.changed = Some(GateChange {
                            key: spec.key,
                            value: next,
                        });
                    }
                }
                if !spec.note.is_empty() {
                    ui.add(Label::new(RichText::new(spec.note.as_ref()).color(t.faint)).wrap());
                }
                if let Some(then) = &spec.then {
                    ui.add(Label::new(RichText::new(then).color(Tone::Green.colour(t))).wrap());
                }
                if let Some(why) = &spec.bad {
                    ui.add(Label::new(RichText::new(why).color(t.red)).wrap());
                }
            });
            if hovered.is_some() {
                event.hovered_line = hovered;
            }
        }
        event
    }
}
