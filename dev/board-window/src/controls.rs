// The board's controls, one look per kind (the maintainer, 2026-10-29: "try to be consistent"), each egui's own:
// an action (egui's button with its icon and words), a quiet icon button (no frame until the pointer is on it), a
// switch for on and off, a number field (egui's DragValue with arrows inside: Spec::control in gatebox.rs), a dropdown for one of
// several, flat like text with a chevron until the pointer is on it (never a row of choices, except the gate's day:
// Spec::control in gatebox.rs; DECISIONS, "No pill rows"), a link.
// Every card draws its controls with these; one that changes something gives its `prw-dev run` command (run.rs), which
// runs on a press (Board::press); a command of no words is a press that only changes what the board shows.
use crate::icons::Icon;
use crate::run::Cmd;
use crate::tips::Tips;
use crate::theme::{regular, ACCENT, BODY, CONTROL_HIGH, LINE, RAISED, RED, SMALL, SURFACE, TEXT, TEXT2, TEXT3};
use crate::Board;
use eframe::egui::{
    self, accesskit::Role, pos2, vec2, Color32, Rect, Response, RichText, Sense, Stroke, Ui,
    WidgetInfo,
};

const ICON: f32 = 16.0;
const QUIET: f32 = CONTROL_HIGH; // a quiet icon button is as wide as it is tall: its 16 pt icon in a 22 pt square

/// How an action looks: most are plain; Stop says what it does in red
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Plain,
    Danger,
}

/// An action's button: its icon before its words, red for Danger; its hover text from `tips.rs`, when its words do not
/// say all it does
pub(crate) fn action_button(ui: &mut Ui, icon: Icon, words: &str, owner: &str, kind: Kind) -> Response {
    let res = plain_button(ui, icon, words, kind);
    match Tips::tip(words, owner) {
        "" => res,
        tip => res.on_hover_text(tip),
    }
}

/// The same with no hover text of its own: for a button whose words are made on the spot (the stuck button)
pub(crate) fn plain_button(ui: &mut Ui, icon: Icon, words: &str, kind: Kind) -> Response {
    ui.add(button_face(icon, words, kind))
}

/// An action's button as drawn, not yet added: for one that may be greyed
pub(crate) fn button_face(icon: Icon, words: &str, kind: Kind) -> egui::Button<'static> {
    let colour = match kind {
        Kind::Plain => TEXT,
        Kind::Danger => RED,
    };
    egui::Button::image_and_text(icon.image(ICON, colour), RichText::new(words).color(colour))
        .image_tint_follows_text_color(true)
}

/// An action: egui's button, its icon before its words; the press recorded as "<words> <owner>" and `cmd` run; true
/// when pressed
pub fn action(
    ui: &mut Ui,
    b: &mut Board,
    icon: Icon,
    words: &str,
    owner: &str,
    kind: Kind,
    cmd: Cmd,
) -> bool {
    let what = format!("{words} {owner}");
    let busy = b.busy(ui.ctx(), what.trim_end());
    let pressed = ui.add_enabled_ui(!busy, |ui| action_button(ui, icon, words, owner, kind)).inner.clicked();
    if pressed {
        b.press(what.trim_end(), cmd);
    }
    pressed
}

/// An action that asks how first: a menu under its button, one entry per way (its words and its command); a pick is
/// recorded as "<entry>" and its command run (the maintainer, 2026-10-07: Stop asks "Stop now" or "After the current
/// items")
pub fn menu_action(
    ui: &mut Ui,
    b: &mut Board,
    icon: Icon,
    words: &str,
    kind: Kind,
    ways: Vec<(&str, Cmd)>,
) {
    if let Some((way, cmd)) = pick_way(ui, icon, words, kind, ways) {
        b.press(way, cmd);
    }
}

/// The same menu, giving the way picked (its words and command) for a caller that does not run it at once
pub fn pick_way(
    ui: &mut Ui,
    icon: Icon,
    words: &str,
    kind: Kind,
    ways: Vec<(&str, Cmd)>,
) -> Option<(String, Cmd)> {
    let res = action_button(ui, icon, words, "", kind);
    egui::Popup::menu(&res)
        .show(|ui| {
            ways.iter()
                .find(|(way, _)| ui.button(*way).clicked())
                .map(|(way, cmd)| (way.to_string(), cmd.clone()))
        })
        .and_then(|r| r.inner)
}

/// A row's action that shows while the pointer is on the row: no frame until the pointer is on it
pub fn row_action(
    ui: &mut Ui,
    b: &mut Board,
    icon: Icon,
    words: &str,
    owner: &str,
    cmd: Cmd,
) -> bool {
    let button =
        egui::Button::image_and_text(icon.image(ICON, TEXT2), RichText::new(words).color(TEXT2))
            .image_tint_follows_text_color(true)
            .frame_when_inactive(false);
    let what = format!("{words} {owner}");
    let busy = b.busy(ui.ctx(), what.trim_end()); // greyed while its command runs (hold.rs)
    let mut res = ui.add_enabled(!busy, button);
    match Tips::tip(words, "") {
        "" => {}
        tip => res = res.on_hover_text(tip),
    }
    crate::rowmenu::RowMenu::own_tip(&res); // the row's tip stays away while this has its own text
    let pressed = res.clicked();
    if pressed {
        b.press(what.trim_end(), cmd);
    }
    pressed
}

/// A step to the day before or after: the icon set's chevron on the side it goes, the day's name beside it, framed
/// only under the pointer. It changes only what the card shows: no press is recorded
pub fn walk(ui: &mut Ui, icon: Icon, words: &str, before: bool) -> bool {
    let (image, text) = (icon.image(ICON, TEXT2), RichText::new(words).color(TEXT2));
    let button = if before {
        egui::Button::new((image, text))
    } else {
        egui::Button::new((text, image))
    };
    ui.add(
        button
            .image_tint_follows_text_color(true)
            .frame_when_inactive(false),
    )
    .clicked()
}

/// A square button with only an icon, framed only under the pointer; `name` for its tooltip, screen readers and
/// tests; the press recorded as "<name> <owner>" and `cmd` run
pub fn quiet(
    ui: &mut Ui,
    b: &mut Board,
    icon: Icon,
    name: &str,
    owner: &str,
    enabled: bool,
    cmd: Cmd,
) -> bool {
    quiet_why(ui, b, icon, name, owner, (!enabled).then_some(""), cmd)
}

/// The same, greyed with `why` on hover while it cannot act: a Session while no session runs
pub fn quiet_why(
    ui: &mut Ui,
    b: &mut Board,
    icon: Icon,
    name: &str,
    owner: &str,
    why: Option<&str>,
    cmd: Cmd,
) -> bool {
    quiet_tip(ui, b, icon, name, owner, name, why, cmd)
}

/// The same, its hover while it acts `tip` (its name by default): a Run now says what it starts
#[allow(clippy::too_many_arguments)]
pub fn quiet_tip(
    ui: &mut Ui,
    b: &mut Board,
    icon: Icon,
    name: &str,
    owner: &str,
    tip: &str,
    why: Option<&str>,
    cmd: Cmd,
) -> bool {
    let enabled = why.is_none() && !b.busy(ui.ctx(), format!("{name} {owner}").trim());
    let button = egui::Button::image(icon.image(ICON, TEXT2))
        .image_tint_follows_text_color(true)
        .frame_when_inactive(false)
        .min_size(vec2(QUIET, QUIET));
    // the padding a button with words has would make it 30 wide
    let pad = vec2((QUIET - ICON) / 2.0, (QUIET - ICON) / 2.0);
    let mut res = ui
        .scope(|ui| {
            ui.spacing_mut().button_padding = pad;
            ui.add_enabled(enabled, button)
        })
        .inner
        .on_hover_text(tip);
    if let Some(why) = why.filter(|w| !w.is_empty()) {
        res = res.on_disabled_hover_text(why);
    }
    res.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, name));
    let pressed = res.clicked();
    if pressed {
        b.press(format!("{name} {owner}").trim(), cmd);
    }
    pressed
}

/// An on/off switch, from egui_demo_lib's demo/toggle_switch.rs (`toggle_ui`, MIT or Apache-2.0, as egui): the
/// accent when on, the raised surface when off, its knob sliding
pub fn switch(ui: &mut Ui, on: &mut bool, name: &str, hover: &str) -> Response {
    let size = vec2(28.0, 16.0);
    let (rect, mut res) = ui.allocate_exact_size(size, Sense::click());
    if res.clicked() {
        *on = !*on;
        res.mark_changed();
    }
    res.widget_info(|| WidgetInfo::selected(Role::Switch, ui.is_enabled(), *on, name));
    if ui.is_rect_visible(rect) {
        let how_on = ui.ctx().animate_bool_responsive(res.id, *on);
        let track = lerp_colour(RAISED, ACCENT, how_on);
        let edge = if res.hovered() {
            TEXT3
        } else {
            Color32::TRANSPARENT
        };
        let radius = 0.5 * rect.height();
        let p = ui.painter();
        p.rect(rect, radius, track, (1.0, edge), egui::StrokeKind::Inside);
        let x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), how_on);
        let knob = lerp_colour(TEXT2, Color32::WHITE, how_on);
        p.circle_filled(pos2(x, rect.center().y), radius - 2.0, knob);
    }
    res.on_hover_text(hover)
}

fn lerp_colour(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// egui's checkbox with its box visible: a 1 px `LINE` edge on the `SURFACE`, at rest and under the pointer. The theme's
/// widgets have no edge and a `RAISED` fill, which blends into a popup (the maintainer, 2026-11-20: "auto update
/// checkbox is not visible, has no frame or background"); only this box is changed, buttons stay flat
pub fn checkbox(ui: &mut Ui, on: &mut bool, words: &str) -> Response {
    ui.scope(|ui| {
        let w = &mut ui.style_mut().visuals.widgets;
        for state in [&mut w.inactive, &mut w.hovered, &mut w.active] {
            state.bg_fill = SURFACE;
            state.bg_stroke = Stroke::new(1.0, LINE);
        }
        ui.checkbox(on, words)
    })
    .inner
}

/// A switch kept in the board's switches under its name, `read` at first; each flip recorded ("workflows bugs: on")
/// and its command, from the new state, run
pub fn flip(ui: &mut Ui, b: &mut Board, name: &str, read: bool, cmd: impl Fn(bool) -> Cmd) {
    let mut on = b.switches.get(name).copied().unwrap_or(read);
    if switch(ui, &mut on, name, Tips::switch_tip(name)).changed() {
        b.press(format!("{name}: {}", if on { "on" } else { "off" }), cmd(on));
    }
    b.switches.insert(name.to_string(), on);
}

/// A dropdown's face does not look like a button (the maintainer, 2026-10-30: "I wish those dropdowns didn't look like
/// buttons"): at rest no fill and no border, only its value and a chevron in the text colour; under the pointer, and
/// while its list is open, the faint fill a table row takes under the pointer (`widgets.hovered.bg_fill`), radius 3,
/// still no border. A button's fill is its `weak_bg_fill`. Only the list's own style is untouched: a menu is drawn in
/// the window's, not in this Ui's
fn flat(style: &mut egui::Style) {
    let w = &mut style.visuals.widgets;
    let lit = w.hovered.bg_fill;
    w.inactive.weak_bg_fill = Color32::TRANSPARENT;
    w.inactive.bg_stroke = Stroke::NONE;
    for state in [&mut w.hovered, &mut w.active, &mut w.open] {
        state.weak_bg_fill = lit;
        state.bg_stroke = Stroke::NONE;
    }
}

/// One of several: egui's ComboBox, `shown` on its face and as its value, `name` for screen readers and tests, its mark
/// the icons' own chevron (down, up while open) in place of egui's filled triangle. A row says what its option does
/// in the dim colour when `notes` has one for it (the row's name stays the option's; the note is its description).
/// Gives the option picked
pub fn dropdown<S: AsRef<str>>(
    ui: &mut Ui,
    name: &str,
    shown: &str,
    options: &[S],
    notes: &[String],
) -> Option<String> {
    face(ui, name, shown, options, notes, None, &Barred::default())
}

/// The options of a dropdown that cannot be picked, and the dim note after each one's name ("never for a review")
#[derive(Default)]
pub struct Barred<'a> {
    pub options: &'a [String],
    pub note: &'a str,
}

/// The dropdown, with a hover text on its face when `hover` has one: kept to 360 pt, which takes the longest of them in two
/// lines (the Source's, with a date) and leaves no word or two alone on a line of By size's; the `barred` options are drawn
/// greyed and cannot be picked
fn face<S: AsRef<str>>(
    ui: &mut Ui,
    name: &str,
    shown: &str,
    options: &[S],
    notes: &[String],
    hover: Option<&str>,
    barred: &Barred,
) -> Option<String> {
    let mut picked = None;
    // a face keeps its natural width (its text and chevron) under `face_id`, as (words, width), and is drawn at the
    // column's width (`sized`) only once that is known: a widened face never measures its own widening
    let min = ui.ctx().data(|d| d.get_temp::<f32>(min_id())).unwrap_or(0.0);
    let known = ui.ctx().data(|d| d.get_temp::<(String, f32)>(face_id(name))).is_some_and(|(w, _)| w == shown);
    let width = if known { min } else { 0.0 };
    let before = ui.style().clone(); // flat for this face alone: whatever is drawn after it keeps the window's style
    flat(ui.style_mut());
    let res = egui::ComboBox::from_id_salt(name)
        .selected_text(RichText::new(shown).color(ui.visuals().override_text_color.unwrap_or(TEXT))) // red when the value is not known
        .icon(|ui, rect, _, open| {
            let icon = if open { Icon::Up } else { Icon::Down };
            icon.image(12.0, TEXT)
                .paint_at(ui, Rect::from_center_size(rect.center(), vec2(12.0, 12.0)));
        })
        .width(width)
        .wrap_mode(egui::TextWrapMode::Extend) // a face never parts its words ("Sonnet 5.5" broke in two)
        .show_ui(ui, |ui| {
            ui.set_min_width(120.0);
            for (i, o) in options.iter().enumerate() {
                if row(ui, o.as_ref(), o.as_ref() == shown, notes.get(i), barred) {
                    picked = Some(o.as_ref().to_string());
                }
            }
        });
    ui.set_style(before);
    // measured again when its words are new: the next frame draws it at its column's width
    if !known {
        let natural = res.response.rect.width();
        ui.ctx().data_mut(|d| d.insert_temp(face_id(name), (shown.to_string(), natural)));
        ui.ctx().request_repaint();
    }
    res.response.widget_info(|| {
        let mut info = WidgetInfo::labeled(Role::ComboBox, true, name);
        info.current_text_value = Some(shown.to_string());
        info
    });
    if let Some(words) = hover {
        ui.ctx().accesskit_node_builder(res.response.id, |node| node.set_description(words));
        let _ = res.response.on_hover_ui(|ui| {
            ui.set_max_width(360.0);
            ui.label(words);
        });
    }
    picked
}

/// A menu row: the option's name, then its note; a press anywhere on it picks it. A barred option is greyed, with the barred
/// note in the dim colour, and gives no press
fn row(ui: &mut Ui, name: &str, selected: bool, note: Option<&String>, barred: &Barred) -> bool {
    if barred.options.iter().any(|o| o == name) {
        let words = (RichText::new(name).color(TEXT3), RichText::new(format!(" {}", barred.note)).font(regular(SMALL)).color(TEXT3));
        ui.add_enabled(false, egui::Button::selectable(selected, words));
        return false;
    }
    let Some(note) = note else {
        return ui.selectable_label(selected, name).clicked();
    };
    let words = (
        RichText::new(name).color(TEXT),
        RichText::new(note).font(regular(SMALL)).color(TEXT3),
    );
    let res = ui.add(egui::Button::selectable(selected, words));
    res.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, name));
    ui.ctx().accesskit_node_builder(res.id, |node| node.set_description(note.as_str()));
    res.clicked()
}

fn face_id(name: &str) -> egui::Id {
    egui::Id::unique(("board-window-face", name))
}

/// How wide the dropdown `name` is by its words and chevron alone (not as widened), None before it was drawn
pub fn face_width(ctx: &egui::Context, name: &str) -> Option<f32> {
    ctx.data(|d| d.get_temp::<(String, f32)>(face_id(name))).map(|(_, w)| w)
}

/// The widest natural face of the dropdowns `names`, None until every one has been drawn once
pub fn widest_face(ctx: &egui::Context, names: impl IntoIterator<Item = String>) -> Option<f32> {
    names.into_iter().try_fold(0.0f32, |most, name| Some(most.max(face_width(ctx, &name)?)))
}

fn min_id() -> egui::Id {
    egui::Id::unique("board-window-face-min")
}

/// The dropdowns drawn in `add` are `wide` points wide at least (a column's one width): text at the left, the chevron at
/// the right edge (egui's ComboBox `.width`)
pub fn sized<R>(ui: &mut Ui, wide: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.ctx().data_mut(|d| d.insert_temp(min_id(), wide));
    let r = add(ui);
    ui.ctx().data_mut(|d| d.insert_temp(min_id(), 0.0f32));
    r
}

/// A dropdown that keeps and records its pick, and runs its command (from the option picked); `read` on its face until
/// then; `notes` are its rows' notes; `hover` is what its face says under the pointer
#[allow(clippy::too_many_arguments)]
pub fn pick<S: AsRef<str>>(
    ui: &mut Ui,
    b: &mut Board,
    id: &str,
    read: &str,
    options: &[S],
    notes: &[String],
    hover: Option<&str>,
    cmd: impl Fn(&str) -> Cmd,
) {
    pick_barred(ui, b, id, read, options, notes, hover, &Barred::default(), cmd);
}

/// The same, with options that cannot be picked: drawn greyed with their note
#[allow(clippy::too_many_arguments)]
pub fn pick_barred<S: AsRef<str>>(
    ui: &mut Ui,
    b: &mut Board,
    id: &str,
    read: &str,
    options: &[S],
    notes: &[String],
    hover: Option<&str>,
    barred: &Barred,
    cmd: impl Fn(&str) -> Cmd,
) {
    let shown = b.picks.get(id).cloned().unwrap_or_else(|| read.to_string());
    if let Some(o) = face(ui, id, &shown, options, notes, hover, barred) {
        b.press(format!("{id}: {o}"), cmd(&o));
        b.picks.insert(id.to_string(), o);
    }
}

/// A link that opens a page in the browser
pub fn web_link(ui: &mut Ui, words: &str, url: &str) {
    if ui
        .link(RichText::new(words).font(crate::theme::regular(BODY)))
        .clicked()
    {
        ui.ctx().open_url(egui::OpenUrl::new_tab(url));
    }
}

/// A small status dot: filled for on or done, a ring for off or waiting
pub fn dot(ui: &mut Ui, colour: Color32, filled: bool) {
    let (r, _) = ui.allocate_exact_size(vec2(8.0, 10.0), Sense::hover());
    if filled {
        ui.painter().circle_filled(r.center(), 3.0, colour);
    } else {
        ui.painter().circle_stroke(r.center(), 2.5, (1.2, colour));
    }
}
