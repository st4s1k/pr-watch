use crate::icons::Icon;
use crate::theme::{Tone, ACCENT, CONTROL_HIGH, ICON_BOX, LINE, SMALL, TEXT3};
use crate::wheel::Wheel;
use crate::Board;
use eframe::egui::accesskit::Role;
use eframe::egui::{
    self, scroll_area::ScrollSource, vec2, CursorIcon, FontId, Id, Label, Rect, RichText,
    ScrollArea, Sense, Stroke, Ui, WidgetInfo,
};
pub use prw_ui::parts::{
    code_job, cut, fact, facts, fill, grid, grid_least, pill, pill_within, quiet, row, Fact,
};

pub const LOG_ROWS: usize = 20;
const LOG_DEFAULT: f32 = 20.0 * CONTROL_HIGH;
const LOG_LEAST: f32 = 96.0;
const LOG_ROOM: f32 = 120.0;
const GRIP: f32 = 6.0;

#[derive(Clone, Debug)]
pub struct Drawn {
    pub key: String,
    pub frame: Rect,
    pub content: Rect,
}

fn record_id() -> Id {
    Id::unique("board-window-drawn")
}

pub fn start(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(record_id(), Vec::<Drawn>::new()));
    crate::pin::start(ctx);
}

pub fn drawn(ctx: &egui::Context) -> Vec<Drawn> {
    ctx.data(|d| d.get_temp::<Vec<Drawn>>(record_id()))
        .unwrap_or_default()
}

pub fn record(ui: &Ui, key: &str, frame: Rect, content: Rect) {
    let d = Drawn {
        key: key.into(),
        frame,
        content,
    };
    ui.ctx()
        .data_mut(|m| m.get_temp_mut_or_default::<Vec<Drawn>>(record_id()).push(d));
}

pub fn callout(ui: &mut Ui, tone: Tone, icon: Icon, title: &str, detail: &str) {
    prw_ui::parts::callout(ui, tone, icon.image(ICON_BOX, tone.colour()), title, detail);
}

pub(crate) fn grip(ui: &mut Ui, label: &str) -> f32 {
    let (strip, drag) = ui.allocate_exact_size(vec2(ui.available_width(), GRIP), Sense::drag());
    drag.widget_info(|| WidgetInfo::labeled(Role::Splitter, true, label));
    let active = drag.hovered() || drag.dragged();
    if active {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeRow);
    }
    let colour = if active { ACCENT } else { LINE };
    ui.painter()
        .hline(strip.x_range(), strip.center().y, Stroke::new(1.0, colour));
    drag.drag_delta().y
}

pub fn log_box(ui: &mut Ui, b: &mut Board, key: &str, lines: &[String], stick: bool) {
    if lines.is_empty() {
        return;
    }
    let window = ui.ctx().content_rect().height();
    let most = (window - LOG_ROOM).max(LOG_LEAST);
    let high = b
        .log_high
        .get(key)
        .copied()
        .unwrap_or(LOG_DEFAULT)
        .clamp(LOG_LEAST, most);
    let selected = b.selected.as_deref() == Some(key);
    let source = ScrollSource {
        mouse_wheel: selected,
        ..ScrollSource::default()
    };
    let font = FontId::monospace(SMALL);
    let row_height = ui.fonts_mut(|f| f.row_height(&font));
    let area = ScrollArea::both()
        .id_salt(key)
        .scroll_source(source)
        .max_height(high)
        .min_scrolled_height(high)
        .stick_to_bottom(stick)
        .auto_shrink([false, true])
        .show_rows(ui, row_height, lines.len(), |ui, range| {
            for words in &lines[range] {
                let text = RichText::new(words).font(font.clone()).color(TEXT3);
                ui.add(Label::new(text).extend().selectable(true));
            }
        });
    if Wheel::select(ui, b, key, area.inner_rect) {
        Wheel::keep(ui, area.inner_rect);
    }
    let moved = grip(ui, &format!("{key} height"));
    if moved != 0.0 {
        b.log_high
            .insert(key.into(), (high + moved).clamp(LOG_LEAST, most));
    }
}
