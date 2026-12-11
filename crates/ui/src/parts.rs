use crate::spin::Spin;
use crate::theme::{self, regular, semibold, Tone, BODY, CONTROL_HIGH, PILL_CORNER, SMALL};
use egui::{
    self,
    accesskit::Role,
    pos2,
    scroll_area::ScrollSource,
    text::{LayoutJob, TextFormat, TextWrapping},
    vec2, Color32, Context, CursorIcon, FontId, Image, Label, Rect, Response, RichText, ScrollArea,
    Sense, Stroke, Ui, WidgetInfo,
};

const SPINNER: f32 = 10.0;
const AIR: f32 = 3.0;
pub const LOG_DEFAULT: f32 = 20.0 * CONTROL_HIGH;
const LOG_LEAST: f32 = 96.0;
const LOG_ROOM: f32 = 120.0;
const GRIP: f32 = 6.0;

#[derive(Clone)]
pub struct Fact {
    pub value: String,
    pub what: String,
    pub tone: Tone,
    pub lit: bool,
}

pub fn fact(value: impl std::fmt::Display, what: impl Into<String>, tone: Tone) -> Fact {
    Fact {
        value: value.to_string(),
        what: what.into(),
        tone,
        lit: false,
    }
}

pub fn text_width(ctx: &Context, words: &str, font: FontId) -> f32 {
    let colour = theme::tokens(ctx).text;
    ctx.fonts_mut(|f| f.layout_no_wrap(words.into(), font, colour).size().x)
}

pub fn facts(ui: &mut Ui, all: &[Fact]) {
    let t = theme::tokens(ui.ctx());
    for (i, f) in all.iter().enumerate() {
        if i > 0 {
            ui.add_space(4.0);
        }
        let zero = f.value == "0";
        let colour = if zero {
            t.faint
        } else if f.tone == Tone::Plain {
            t.text
        } else {
            f.tone.colour(t)
        };
        ui.add(Label::new(RichText::new(&f.value).font(semibold(BODY)).color(colour)).extend());
        if !f.what.is_empty() {
            let what_colour = if zero {
                t.faint
            } else if f.lit {
                colour
            } else {
                t.faint
            };
            cut(ui, &f.what, regular(BODY), what_colour);
        }
    }
}

const PILL_SIDES: f32 = 12.0;
const PILL_PAD_Y: f32 = 4.0;

pub fn pill_width(ctx: &Context, words: &str) -> f32 {
    text_width(ctx, words, semibold(SMALL)) + PILL_SIDES
}

pub fn pill(ui: &mut Ui, words: &str, tone: Tone, busy: bool) -> Response {
    pill_within(ui, words, tone, busy, f32::INFINITY, Sense::hover())
}

pub fn pill_link(ui: &mut Ui, words: &str, tone: Tone, busy: bool) -> Response {
    pill_within(ui, words, tone, busy, f32::INFINITY, Sense::click())
}

pub fn pill_within(
    ui: &mut Ui,
    words: &str,
    tone: Tone,
    busy: bool,
    room: f32,
    sense: Sense,
) -> Response {
    let t = theme::tokens(ui.ctx());
    let colour = tone.colour(t);
    let spin = if busy { SPINNER + 5.0 } else { 0.0 };
    let mut job = LayoutJob::simple_singleline(words.to_string(), semibold(SMALL), colour);
    job.wrap = TextWrapping {
        max_width: (room - spin - PILL_SIDES).max(0.0),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    let galley = ui.painter().layout_job(job);
    let size = vec2(
        galley.size().x + spin + PILL_SIDES,
        galley.size().y + PILL_PAD_Y,
    );
    let (rect, res) = ui.allocate_exact_size(size, sense);
    res.widget_info(|| WidgetInfo::labeled(Role::Label, true, words));
    let wash = if sense.senses_click() && res.hovered() {
        theme::PILL_HOVER_WASH
    } else {
        theme::PILL_WASH
    };
    ui.painter()
        .rect_filled(rect, PILL_CORNER, colour.gamma_multiply(wash));
    if busy {
        let at = Rect::from_center_size(
            pos2(rect.left() + 6.0 + SPINNER / 2.0, rect.center().y),
            vec2(SPINNER, SPINNER),
        );
        Spin::paint(ui, at, colour);
    }
    let at = pos2(
        rect.left() + 6.0 + spin,
        rect.center().y - galley.size().y / 2.0,
    );
    ui.painter().galley(at, galley, colour);
    if sense.senses_click() {
        res.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        res
    }
}

pub fn callout(ui: &mut Ui, tone: Tone, icon: Image<'_>, title: &str, detail: &str) {
    let t = theme::tokens(ui.ctx());
    let colour = tone.colour(t);
    ui.horizontal(|ui| {
        ui.add(icon.tint(colour));
        ui.add(Label::new(RichText::new(title).font(semibold(BODY)).color(colour)).extend());
        if !detail.is_empty() {
            cut(ui, detail, regular(BODY), t.muted);
        }
    });
}

pub fn quiet(ui: &mut Ui, words: impl Into<String>, colour: Color32) {
    cut(ui, &words.into(), regular(BODY), colour);
}

pub fn time_tail(words: &str) -> Option<usize> {
    const DAYS: [&str; 10] = [
        "Mon",
        "Tue",
        "Wed",
        "Thu",
        "Fri",
        "Sat",
        "Sun",
        "today",
        "yesterday",
        "tomorrow",
    ];
    const MONTHS: [&str; 13] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Sept", "Oct", "Nov", "Dec",
    ];
    let mut words_at: Vec<(usize, &str)> = vec![];
    let mut from = 0;
    for w in words.split(' ') {
        if !w.is_empty() {
            words_at.push((from, w));
        }
        from += w.len() + 1;
    }
    let bare = |i: usize| {
        words_at
            .get(i)
            .map_or("", |(_, w)| w.trim_end_matches([')', '.']))
    };
    let is = |i: usize, list: &[&str]| list.contains(&bare(i));
    let is_date = |i: usize| {
        i > 0
            && is(i, &MONTHS)
            && bare(i - 1).len() <= 2
            && bare(i - 1).bytes().all(|c| c.is_ascii_digit())
    };
    let last = words_at.len().checked_sub(1)?;
    let clock = bare(last);
    let b = clock.as_bytes();
    let is_clock =
        b.len() == 5 && b[2] == b':' && [0, 1, 3, 4].iter().all(|&i| b[i].is_ascii_digit());
    let (mut first, before) = match (is_clock, last) {
        (true, 0) => (0, None),
        (true, l) => (l, Some(l - 1)),
        (false, l) if is_date(l) => (l - 1, Some(l - 1)),
        _ => return None,
    };
    if let Some(i) = before {
        if is(i, &DAYS) {
            first = i;
        } else if is_date(i) {
            first = i - 1;
        }
    }
    if first > 0 && is(first - 1, &DAYS) && !is(first, &DAYS) {
        first -= 1;
    }
    Some(words_at[first].0)
}

fn pieces(words: &str) -> Vec<(&str, bool)> {
    let lone = if words.matches('`').count() % 2 == 1 {
        words.rfind('`')
    } else {
        None
    };
    let (paired, rest) = words.split_at(lone.unwrap_or(words.len()));
    let mut out: Vec<_> = paired
        .split('`')
        .enumerate()
        .map(|(i, p)| (p, i % 2 == 1))
        .collect();
    out.push((rest, false));
    out.retain(|(p, _)| !p.is_empty());
    out
}

pub fn code_job(words: &str, font: FontId, colour: Color32, ui: &Ui) -> LayoutJob {
    let mut job = LayoutJob::default();
    let code_format = TextFormat {
        font_id: FontId::monospace(font.size),
        color: colour,
        background: ui.visuals().code_bg_color,
        ..Default::default()
    };
    let plain_format = TextFormat {
        font_id: font,
        color: colour,
        background: Color32::TRANSPARENT,
        ..Default::default()
    };
    for (piece, code) in pieces(words) {
        let format = if code {
            code_format.clone()
        } else {
            plain_format.clone()
        };
        job.append(piece, 0.0, format);
    }
    job
}

fn plain(words: &str) -> String {
    pieces(words).iter().map(|(p, _)| *p).collect()
}

pub fn cut(ui: &mut Ui, words: &str, font: FontId, colour: Color32) -> (Response, bool) {
    let width = |ui: &Ui, w: &str, font: FontId| {
        ui.fonts_mut(|f| f.layout_job(code_job(w, font, colour, ui)).size().x)
    };
    let room = ui.available_width();
    let fits = width(ui, words, font.clone()) <= room;
    let Some(at) = time_tail(words).filter(|_| !fits) else {
        return (
            ui.add(Label::new(code_job(words, font, colour, ui)).truncate()),
            !fits,
        );
    };
    let (head, tail) = words.split_at(at);
    let left = room - width(ui, tail, font.clone()) - AIR;
    if left < 0.0 {
        return (
            ui.add(Label::new(code_job(words, font, colour, ui)).truncate()),
            true,
        );
    }
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    let high = ui.fonts_mut(|f| f.row_height(&font));
    let res = ui
        .allocate_ui_with_layout(vec2(room, high), layout, |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            if left >= text_width(ui.ctx(), "…", font.clone()) {
                let head_job = code_job(head, font.clone(), colour, ui);
                ui.allocate_ui_with_layout(vec2(left, high), layout, |ui| {
                    ui.add(
                        Label::new(head_job)
                            .truncate()
                            .show_tooltip_when_elided(false),
                    )
                });
                ui.add_space(AIR);
            }
            ui.add(Label::new(code_job(tail, font, colour, ui)).extend())
        })
        .response
        .on_hover_text(plain(words));
    (res, true)
}

pub fn grid<R>(ui: &mut Ui, id: &str, columns: usize, rows: impl FnOnce(&mut Ui) -> R) -> R {
    let least = ui.spacing().interact_size.x;
    grid_least(ui, id, columns, least, rows)
}

pub fn grid_least<R>(
    ui: &mut Ui,
    id: &str,
    columns: usize,
    least: f32,
    rows: impl FnOnce(&mut Ui) -> R,
) -> R {
    egui::Grid::new(id)
        .min_col_width(least)
        .num_columns(columns)
        .spacing(vec2(12.0, 0.0))
        .min_row_height(CONTROL_HIGH)
        .show(ui, rows)
        .inner
}

pub fn row(ui: &mut Ui, name: &str, value: impl FnOnce(&mut Ui)) {
    let t = theme::tokens(ui.ctx());
    ui.label(RichText::new(name).color(t.muted));
    ui.horizontal(|ui| {
        fill(ui);
        value(ui);
    });
    ui.end_row();
}

pub fn fill(ui: &mut Ui) {
    ui.set_min_width(ui.available_width());
}

pub fn grip(ui: &mut Ui, label: &str) -> f32 {
    let t = theme::tokens(ui.ctx());
    let (strip, drag) = ui.allocate_exact_size(vec2(ui.available_width(), GRIP), Sense::drag());
    drag.widget_info(|| WidgetInfo::labeled(Role::Splitter, true, label));
    let hovered = drag.hovered() || drag.dragged();
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeRow);
    }
    let colour = if hovered || theme::forced_hover(ui.ctx()) {
        t.blue
    } else {
        t.hair
    };
    ui.painter()
        .hline(strip.x_range(), strip.center().y, Stroke::new(1.0, colour));
    drag.drag_delta().y
}

pub fn log_box(
    ui: &mut Ui,
    key: &str,
    lines: &[String],
    height: &mut f32,
    stick: bool,
    wheel: bool,
) -> Rect {
    if lines.is_empty() {
        return Rect::NOTHING;
    }
    let t = theme::tokens(ui.ctx());
    let window = ui.ctx().content_rect().height();
    let most = (window - LOG_ROOM).max(LOG_LEAST);
    let high = (*height).clamp(LOG_LEAST, most);
    let source = ScrollSource {
        mouse_wheel: wheel,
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
                let text = RichText::new(words).font(font.clone()).color(t.faint);
                ui.add(Label::new(text).extend().selectable(true));
            }
        });
    let moved = grip(ui, &format!("{key} height"));
    if moved != 0.0 {
        *height = (high + moved).clamp(LOG_LEAST, most);
    }
    let shown = area.inner_rect.height().min(area.content_size.y);
    Rect::from_min_size(area.inner_rect.min, vec2(area.inner_rect.width(), shown))
}
