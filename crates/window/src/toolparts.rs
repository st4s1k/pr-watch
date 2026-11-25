// The small parts the Settings tools share: a list to pick from, a line of muted or red words, and what a press said under
// its control.
use crate::toolfeed::Said;
use eframe::egui::{Rect, RichText, Ui};
use prw_ui::controls::{self, Barred};
use prw_ui::theme;
use prw_ui::widgets;
use std::borrow::Cow;

pub fn pick<S: AsRef<str>>(ui: &mut Ui, name: &str, shown: &str, options: &[S]) -> Option<String> {
    let chevron = |ui: &Ui, rect: Rect, open: bool| {
        widgets::caret(ui, rect.center(), open);
    };
    controls::dropdown_with(
        ui,
        name,
        shown,
        options,
        &[],
        None,
        &Barred::default(),
        chevron,
    )
}

/// A line of words in the muted colour.
pub fn muted(ui: &mut Ui, words: impl Into<String>) {
    let t = theme::tokens(ui.ctx());
    ui.label(RichText::new(words).color(t.muted));
}

/// A line of words in red.
pub fn red(ui: &mut Ui, words: impl Into<String>) {
    let t = theme::tokens(ui.ctx());
    ui.label(RichText::new(words).color(t.red));
}

/// What a press said, under its control: red when it was refused, muted when it was done and had words.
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

/// A one-line text named `name`, showing what is typed (its draft under `key`) else `saved`, `hint` while it is empty. Enter or a
/// click elsewhere leaves it: a changed text comes back to be kept, an unchanged one drops its draft.
pub fn typed(
    ui: &mut Ui,
    drafts: &mut std::collections::BTreeMap<String, String>,
    key: &str,
    saved: &str,
    hint: &str,
    name: &str,
    width: f32,
) -> Option<String> {
    use eframe::egui::{accesskit::Role, TextEdit, WidgetInfo};
    let mut text = Cow::Borrowed(drafts.get(key).map_or(saved, String::as_str));
    let res = ui.add(
        TextEdit::singleline(&mut text)
            .hint_text(hint)
            .desired_width(width),
    );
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

/// What the person answered to a question that asks before it acts.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Waiting,
    Yes,
    No,
}

/// A question in its own line, with the red words that do it (`yes`) and Cancel in a line under it.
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
