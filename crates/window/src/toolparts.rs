use crate::toolfeed::Said;
use eframe::egui::{IdSalt, Rect, RichText, Ui};
use prw_ui::controls;
use prw_ui::theme;
use prw_ui::widgets;
use std::borrow::Cow;

pub fn pick<S: AsRef<str>>(ui: &mut Ui, name: &str, shown: &str, options: &[S]) -> Option<String> {
    pick_response(ui, IdSalt::new(name), name, shown, options).0
}

pub fn pick_face<S: AsRef<str>>(
    ui: &mut Ui,
    name: &str,
    shown: &str,
    face: &str,
    options: &[S],
) -> Option<String> {
    let chevron = |ui: &Ui, rect: Rect, open: bool| {
        widgets::caret(ui, rect.center(), open);
    };
    controls::pick_face(ui, name, shown, face, options, chevron)
}

pub fn pick_response<S: AsRef<str>>(
    ui: &mut Ui,
    salt: IdSalt,
    name: &str,
    shown: &str,
    options: &[S],
) -> (Option<String>, eframe::egui::Response) {
    let chevron = |ui: &Ui, rect: Rect, open: bool| {
        widgets::caret(ui, rect.center(), open);
    };
    controls::pick_response(ui, salt, name, shown, options, chevron)
}

pub fn muted(ui: &mut Ui, words: impl Into<String>) {
    let t = theme::tokens(ui.ctx());
    ui.label(RichText::new(words).color(t.muted));
}

pub fn red(ui: &mut Ui, words: impl Into<String>) {
    let t = theme::tokens(ui.ctx());
    ui.label(RichText::new(words).color(t.red));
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
    drafts: &mut std::collections::BTreeMap<String, String>,
    key: &str,
    saved: &str,
    hint: &str,
    name: &str,
    width: f32,
) -> Option<String> {
    typed_edit(ui, drafts, [key, saved, hint, name], Some(width))
}

pub fn typed_lines(
    ui: &mut Ui,
    drafts: &mut std::collections::BTreeMap<String, String>,
    key: &str,
    saved: &str,
    hint: &str,
    name: &str,
) -> Option<String> {
    typed_edit(ui, drafts, [key, saved, hint, name], None)
}

fn typed_edit(
    ui: &mut Ui,
    drafts: &mut std::collections::BTreeMap<String, String>,
    [key, saved, hint, name]: [&str; 4],
    width: Option<f32>,
) -> Option<String> {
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
        let mut info = WidgetInfo::labeled(Role::TextInput, true, name);
        info.current_text_value = Some(text.to_string());
        info
    });
    let (changed, left) = (res.changed(), res.lost_focus());
    if !changed && !left {
        return None;
    }
    let text = text.into_owned();
    if changed {
        drafts.insert(key.to_string(), text.clone());
    }
    if left {
        let kept = text.trim().to_string();
        if kept != saved.trim() {
            drafts.insert(key.to_string(), kept.clone());
            return Some(kept);
        }
        drafts.remove(key);
    }
    None
}

pub struct AddLine<'a> {
    pub key: &'a str,
    pub button: &'a str,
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
        if widgets::link(ui, line.button, false).clicked() {
            added = Added::Open;
        }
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
