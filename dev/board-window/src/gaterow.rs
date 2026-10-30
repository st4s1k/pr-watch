// The control of one "Builds may use" row, the right one for its number (the maintainer, 2026-10-30, variant B of the
// controls sheet): a % or plain number is a field (drag, type, or its arrows inside); the corner a Sharp–Soft slider;
// the day seven toggles; the hour a dropdown. Each keeps its change as one `gate-set` (gatebox.rs `write`): a drag
// or a slide writes when it is let go, not for each frame.
use crate::controls::dropdown;
use crate::gatebox::{snap, tenth, write, Spec, Unit, DAYS};
use crate::icons::Icon;
use crate::theme::{regular, ACCENT, BODY, CONTROL_CORNER, CONTROL_HIGH, LINE, RAISED, SURFACE, TEXT, TEXT2, TEXT3};
use crate::Board;
use eframe::egui::{
    self, accesskit::Role, vec2, Align, Color32, CornerRadius, DragValue, Id, Key, Layout, Rect, Response, RichText,
    Sense, Shape, Slider, Stroke, StrokeKind, Ui, UiBuilder, WidgetInfo,
};

const FIELD: f32 = 74.0; // a field is this wide
const ARROWS: f32 = 14.0; // its two arrows, inside its right end
const DAY: f32 = 33.0; // a day's toggle is this wide
const HOT: Color32 = Color32::from_rgb(0x5d, 0x66, 0x7a); // a field's or toggle's edge under the pointer

/// The row's control, by the number's kind
pub fn control(ui: &mut Ui, b: &mut Board, s: &Spec) {
    match (s.key, s.unit) {
        ("corner", _) => corner(ui, b, s),
        (_, Unit::Day) => days(ui, b, s),
        (_, Unit::Hour) => hour(ui, b, s),
        _ => field(ui, b, s),
    }
}

/// The number kept while a drag runs, so the gate hears of it once, when the drag is let go
fn held(ui: &Ui, id: Id) -> Option<f64> {
    ui.data(|d| d.get_temp::<f64>(id))
}

/// A drag or a slide: shown while it runs, written once when it is let go
fn dragging(ui: &Ui, b: &mut Board, s: &Spec, res: &Response, id: Id, v: f64) {
    if res.dragged() {
        ui.data_mut(|d| d.insert_temp(id, snap(v, s.step))); // the number it will be, not a tenth between
    } else if res.drag_stopped() {
        ui.data_mut(|d| d.remove_temp::<f64>(id));
        write(b, s, v);
    }
}

fn corner(ui: &mut Ui, b: &mut Board, s: &Spec) {
    let key = ui.scope_id().with(s.key);
    let mut v = held(ui, key).unwrap_or(s.value);
    ui.label(RichText::new("Sharp").color(TEXT3));
    ui.spacing_mut().slider_width = 92.0;
    let res = ui.add(Slider::new(&mut v, s.lo..=s.hi).step_by(s.step).show_value(false).trailing_fill(true));
    ui.label(RichText::new("Soft").color(TEXT3));
    ui.label(RichText::new(tenth(v)).color(TEXT));
    res.widget_info(|| WidgetInfo::slider(true, v, s.label));
    dragging(ui, b, s, &res, key, v);
    if res.changed() && !res.dragged() && !res.drag_stopped() {
        write(b, s, v); // a click or a key
    }
}

/// Seven joined toggles, the day now lit; a click writes that day
fn days(ui: &mut Ui, b: &mut Board, s: &Spec) {
    let was = ui.spacing().item_spacing.x;
    ui.spacing_mut().item_spacing.x = 0.0;
    for (i, name) in DAYS.iter().enumerate() {
        let day = i as f64 + 1.0;
        let (rect, res) = ui.allocate_exact_size(vec2(DAY, CONTROL_HIGH), Sense::click());
        let lit = s.value == day;
        res.widget_info(|| WidgetInfo::selected(Role::Button, true, lit, format!("{} {name}", s.label)));
        let (a, z) = (if i == 0 { CONTROL_CORNER } else { 0 }, if i == 6 { CONTROL_CORNER } else { 0 });
        let round = CornerRadius { nw: a, sw: a, ne: z, se: z };
        let (fill, edge, text) = match (lit, res.hovered()) {
            (true, _) => (ACCENT.gamma_multiply(0.24), ACCENT, ACCENT),
            (_, true) => (Color32::from_rgb(0x38, 0x3f, 0x4d), HOT, TEXT),
            _ => (RAISED, LINE, TEXT2),
        };
        ui.painter().rect_filled(rect, round, fill);
        ui.painter().rect_stroke(rect, round, Stroke::new(1.0, edge), StrokeKind::Inside);
        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, name, regular(BODY), text);
        if res.clicked() {
            write(b, s, day);
        }
    }
    ui.spacing_mut().item_spacing.x = was;
}

fn hour(ui: &mut Ui, b: &mut Board, s: &Spec) {
    let hours: Vec<String> = (0..24).map(|h| format!("{h:02}:00")).collect();
    let shown = format!("{:02}:00", s.value as i64);
    if let Some(pick) = dropdown(ui, &s.label.to_lowercase(), &shown, &hours, &[]) {
        write(b, s, pick[..2].parse().unwrap_or(s.value)); // "09:00" is 9
    }
}

/// A field: one frame with the number in it (egui's DragValue) and two small arrows inside its right end
fn field(ui: &mut Ui, b: &mut Board, s: &Spec) {
    let key = ui.scope_id().with(s.key);
    let mut v = held(ui, key).unwrap_or(s.value);
    let (rect, _) = ui.allocate_exact_size(vec2(FIELD, CONTROL_HIGH), Sense::hover());
    let frame = ui.painter().add(Shape::Noop);
    let text = Rect::from_min_max(rect.min, rect.max - vec2(ARROWS, 0.0));
    let mut inner = ui.new_child(UiBuilder::new().max_rect(text).layout(Layout::left_to_right(Align::Center)));
    plain(&mut inner);
    let shown = DragValue::new(&mut v)
        .range(s.lo..=s.hi)
        .speed(s.step * 0.2)
        .clamp_existing_to_range(false) // drawing a number outside its range must not write one
        .update_while_editing(false)
        .custom_formatter(|n, _| tenth(n));
    let res = inner.add_sized(text.size(), if s.unit == Unit::Pct { shown.suffix("\u{a0}%") } else { shown });
    res.widget_info(|| {
        let mut info = WidgetInfo::drag_value(true, v);
        info.label = Some(s.label.into());
        info
    });
    let kept = typed(ui, &res);
    let focus = ui.memory(|m| m.has_focus(res.id));
    let (fill, edge) = match (focus, res.hovered()) {
        (true, _) => (SURFACE, ACCENT),
        (_, true) => (RAISED, HOT),
        _ => (RAISED, LINE),
    };
    let round = CornerRadius::same(CONTROL_CORNER);
    ui.painter().set(
        frame,
        Shape::Rect(egui::epaint::RectShape::new(rect, round, fill, Stroke::new(1.0, edge), StrokeKind::Inside)),
    );
    let divide = Stroke::new(1.0, edge.gamma_multiply(0.6));
    ui.painter().vline(rect.right() - ARROWS, rect.y_range().shrink(3.0), divide);
    let by = arrows(ui, rect, s);
    if by != 0.0 {
        write(b, s, s.value + by * s.step);
    }
    dragging(ui, b, s, &res, key, v);
    if kept && !res.dragged() && !res.drag_stopped() {
        write(b, s, v);
    }
}

/// The field draws its own frame: egui's boxes in it have none
fn plain(ui: &mut Ui) {
    let vis = ui.visuals_mut();
    for w in [&mut vis.widgets.inactive, &mut vis.widgets.hovered, &mut vis.widgets.active] {
        w.bg_fill = Color32::TRANSPARENT;
        w.weak_bg_fill = Color32::TRANSPARENT;
        w.bg_stroke = Stroke::NONE;
    }
    ui.spacing_mut().interact_size = vec2(0.0, CONTROL_HIGH);
}

/// The two arrows at the right end of the field: 1.0 when up was pressed, -1.0 for down, else 0.0
fn arrows(ui: &mut Ui, field: Rect, s: &Spec) -> f64 {
    let up = Rect::from_min_max(field.right_top() - vec2(ARROWS, 0.0), field.right_center());
    let down = Rect::from_min_max(field.right_center() - vec2(ARROWS, 0.0), field.right_bottom());
    let mut by = 0.0;
    for (r, icon, way, name) in [(up, Icon::Up, 1.0, "up"), (down, Icon::Down, -1.0, "down")] {
        let res = ui.interact(r, ui.scope_id().with((s.key, name)), Sense::click());
        res.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{} {name}", s.label)));
        if res.hovered() {
            ui.painter().rect_filled(r.shrink(1.0), CornerRadius::same(2), Color32::from_white_alpha(18));
        }
        icon.image(10.0, TEXT2).paint_at(ui, Rect::from_center_size(r.center(), vec2(10.0, 10.0)));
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
