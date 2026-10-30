// The board's controls, one look per kind (the maintainer, 2026-10-29: "try to be consistent"), each egui's own:
// an action (egui's button with its icon and words), a quiet icon button (no frame until the pointer is on it), a
// switch for on and off, a number box (egui's DragValue and two step buttons: gatebox.rs), a dropdown for one of
// several (never a row of choices: DECISIONS, "No pill rows"), a link.
// Every card draws its controls with these; one that changes something gives its run-queue.sh command (run.rs), which
// runs on a press (Board::press); a command of no words is a press that only changes what the board shows.
use crate::icons::Icon;
use crate::run::Cmd;
use crate::theme::{regular, ACCENT, BODY, CONTROL_HIGH, RAISED, RED, SMALL, TEXT, TEXT2, TEXT3};
use crate::Board;
use eframe::egui::{
    self, accesskit::Role, pos2, vec2, Color32, Rect, Response, RichText, Sense, Ui, WidgetInfo,
};

const ICON: f32 = 16.0;
const QUIET: f32 = CONTROL_HIGH; // a quiet icon button is as wide as it is tall: its 16 pt icon in a 22 pt square

/// How an action looks: most are plain; Stop says what it does in red
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Plain,
    Danger,
}

/// An action's button: its icon before its words, red for Danger
pub(crate) fn action_button(ui: &mut Ui, icon: Icon, words: &str, kind: Kind) -> Response {
    let colour = match kind {
        Kind::Plain => TEXT,
        Kind::Danger => RED,
    };
    let button =
        egui::Button::image_and_text(icon.image(ICON, colour), RichText::new(words).color(colour))
            .image_tint_follows_text_color(true);
    ui.add(button)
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
    let pressed = action_button(ui, icon, words, kind).clicked();
    if pressed {
        b.press(format!("{words} {owner}").trim_end(), cmd);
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
    let res = action_button(ui, icon, words, kind);
    let picked = egui::Popup::menu(&res)
        .show(|ui| {
            ways.iter()
                .find(|(way, _)| ui.button(*way).clicked())
                .map(|(way, cmd)| (way.to_string(), cmd.clone()))
        })
        .and_then(|r| r.inner);
    if let Some((way, cmd)) = picked {
        b.press(way, cmd);
    }
}

/// A session row's end: Session (opens it in a window of its own), then End, a filled red square that asks first
/// (the maintainer, 2026-10-30: "the end is filled red square and before the end is a session button"). `end` is
/// None for a session that only opens
pub fn session_buttons(
    ui: &mut Ui,
    b: &mut Board,
    name: &str,
    open: Cmd,
    end: Option<(&str, Cmd)>,
) {
    quiet(ui, b, Icon::Session, "Session", name, true, open);
    let Some((way, cmd)) = end else { return };
    let (rect, res) = ui.allocate_exact_size(vec2(QUIET, QUIET), Sense::click());
    let res = res.on_hover_text("End");
    res.widget_info(|| WidgetInfo::labeled(Role::Button, true, "End"));
    if ui.is_rect_visible(rect) {
        if res.hovered() {
            ui.painter().rect_filled(rect, 3.0, RAISED);
        }
        ui.painter().rect_filled(Rect::from_center_size(rect.center(), vec2(ICON - 4.0, ICON - 4.0)), 2.0, RED);
    }
    let picked = egui::Popup::menu(&res)
        .show(|ui| ui.button(way).clicked().then(|| way.to_string()))
        .and_then(|r| r.inner);
    if let Some(way) = picked {
        b.press(way, cmd);
    }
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
    let pressed = ui.add(button).clicked();
    if pressed {
        b.press(format!("{words} {owner}").trim_end(), cmd);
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

/// The same, greyed with `why` on hover while it cannot act: a runner's Session while nothing builds
pub fn quiet_why(
    ui: &mut Ui,
    b: &mut Board,
    icon: Icon,
    name: &str,
    owner: &str,
    why: Option<&str>,
    cmd: Cmd,
) -> bool {
    let enabled = why.is_none();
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
        .on_hover_text(name);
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
pub fn switch(ui: &mut Ui, on: &mut bool, name: &str) -> Response {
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
    res.on_hover_text(name)
}

fn lerp_colour(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// A switch kept in the board's switches under its name, `read` at first; each flip recorded ("workflows bugs: on")
/// and its command, from the new state, run
pub fn flip(ui: &mut Ui, b: &mut Board, name: &str, read: bool, cmd: impl Fn(bool) -> Cmd) {
    let mut on = b.switches.get(name).copied().unwrap_or(read);
    if switch(ui, &mut on, name).changed() {
        b.press(format!("{name}: {}", if on { "on" } else { "off" }), cmd(on));
    }
    b.switches.insert(name.to_string(), on);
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
    let mut picked = None;
    let res = egui::ComboBox::from_id_salt(name)
        .selected_text(RichText::new(shown).color(TEXT))
        .icon(|ui, rect, _, open| {
            let icon = if open { Icon::Up } else { Icon::Down };
            icon.image(12.0, TEXT2)
                .paint_at(ui, Rect::from_center_size(rect.center(), vec2(12.0, 12.0)));
        })
        .width(0.0)
        .wrap_mode(egui::TextWrapMode::Extend) // a face never parts its words ("Sonnet 5.5" broke in two)
        .show_ui(ui, |ui| {
            ui.set_min_width(120.0);
            for (i, o) in options.iter().enumerate() {
                if row(ui, o.as_ref(), o.as_ref() == shown, notes.get(i)) {
                    picked = Some(o.as_ref().to_string());
                }
            }
        });
    // the face's width, kept for whoever must know how wide a row of dropdowns is (settings.rs)
    let width = res.response.rect.width();
    ui.ctx().data_mut(|d| d.insert_temp(face_id(name), width));
    res.response.widget_info(|| {
        let mut info = WidgetInfo::labeled(Role::ComboBox, true, name);
        info.current_text_value = Some(shown.to_string());
        info
    });
    picked
}

/// A menu row: the option's name, then its note; a press anywhere on it picks it
fn row(ui: &mut Ui, name: &str, selected: bool, note: Option<&String>) -> bool {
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

/// How wide the dropdown `name` was drawn last, None before it was drawn
pub fn face_width(ctx: &egui::Context, name: &str) -> Option<f32> {
    ctx.data(|d| d.get_temp::<f32>(face_id(name)))
}

/// A dropdown that keeps and records its pick, and runs its command (from the option picked); `read` on its face until
/// then; `notes` are its rows' notes
pub fn pick<S: AsRef<str>>(
    ui: &mut Ui,
    b: &mut Board,
    id: &str,
    read: &str,
    options: &[S],
    notes: &[String],
    cmd: impl Fn(&str) -> Cmd,
) {
    let shown = b.picks.get(id).cloned().unwrap_or_else(|| read.to_string());
    if shown == "By size" {
        ui.style_mut().spacing.tooltip_width = 300.0;
    }
    if let Some(o) = dropdown(ui, id, &shown, options, notes) {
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
