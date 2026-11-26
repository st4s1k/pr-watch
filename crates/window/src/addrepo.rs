use crate::prw::Prw;
use eframe::egui::{
    self, Align2, Button, Id, Modal, Pos2, RichText, ScrollArea, Sense, TextEdit, Ui, Vec2,
    WidgetInfo,
};
use prw_ui::controls::{self, Kind};
use prw_ui::icons::Icon;
use prw_ui::question;
use prw_ui::spin::Spin;
use prw_ui::theme;
use serde::Deserialize;
use std::sync::mpsc::{Receiver, TryRecvError};

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct SeenRepo {
    pub repo: String,
    pub private: bool,
    pub watched: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum SeenError {
    #[error("could not read the repos answer: {0}")]
    Json(#[from] serde_json::Error),
    #[error("{0}")]
    Refused(String),
    #[error("prw could not read your repos")]
    Failed,
}

impl SeenRepo {
    pub fn parse(body: &str) -> Result<Vec<SeenRepo>, SeenError> {
        #[derive(Default, Deserialize)]
        #[serde(default)]
        struct Answer {
            ok: bool,
            message: String,
            repos: Vec<SeenRepo>,
        }
        let answer: Answer = serde_json::from_str(body)?;
        match (answer.ok, answer.message.is_empty()) {
            (true, _) => Ok(answer.repos),
            (false, false) => Err(SeenError::Refused(answer.message)),
            (false, true) => Err(SeenError::Failed),
        }
    }
}

type Seen = Result<Vec<SeenRepo>, String>;

enum Reading {
    Wanted,
    Waiting(Receiver<Seen>),
    Done,
    Failed(String),
}

enum Pressed {
    Nothing,
    Pick(String),
    Retry,
    Cancel,
}

pub struct AddRepo {
    pub filter: String,
    pub list: Vec<SeenRepo>,
    reading: Reading,
    adding: Option<(String, Receiver<Result<String, String>>)>,
    said: Option<String>,
    fresh: bool,
}

impl Default for AddRepo {
    fn default() -> Self {
        Self::new()
    }
}

impl AddRepo {
    pub fn new() -> Self {
        AddRepo {
            filter: String::new(),
            list: Vec::new(),
            reading: Reading::Wanted,
            adding: None,
            said: None,
            fresh: true,
        }
    }

    pub fn shown(&self) -> Vec<&SeenRepo> {
        let filter = self.filter.to_lowercase();
        let words: Vec<&str> = filter.split_whitespace().collect();
        self.list
            .iter()
            .filter(|one| {
                let name = one.repo.to_lowercase();
                words.iter().all(|word| name.contains(word))
            })
            .collect()
    }

    pub fn show(ctx: &egui::Context, slot: &mut Option<AddRepo>, prw: &dyn Prw) -> Option<String> {
        let dialog = slot.as_mut()?;
        let added = dialog.poll(prw);
        if added.is_some() {
            *slot = None;
            return added;
        }
        let modal = Modal::new(Id::unique("prw-add-repo")).show(ctx, |ui| dialog.body(ui));
        let close = modal.should_close() && dialog.adding.is_none();
        match modal.inner {
            Pressed::Pick(repo) => dialog.add(repo, prw),
            Pressed::Retry => dialog.reading = Reading::Wanted,
            Pressed::Cancel => *slot = None,
            Pressed::Nothing if close => *slot = None,
            Pressed::Nothing => {}
        }
        None
    }

    fn poll(&mut self, prw: &dyn Prw) -> Option<String> {
        if matches!(self.reading, Reading::Wanted) {
            self.reading = Reading::Waiting(prw.seen_repos());
        }
        if let Reading::Waiting(answer) = &self.reading {
            match answer.try_recv() {
                Ok(Ok(list)) => {
                    self.list = list;
                    self.reading = Reading::Done;
                }
                Ok(Err(why)) => self.reading = Reading::Failed(why),
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    self.reading = Reading::Failed("the read ended without an answer".into());
                }
            }
        }
        let (_, answer) = self.adding.as_ref()?;
        let reply = match answer.try_recv() {
            Ok(reply) => reply,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err("Add repo ended without an answer".into()),
        };
        self.adding = None;
        match reply {
            Ok(words) => Some(words),
            Err(why) => {
                self.said = Some(why);
                None
            }
        }
    }

    pub fn is_adding(&self) -> bool {
        self.adding.is_some()
    }

    pub fn add(&mut self, repo: String, prw: &dyn Prw) {
        if self.adding.is_some() {
            return;
        }
        self.said = None;
        let answer = prw.add_repo(repo.clone());
        self.adding = Some((repo, answer));
    }

    fn body(&mut self, ui: &mut Ui) -> Pressed {
        let t = theme::tokens(ui.ctx());
        ui.set_width(theme::DIALOG_WIDTH);
        ui.label(RichText::new("Add repo").font(theme::semibold(theme::HEADING)));
        ui.add_space(theme::ROW_GAP);
        ui.label(
            RichText::new("Your GitHub repos. A pick is watched with the defaults.").color(t.muted),
        );
        ui.add_space(theme::SECTION_GAP);
        let mut pressed = Pressed::Nothing;
        let ready = matches!(self.reading, Reading::Done) && self.adding.is_none();
        let filter = ui.add_enabled(
            ready,
            TextEdit::singleline(&mut self.filter)
                .hint_text("Filter")
                .desired_width(f32::INFINITY),
        );
        if ready && std::mem::take(&mut self.fresh) {
            filter.request_focus();
        }
        ui.add_space(theme::SECTION_GAP);
        match &self.reading {
            Reading::Wanted | Reading::Waiting(_) => Self::busy(ui, "Reading your repos…"),
            Reading::Failed(why) => {
                ui.label(RichText::new(why.as_str()).color(t.red));
                ui.add_space(theme::ROW_GAP);
                let retry = controls::plain_button(
                    ui,
                    Icon::Refresh.image(theme::ICON),
                    "Retry",
                    Kind::Plain,
                );
                if retry.clicked() {
                    pressed = Pressed::Retry;
                }
            }
            Reading::Done => {
                let busy = self.adding.is_some();
                let shown = self.shown();
                let none = self.none_words();
                ui.add_enabled_ui(!busy, |ui| {
                    if let Some(repo) = Self::rows(ui, &shown, none) {
                        pressed = Pressed::Pick(repo);
                    }
                });
            }
        }
        if let Some((repo, _)) = &self.adding {
            ui.add_space(theme::ROW_GAP);
            Self::busy(ui, &format!("Adding {repo}…"));
        } else if let Some(why) = &self.said {
            ui.add_space(theme::ROW_GAP);
            ui.label(RichText::new(why.as_str()).color(t.red));
        }
        ui.add_space(theme::SECTION_GAP);
        ui.horizontal(|ui| {
            question::framed(ui);
            let cancel = ui.add_enabled(self.adding.is_none(), Button::new("Cancel"));
            if cancel.clicked() {
                pressed = Pressed::Cancel;
            }
        });
        pressed
    }

    fn none_words(&self) -> &'static str {
        if self.list.is_empty() {
            "No repo found on your GitHub account."
        } else {
            "No repo has these words."
        }
    }

    fn busy(ui: &mut Ui, words: &str) {
        let t = theme::tokens(ui.ctx());
        ui.horizontal(|ui| {
            Spin::spinner(ui, theme::SPINNER_SMALL, t.muted);
            ui.label(RichText::new(words).color(t.muted));
        });
    }

    fn rows(ui: &mut Ui, shown: &[&SeenRepo], none: &str) -> Option<String> {
        if shown.is_empty() {
            let t = theme::tokens(ui.ctx());
            ui.label(RichText::new(none).color(t.muted));
            return None;
        }
        let mut picked = None;
        ScrollArea::vertical()
            .max_height(theme::DIALOG_LIST)
            .auto_shrink([false, true])
            .show_rows(ui, theme::ROW, shown.len(), |ui, range| {
                for one in &shown[range] {
                    if Self::row(ui, one) {
                        picked = Some(one.repo.clone());
                    }
                }
            });
        picked
    }

    fn row(ui: &mut Ui, one: &SeenRepo) -> bool {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let sense = if one.watched {
            Sense::hover()
        } else {
            Sense::click()
        };
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), theme::ROW), sense);
        let pressable = !one.watched && ui.is_enabled();
        response
            .widget_info(|| WidgetInfo::labeled(egui::Role::Button, pressable, one.repo.as_str()));
        if pressable && response.hovered() {
            ui.painter().rect_filled(rect, theme::corner(), t.hover);
        }
        let name = if one.watched { t.faint } else { t.text };
        ui.painter().text(
            Pos2::new(rect.left() + theme::PAD, rect.center().y),
            Align2::LEFT_CENTER,
            &one.repo,
            theme::regular(theme::BODY),
            name,
        );
        let note = match (one.watched, one.private) {
            (true, _) => "watched",
            (_, true) => "private",
            _ => "",
        };
        if !note.is_empty() {
            ui.painter().text(
                Pos2::new(rect.right() - theme::PAD, rect.center().y),
                Align2::RIGHT_CENTER,
                note,
                theme::regular(theme::SMALL),
                t.muted,
            );
        }
        pressable && response.clicked()
    }
}
