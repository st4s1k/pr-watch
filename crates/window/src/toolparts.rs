use crate::settings::SettingsAsk;
use crate::toolfeed::Said;
use crate::tools::ToolAsk;
use eframe::egui::{
    style::Spacing, AsIdSalt, Context, Id, IdSalt, Key, Modifiers, Response, RichText, ScrollArea,
    Ui,
};
use prw_ui::parts::text_width;
use prw_ui::theme;
use prw_ui::widgets;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

pub use prw_ui::controls::{pick_face, pick_response};

struct PendingToolEdit {
    field: Id,
    saved: String,
    build: Box<dyn FnOnce(String) -> ToolAsk + Send>,
}

#[derive(Default)]
pub struct ToolEdits {
    editing: BTreeMap<String, PendingToolEdit>,
    focused: BTreeSet<String>,
    given_up: Vec<Id>,
}

impl ToolEdits {
    pub fn begin_frame(&mut self) {
        self.focused.clear();
    }

    pub fn cancel(&mut self, key: &str) {
        self.editing.remove(key);
    }

    pub fn give_up(&mut self, keys: &str) {
        let gone = self.editing.extract_if(.., |key, _| key.starts_with(keys));
        self.given_up.extend(gone.map(|(_, edit)| edit.field));
    }

    pub fn leave_given_up(&mut self, ctx: &Context) {
        for field in self.given_up.drain(..) {
            ctx.memory_mut(|memory| memory.surrender_focus(field));
        }
    }

    pub fn finish_frame(
        &mut self,
        drafts: &mut BTreeMap<String, String>,
        asks: &mut Vec<SettingsAsk>,
    ) {
        let left: Vec<String> = self
            .editing
            .keys()
            .filter(|key| !self.focused.contains(*key))
            .cloned()
            .collect();
        for key in left {
            if let Some(ask) = self.flush_one(&key, drafts) {
                asks.push(SettingsAsk::Tool(Box::new(ask)));
            }
        }
    }

    fn flush_one(&mut self, key: &str, drafts: &mut BTreeMap<String, String>) -> Option<ToolAsk> {
        let pending = self.editing.remove(key)?;
        let text = drafts.get(key)?.clone();
        let kept = text.trim().to_string();
        if kept == pending.saved.trim() {
            drafts.remove(key);
            None
        } else {
            drafts.insert(key.to_string(), kept.clone());
            Some((pending.build)(kept))
        }
    }
}

pub fn pick<S: AsRef<str>>(ui: &mut Ui, name: &str, shown: &str, options: &[S]) -> Option<String> {
    pick_response(ui, IdSalt::new(name), name, shown, options).0
}

pub fn pick_fitted<S: AsRef<str>>(
    ui: &mut Ui,
    name: &str,
    shown: &str,
    face: &str,
    options: &[S],
) -> Option<String> {
    let room = ui.available_width() - around_words(ui.spacing());
    let font = theme::regular(theme::BODY);
    let cut = widgets::truncated(ui, face, font, theme::INHERITED, room);
    let fitted = cut.rows.first().map_or_else(String::new, |row| row.text());
    let whole = if cut.elided { face } else { "" };
    whole_on_hover(ui, whole, |ui| pick_face(ui, name, shown, &fitted, options))
}

fn around_words(spacing: &Spacing) -> f32 {
    2.0 * spacing.button_padding.x + spacing.icon_spacing + spacing.icon_width
}

pub fn pick_width<'a>(
    ctx: &Context,
    spacing: &Spacing,
    faces: impl Iterator<Item = &'a str>,
) -> f32 {
    let widest = faces
        .map(|face| text_width(ctx, face, theme::regular(theme::BODY)))
        .fold(theme::NO_GAP, f32::max);
    widest.ceil() + around_words(spacing)
}

pub fn whole_on_hover<R>(ui: &mut Ui, whole: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let drawn = ui.scope(add);
    widgets::tooltip(drawn.response, whole);
    drawn.inner
}

pub fn sideways<R>(
    ui: &mut Ui,
    key: impl AsIdSalt,
    least: f32,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    let width = ui.available_width().max(least);
    ui.scope(|ui| {
        let scroll = &mut ui.spacing_mut().scroll;
        scroll.floating_allocated_width = scroll.bar_width;
        ScrollArea::horizontal()
            .id_salt(key)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.set_width(width);
                add(ui)
            })
            .inner
    })
    .inner
}

pub fn muted(ui: &mut Ui, words: impl Into<String>) {
    let t = theme::tokens(ui.ctx());
    ui.label(RichText::new(words).color(t.muted));
}

pub fn red(ui: &mut Ui, words: impl Into<String>) {
    let t = theme::tokens(ui.ctx());
    ui.label(RichText::new(words).color(t.red));
}

pub fn unread(ui: &mut Ui, failed: Option<&str>) {
    match failed {
        Some(why) => red(ui, why),
        None => muted(ui, "Reading…"),
    }
}

pub fn said(ui: &mut Ui, said: Option<&Said>) {
    let Some(said) = said.filter(|said| !said.words.is_empty()) else {
        return;
    };
    ui.add_space(theme::ROW_GAP);
    if said.ok {
        muted(ui, &said.words);
    } else {
        red(ui, &said.words);
    }
}

pub fn typed(
    ui: &mut Ui,
    drafts: &mut BTreeMap<String, String>,
    edits: &mut ToolEdits,
    fields: [&str; 4],
    width: f32,
    build: impl FnOnce(String) -> ToolAsk + Send + 'static,
) -> Option<ToolAsk> {
    typed_edit(ui, drafts, edits, fields, Some(width), build)
}

pub fn typed_lines(
    ui: &mut Ui,
    drafts: &mut BTreeMap<String, String>,
    edits: &mut ToolEdits,
    fields: [&str; 4],
    build: impl FnOnce(String) -> ToolAsk + Send + 'static,
) -> Option<ToolAsk> {
    typed_edit(ui, drafts, edits, fields, None, build)
}

pub(crate) fn take_escape(ui: &Ui, field: &Response) -> bool {
    field.lost_focus() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
}

fn typed_edit(
    ui: &mut Ui,
    drafts: &mut BTreeMap<String, String>,
    edits: &mut ToolEdits,
    [key, saved, hint, name]: [&str; 4],
    width: Option<f32>,
    build: impl FnOnce(String) -> ToolAsk + Send + 'static,
) -> Option<ToolAsk> {
    use eframe::egui::{accesskit::Role, TextEdit, WidgetInfo};
    let mut text = Cow::Borrowed(drafts.get(key).map_or(saved, String::as_str));
    let edit = match width {
        Some(width) => TextEdit::singleline(&mut text).desired_width(width),
        None => TextEdit::multiline(&mut text)
            .desired_rows(3)
            .desired_width(f32::INFINITY),
    };
    let res = ui.add(edit.hint_text(hint));
    res.widget_info(|| {
        let mut info = WidgetInfo::labeled(Role::TextInput, ui.is_enabled(), name);
        info.current_text_value = Some(text.to_string());
        info
    });
    if take_escape(ui, &res) {
        drafts.remove(key);
        edits.cancel(key);
        return None;
    }
    if res.changed() {
        drafts.insert(key.to_string(), text.into_owned());
    }
    let started = edits.editing.contains_key(key);
    let held = started && !ui.is_enabled();
    if res.has_focus() || res.changed() || started {
        edits.editing.insert(
            key.to_string(),
            PendingToolEdit {
                field: res.id,
                saved: saved.to_string(),
                build: Box::new(build),
            },
        );
    }
    if held || (res.has_focus() && !res.lost_focus()) {
        edits.focused.insert(key.to_string());
    }
    if held {
        return None;
    }
    if res.lost_focus() || !res.has_focus() {
        return edits.flush_one(key, drafts);
    }
    None
}

const PICK: &str = "Pick from GitHub…";

pub struct AddLine<'a> {
    pub key: &'a str,
    pub hint: &'a str,
    pub name: &'a str,
    pub width: f32,
}

pub enum Added {
    Nothing,
    Open,
    Typed(String),
}

pub fn add_line(
    ui: &mut Ui,
    drafts: &mut std::collections::BTreeMap<String, String>,
    line: &AddLine,
) -> Added {
    use eframe::egui::{accesskit::Role, Key, TextEdit, WidgetInfo};
    let mut typed = drafts.get(line.key).cloned().unwrap_or_default();
    let mut added = Added::Nothing;
    ui.horizontal_wrapped(|ui| {
        let res = ui.add(
            TextEdit::singleline(&mut typed)
                .hint_text(line.hint)
                .desired_width(line.width),
        );
        res.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, line.name));
        let enter = res.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        let go = widgets::link(ui, "Add", false).clicked() || enter;
        if go && !typed.trim().is_empty() {
            added = Added::Typed(typed.trim().to_string());
        }
        ui.add_space(theme::KIT_SECTION_GAP);
        if widgets::link(ui, PICK, false).clicked() {
            added = Added::Open;
        }
    });
    if typed.is_empty() {
        drafts.remove(line.key);
    } else {
        drafts.insert(line.key.to_string(), typed);
    }
    added
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Waiting,
    Yes,
    No,
}

pub fn confirm_remove(ui: &mut Ui, question: &str) -> Answer {
    confirm(ui, question, "Remove for good")
}

pub fn confirm(ui: &mut Ui, question: &str, yes: &str) -> Answer {
    muted(ui, question);
    ui.horizontal(|ui| {
        if widgets::stop_link(ui, yes).clicked() {
            return Answer::Yes;
        }
        if widgets::link(ui, "Cancel", false).clicked() {
            return Answer::No;
        }
        Answer::Waiting
    })
    .inner
}
