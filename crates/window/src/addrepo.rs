use crate::longlist::LongList;
use crate::prw::Prw;
use eframe::egui::{
    self, Align, Id, IdSalt, Label, Layout, Modal, Pos2, Rect, RichText, Sense, TextEdit, Ui,
    UiBuilder, Vec2, WidgetInfo,
};
use prw_ui::controls::{self, Kind};
use prw_ui::dialogfoot::{self, Foot, Press};
use prw_ui::icons::Icon;
use prw_ui::spin::Spin;
use prw_ui::splitrow::SplitRow;
use prw_ui::{theme, widgets};
use serde::Deserialize;
use std::sync::mpsc::{Receiver, TryRecvError};

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct SeenRepo {
    pub repo: String,
    pub private: bool,
    pub watched: bool,
    pub folder: String,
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

enum Mode {
    Watch,
    Reference(Vec<String>),
}

pub enum Picked {
    Watched(String),
    Reference(String),
}

struct Standing {
    note: String,
    open: bool,
}

impl Mode {
    fn title(&self) -> &'static str {
        match self {
            Mode::Watch => "Add repo",
            Mode::Reference(_) => "Add reference",
        }
    }

    fn line(&self) -> &'static str {
        match self {
            Mode::Watch => "Your GitHub repos. A pick is watched with the defaults.",
            Mode::Reference(_) => {
                "Your GitHub repos. A pick is read at its latest main by reviews."
            }
        }
    }

    fn standing(&self, one: &SeenRepo) -> Standing {
        let shut = |note: String| Standing { note, open: false };
        match self {
            Mode::Watch if one.watched => return shut("watched".into()),
            Mode::Reference(_) if one.folder.is_empty() => {
                let name = one.repo.rsplit('/').next().unwrap_or(&one.repo);
                return shut(format!("no clone at ~/Workspace/{name}"));
            }
            Mode::Reference(listed)
                if listed
                    .iter()
                    .any(|path| path == one.folder.trim_end_matches('/')) =>
            {
                return shut("listed".into())
            }
            Mode::Watch | Mode::Reference(_) => {}
        }
        Standing {
            note: if one.private { "private" } else { "" }.into(),
            open: true,
        }
    }
}

enum Pressed {
    Nothing,
    Pick(SeenRepo),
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
    mode: Mode,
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
            mode: Mode::Watch,
        }
    }

    pub fn reference(listed: Vec<String>) -> Self {
        AddRepo {
            mode: Mode::Reference(listed),
            ..Self::new()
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

    pub fn show(ctx: &egui::Context, slot: &mut Option<AddRepo>, prw: &dyn Prw) -> Option<Picked> {
        let dialog = slot.as_mut()?;
        if let Some(words) = dialog.poll(prw) {
            *slot = None;
            return Some(Picked::Watched(words));
        }
        let modal = Modal::new(Id::unique("prw-add-repo")).show(ctx, |ui| dialog.body(ui));
        let close = modal.should_close() && dialog.adding.is_none();
        match modal.inner {
            Pressed::Pick(one) => match dialog.mode {
                Mode::Watch => dialog.add(one.repo, prw),
                Mode::Reference(_) => {
                    *slot = None;
                    return Some(Picked::Reference(one.folder));
                }
            },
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
        let max_w = (ui.ctx().content_rect().width() - theme::MODAL_EDGE * 2.0)
            .max(theme::MIN_DIALOG_WIDTH);
        ui.set_width(theme::DIALOG_WIDTH.min(max_w));
        ui.label(RichText::new(self.mode.title()).font(theme::semibold(theme::HEADING)));
        ui.add_space(theme::ROW_GAP);
        ui.label(RichText::new(self.mode.line()).color(t.muted));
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
                    if let Some(one) = self.rows(ui, &shown, none) {
                        pressed = Pressed::Pick(one);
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
        let foot = Foot {
            cancel: Some(Press::boxed("Cancel").enabled(self.adding.is_none())),
            presses: &[],
            first: false,
        };
        if foot.show(ui) == dialogfoot::Pressed::Cancel {
            pressed = Pressed::Cancel;
        }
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

    fn rows(&self, ui: &mut Ui, shown: &[&SeenRepo], none: &str) -> Option<SeenRepo> {
        if shown.is_empty() {
            let t = theme::tokens(ui.ctx());
            ui.label(RichText::new(none).color(t.muted));
            return None;
        }
        let mut picked = None;
        LongList::area()
            .max_height(theme::DIALOG_LIST)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                LongList::new("add_repo", "Repos", "repo").show(
                    ui,
                    shown.len(),
                    |at| IdSalt::new(&shown[at].repo),
                    |ui, at| {
                        let one = shown[at];
                        if Self::row(ui, one, &self.mode.standing(one)) {
                            picked = Some(one.clone());
                        }
                    },
                );
            });
        picked
    }

    fn row(ui: &mut Ui, one: &SeenRepo, standing: &Standing) -> bool {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let sense = if standing.open {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), theme::ROW), sense);
        let pressable = standing.open && ui.is_enabled();
        response
            .widget_info(|| WidgetInfo::labeled(egui::Role::Button, pressable, one.repo.as_str()));
        if pressable && response.hovered() {
            ui.painter().rect_filled(rect, theme::corner(), t.hover);
        }
        let name = if standing.open { t.text } else { t.faint };
        let inner = rect.shrink2(Vec2::new(theme::PAD, theme::NO_GAP));
        if standing.note.is_empty() {
            let galley = widgets::truncated(
                ui,
                &one.repo,
                theme::regular(theme::BODY),
                name,
                inner.width().max(0.0),
            );
            let painter = ui.painter_at(inner.intersect(ui.clip_rect()));
            painter.galley(
                Pos2::new(inner.left(), inner.center().y - galley.size().y / 2.0),
                galley,
                name,
            );
        } else {
            let note_w = SplitRow::small_w(ui, &standing.note).min(inner.width().max(0.0));
            let note_left = (inner.right() - note_w).max(inner.left());
            let repo_room = (note_left - theme::SMALL_GAP - inner.left()).max(0.0);
            let repo_rect = Rect::from_min_max(
                inner.min,
                Pos2::new(inner.left() + repo_room, inner.bottom()),
            );
            let galley =
                widgets::truncated(ui, &one.repo, theme::regular(theme::BODY), name, repo_room);
            let painter = ui.painter_at(repo_rect.intersect(ui.clip_rect()));
            painter.galley(
                Pos2::new(inner.left(), inner.center().y - galley.size().y / 2.0),
                galley,
                name,
            );
            let note_rect = Rect::from_min_max(Pos2::new(note_left, inner.top()), inner.max);
            let mut child = ui.new_child(
                UiBuilder::new()
                    .max_rect(note_rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            child.set_clip_rect(note_rect.intersect(ui.clip_rect()));
            let note = RichText::new(&standing.note)
                .font(theme::regular(theme::SMALL))
                .color(t.muted);
            child.add(Label::new(note).selectable(false).truncate());
        }
        pressable && response.clicked()
    }
}
