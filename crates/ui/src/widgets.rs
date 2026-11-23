// The small parts every pane shares: a fold arrow, a row's dot, the switch, the chips and buttons. Each is painted by
// hand because egui has no widget with that look; each takes its colours and sizes from theme.rs.
use crate::controls;
use crate::icons::Icon;
use crate::theme::{self, Palette, Tone};
use egui::{
    self,
    text::{LayoutJob, TextFormat},
    Align2, Color32, Pos2, Rect, Response, Role, Sense, Shape, Stroke, Ui, WidgetInfo,
};

/// The dot at the start of a row
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Ring(Tone), // a filled dot in a ring: it needs you, or it runs
    Diamond,    // the author must fix something
    Hollow,     // nothing to do
}

/// A fold arrow centred on `c`: down when open, right when closed
pub fn caret(ui: &Ui, c: Pos2, open: bool) {
    let t = theme::tokens(ui.ctx());
    let pts = if open {
        [
            c + egui::vec2(-3.5, -1.5),
            c + egui::vec2(0.0, 2.0),
            c + egui::vec2(3.5, -1.5),
        ]
    } else {
        [
            c + egui::vec2(-1.5, -3.5),
            c + egui::vec2(2.0, 0.0),
            c + egui::vec2(-1.5, 3.5),
        ]
    };
    ui.painter()
        .add(Shape::line(pts.to_vec(), Stroke::new(1.4, t.muted)));
}

/// A row's dot, centred on `c`
pub fn mark(ui: &Ui, c: Pos2, mark: Mark) {
    let t = theme::tokens(ui.ctx());
    let p = ui.painter();
    match mark {
        Mark::Ring(tone) => {
            let colour = tone.colour(t);
            p.circle_filled(c, 6.5, colour.gamma_multiply(0.28));
            p.circle_filled(c, 4.0, colour);
        }
        Mark::Diamond => {
            let r = 4.8;
            let pts = vec![
                c + egui::vec2(0.0, -r),
                c + egui::vec2(r, 0.0),
                c + egui::vec2(0.0, r),
                c + egui::vec2(-r, 0.0),
            ];
            p.add(Shape::convex_polygon(pts, t.red, Stroke::NONE));
        }
        Mark::Hollow => {
            p.circle_stroke(c, 3.8, Stroke::new(1.3, t.muted));
        }
    }
}

/// A small filled dot, as the status bar's
pub fn dot(ui: &Ui, c: Pos2, colour: Color32) {
    ui.painter().circle_filled(c, 3.5, colour);
}

/// The fill and the ink of a count in a box: red for an error, the raised fill and muted ink for a plain count, an amber
/// wash for the rest
fn badge_colours(t: &Palette, tone: Tone) -> (Color32, Color32) {
    match tone {
        Tone::Red => (t.red, t.chrome),
        Tone::Muted => (t.raised, t.muted),
        Tone::Plain | Tone::Blue | Tone::Amber | Tone::Green => {
            (t.amber.gamma_multiply(0.22), t.amber)
        }
    }
}

/// A count in a small box ("2" by All repos, the badge on the icon bar): red for an error, muted for a plain count, amber
/// for the rest
pub fn badge(ui: &Ui, rect: Rect, text: &str, tone: Tone) {
    let t = theme::tokens(ui.ctx());
    let (fill, ink) = badge_colours(t, tone);
    ui.painter().rect_filled(rect, theme::corner(), fill);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        theme::semibold(theme::BADGE_TEXT),
        ink,
    );
}

/// A tab's title with an amber count after it: `title` in the colour the tab gives it, a space, then `count` in the
/// amber badge's ink on its wash (a text background, so its corners are square)
pub fn badge_job(t: &Palette, title: &str, count: &str) -> LayoutJob {
    let (fill, ink) = badge_colours(t, Tone::Amber);
    let plain = TextFormat::simple(theme::regular(theme::BODY), theme::INHERITED);
    let mut job = LayoutJob::default();
    job.append(title, 0.0, plain.clone());
    job.append(" ", 0.0, plain);
    let badge = TextFormat {
        font_id: theme::semibold(theme::BADGE_TEXT),
        color: ink,
        background: fill,
        expand_bg: theme::BADGE_PAD,
        ..Default::default()
    };
    job.append(count, 0.0, badge);
    job
}

/// The on/off switch: a track and a knob. `label` is its accessible name.
pub fn switch(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    let t = theme::tokens(ui.ctx());
    let enabled = ui.is_enabled();
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, mut response) = ui.allocate_exact_size(egui::vec2(28.0, 16.0), sense);
    if enabled && response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let on_now = *on;
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, enabled, on_now, label));
    let slide = ui.ctx().animate_bool_with_time(response.id, on_now, 0.1);
    let track = if enabled {
        t.raised.lerp_to_gamma(t.green, slide)
    } else {
        t.raised.gamma_multiply(0.55)
    };
    let knob = if enabled { t.knob } else { t.dim };
    ui.painter().rect_filled(rect, 8.0, track);
    let knob_x = egui::lerp(rect.left() + 8.0..=rect.right() - 8.0, slide);
    ui.painter()
        .circle_filled(Pos2::new(knob_x, rect.center().y), 6.0, knob);
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

/// A button that is only an icon, 28 x 24, lit while `on` or under the pointer. `name` is its tooltip and its name.
pub fn icon_button(ui: &mut Ui, icon: Icon, name: &str, on: bool) -> Response {
    icon_button_tip(ui, icon, name, name, on)
}

/// `icon_button` whose tooltip says more than its name: why it is greyed, or what it does.
pub fn icon_button_tip(ui: &mut Ui, icon: Icon, name: &str, tip: &str, on: bool) -> Response {
    let t = theme::tokens(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(theme::ICON_BUTTON, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), name));
    let hovered = response.hovered() || theme::forced_hover(ui.ctx());
    if on || hovered {
        ui.painter()
            .rect_filled(rect, theme::corner(), if on { t.raised } else { t.hover });
    }
    let colour = if on { t.text } else { t.muted };
    icon.paint(
        ui,
        Rect::from_center_size(rect.center(), egui::Vec2::splat(theme::ICON)),
        colour,
    );
    response.on_hover_text(tip)
}

/// A pill-shaped chip in `rect`, as the "Stages" chip: blue words on a blue wash
pub fn chip(ui: &mut Ui, rect: Rect, text: &str) -> Response {
    let t = theme::tokens(ui.ctx());
    // its own id: the next widget of this Ui must not get the same one (a row's next row clashed with its chip)
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), text));
    let hovered = response.hovered() || theme::forced_hover(ui.ctx());
    let fill = if hovered { t.blue_edge } else { t.blue_wash };
    ui.painter().rect(
        rect,
        theme::corner(),
        fill,
        Stroke::new(1.0, t.blue_edge),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        theme::regular(12.0),
        t.blue,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The one filled box of a view: green with dark words, as Start and Resume are on a ticket's row. It is as wide as its
/// words, lit under the pointer, and grey when disabled. Lesser actions are `link`s.
pub fn main_button(ui: &mut Ui, words: &str) -> Response {
    let t = theme::tokens(ui.ctx());
    let enabled = ui.is_enabled();
    let ink = if enabled { t.on_green } else { t.dim };
    let galley = ui
        .painter()
        .layout_no_wrap(words.to_owned(), theme::semibold(theme::BODY), ink);
    let size = egui::vec2(
        galley.size().x + theme::SMALL_GAP * 2.0,
        theme::CONTROL_HIGH - theme::TIGHT_GAP * 2.0,
    );
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, words));
    let hovered = enabled && (response.hovered() || theme::forced_hover(ui.ctx()));
    let fill = match (enabled, hovered) {
        (false, _) => t.raised.gamma_multiply(0.55),
        (true, true) => t.green.lerp_to_gamma(t.text, 0.2),
        (true, false) => t.green,
    };
    ui.painter().rect_filled(rect, theme::corner(), fill);
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect,
            theme::corner(),
            Stroke::new(theme::KIT_STROKE, t.text),
            egui::StrokeKind::Inside,
        );
    }
    let at = rect.center() - galley.size() / 2.0;
    ui.painter().galley(at, galley, ink);
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

/// Blue words that act: "Skip", "Open on GitHub" (with the arrow out when `external`)
pub fn link(ui: &mut Ui, text: &str, external: bool) -> Response {
    words(ui, text, external, Tone::Blue)
}

/// Red words that end something: "Stop". The same words as `link`, in red; the caller asks before it acts.
pub fn stop_link(ui: &mut Ui, text: &str) -> Response {
    words(ui, text, false, Tone::Red)
}

/// The words of `link` and `stop_link`: `tone` at rest, the text colour under the pointer, dim when disabled.
fn words(ui: &mut Ui, text: &str, external: bool, tone: Tone) -> Response {
    let t = theme::tokens(ui.ctx());
    let enabled = ui.is_enabled();
    let font = theme::regular(theme::BODY);
    let base = if enabled { tone.colour(t) } else { t.dim };
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font.clone(), base);
    let icon_w = if external { 17.0 } else { 0.0 };
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(galley.size().x + icon_w, theme::ROW), sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Link, enabled, text));
    let hovered = enabled && (response.hovered() || theme::forced_hover(ui.ctx()));
    let colour = if hovered { t.text } else { base };
    let galley = if hovered {
        ui.painter().layout_no_wrap(text.to_owned(), font, colour)
    } else {
        galley
    };
    ui.painter().galley(
        Pos2::new(rect.left(), rect.center().y - galley.size().y / 2.0),
        galley,
        colour,
    );
    if external {
        let icon = Rect::from_center_size(
            Pos2::new(rect.right() - 6.0, rect.center().y - 1.0),
            egui::Vec2::splat(12.0),
        );
        Icon::External.paint(ui, icon, colour);
    }
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

/// A fold header's note: a lead word, amber when it asks something of you, then the rest of the words. A note with no
/// lead word is `FoldNote { rest, ..FoldNote::default() }`.
#[derive(Clone, Copy, Default)]
pub struct FoldNote<'a> {
    pub lead: &'a str,
    pub warm: bool,
    pub rest: &'a str,
}

/// A group's header: arrow, name, count, an optional note and an optional link (its words and address) at the right
/// edge. Clicking it folds; `open` is its state. The count, the note and the link keep their room: a long name is
/// cut with "…" to leave it.
pub fn fold_header(
    ui: &mut Ui,
    title: &str,
    count: &str,
    note: FoldNote,
    link: Option<(&str, &str)>,
    open: &mut bool,
) {
    let t = theme::tokens(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), theme::HEAD_ROW),
        Sense::click(),
    );
    response.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), *open, title));
    if response.clicked() {
        *open = !*open;
    }
    let hovered = response.hovered() || theme::forced_hover(ui.ctx());
    let p = ui.painter();
    p.rect_filled(rect, 0.0, if hovered { t.hover } else { t.head });
    p.hline(rect.x_range(), rect.top(), Stroke::new(1.0, t.edge));
    caret(
        ui,
        Pos2::new(
            rect.left() + theme::PAD + theme::CARET / 2.0,
            rect.center().y,
        ),
        *open,
    );
    let x = rect.left() + theme::PAD + theme::CARET + 2.0;
    let mut right = rect.right() - theme::PAD;
    if let Some((words, url)) = link {
        right -= head_link(ui, rect, words, url) + theme::PAD;
    }
    let meta = head_meta(ui, count, &note, (right - x).max(0.0));
    let name_room = (right - x - meta.size().x - theme::PAD).max(0.0);
    let name = truncated(ui, title, theme::semibold(theme::BODY), t.text, name_room);
    let at = |galley: &std::sync::Arc<egui::Galley>, left: f32| {
        Pos2::new(left, rect.center().y - galley.size().y / 2.0)
    };
    let meta_x = x + name.size().x + theme::PAD;
    ui.painter().galley(at(&name, x), name, t.text);
    ui.painter().galley(at(&meta, meta_x), meta, t.muted);
}

/// The count and the note of a fold header as one line cut at `width`: the count muted, the note's lead warm or
/// faint, the rest faint.
fn head_meta(ui: &Ui, count: &str, note: &FoldNote, width: f32) -> std::sync::Arc<egui::Galley> {
    let t = theme::tokens(ui.ctx());
    let format = |colour| egui::TextFormat::simple(theme::regular(theme::BODY), colour);
    let mut job = egui::text::LayoutJob::default();
    job.append(count, 0.0, format(t.muted));
    if !note.lead.is_empty() {
        let lead = if note.warm { t.amber } else { t.faint };
        job.append(&format!("{} ", note.lead), theme::PAD, format(lead));
    }
    if !note.rest.is_empty() {
        let gap = if note.lead.is_empty() {
            theme::PAD
        } else {
            0.0
        };
        job.append(note.rest, gap, format(t.faint));
    }
    job.wrap.max_width = width;
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    ui.painter().layout_job(job)
}

/// `words` at the right edge of a header, opening `url`; gives the width it takes.
fn head_link(ui: &mut Ui, head: Rect, words: &str, url: &str) -> f32 {
    let t = theme::tokens(ui.ctx());
    let size = ui
        .painter()
        .layout_no_wrap(words.to_owned(), theme::regular(theme::BODY), t.blue)
        .size();
    let at = Pos2::new(
        head.right() - theme::PAD - size.x,
        head.center().y - size.y / 2.0,
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(Rect::from_min_size(at, size))
            .id_salt(("head-link", words, url)),
    );
    child.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
    controls::web_link(&mut child, words, url);
    size.x
}

/// One line of text that ends with "…" at `width` instead of running past it
pub fn truncated(
    ui: &Ui,
    text: &str,
    font: egui::FontId,
    colour: Color32,
    width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::single_section(
        text.to_owned(),
        egui::TextFormat::simple(font, colour),
    );
    job.wrap.max_width = width.max(0.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    ui.painter().layout_job(job)
}

/// Text you can select and copy, cut with "…" at the end of its box
pub fn selectable(text: impl Into<egui::WidgetText>) -> egui::Label {
    egui::Label::new(text).selectable(true).truncate()
}
