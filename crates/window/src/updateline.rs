// The update line: what the top bar shows of a release that is found, and the dialog "Update available" that a click on it
// opens. `prw` works it out (`prw_updates::Line`, `GET /api/update/line`): with auto-update on, a release that cannot install by
// itself, or does not yet, shows as a green download icon, "v1.261.17 available" and its reason in grey ("· this copy has local
// changes"); with auto-update off the Update button stays. A release that installs by itself shows nothing. The window words
// nothing and decides nothing here: it draws the answer, keeps the dialog open or shut, and presses Update now.
use crate::myprs::null_default;
use crate::prw::Prw;
use eframe::egui::{
    self, text::LayoutJob, Align, Context, Frame, Id, Layout, Margin, Modal, RichText, Role,
    ScrollArea, Sense, Ui, WidgetInfo,
};
use prw_ui::icons::Icon;
use prw_ui::theme::{self, semibold};
use prw_ui::widgets;
use serde::Deserialize;
use std::sync::mpsc::{Receiver, TryRecvError};

/// What the top bar shows of the update.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Show {
    /// The line, with its reason: auto-update is on and the release waits.
    Line,
    /// The Update button: auto-update is off.
    Button,
    /// Nothing: no release, one that installs now, or one that comes by itself.
    #[default]
    #[serde(other)]
    None,
}

/// A part of a release's notes: its title and its lines.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct NotePart {
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    #[serde(deserialize_with = "null_default")]
    pub lines: Vec<String>,
}

/// The notes of one release: "v1.261.17 · 2026-11-23", its lines and its parts.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Note {
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    #[serde(deserialize_with = "null_default")]
    pub lines: Vec<String>,
    #[serde(deserialize_with = "null_default")]
    pub parts: Vec<NotePart>,
}

/// What the dialog says: the versions, each reason the release is not installed and the notes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct UpdateText {
    #[serde(deserialize_with = "null_default")]
    pub sub: String,
    #[serde(deserialize_with = "null_default")]
    pub warnings: Vec<String>,
    #[serde(deserialize_with = "null_default")]
    pub notes: Vec<Note>,
}

/// The whole `GET /api/update/line` answer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct UpdateLine {
    #[serde(deserialize_with = "null_default")]
    pub show: Show,
    /// "v1.261.17 available".
    #[serde(deserialize_with = "null_default")]
    pub words: String,
    /// The reason in grey after the words, on the line only.
    pub why: Option<String>,
    #[serde(deserialize_with = "null_default")]
    pub dialog: UpdateText,
}

impl UpdateLine {
    pub fn parse(body: &str) -> Result<UpdateLine, serde_json::Error> {
        serde_json::from_str(body)
    }

    /// What a screen reader says of the line, and its hover: the words and the reason.
    pub fn said(&self) -> String {
        match &self.why {
            Some(why) => format!("{} \u{b7} {why}", self.words),
            None => self.words.clone(),
        }
    }
}

/// Update now, from press to answer.
enum Install {
    Idle,
    Running(Receiver<Result<String, String>>),
    /// `prw`'s words, or why it did not update.
    Done(Result<String, String>),
}

/// What the window keeps of the update: the last answer, the one read in flight, whether the dialog is open and its Update now.
pub struct UpdateState {
    pub answer: Option<UpdateLine>,
    reading: Option<Receiver<Result<UpdateLine, String>>>,
    open: bool,
    /// Not drawn yet: Cancel takes the focus in the dialog's first frame only, so Tab can move off it.
    fresh: bool,
    install: Install,
}

impl Default for UpdateState {
    fn default() -> Self {
        UpdateState {
            answer: None,
            reading: None,
            open: false,
            fresh: true,
            install: Install::Idle,
        }
    }
}

impl UpdateState {
    /// Whether a read or the update itself is in flight.
    pub fn is_busy(&self) -> bool {
        self.reading.is_some() || matches!(self.install, Install::Running(_))
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Whether Update now was pressed and `prw` has not answered.
    pub fn is_installing(&self) -> bool {
        matches!(self.install, Install::Running(_))
    }

    /// The round that reads My PRs reads the update with it. Nothing while a read runs.
    pub fn read_round(&mut self, prw: &dyn Prw) {
        if self.reading.is_none() {
            self.reading = Some(prw.update_line());
        }
    }

    /// Opens the dialog, as a click on the line or the button does.
    pub fn open(&mut self) {
        self.open = true;
        self.fresh = true;
        self.install = Install::Idle;
    }

    /// Update now: `prw` installs the release. The dialog stays open to say how it went.
    pub fn install(&mut self, prw: &dyn Prw) {
        if !self.is_installing() {
            self.install = Install::Running(prw.update_now());
        }
    }

    /// Takes the answers that have come. A failed read keeps the last answer: the line is not an error. A finished update
    /// reads again, for what it changed.
    pub fn poll(&mut self, prw: &dyn Prw) {
        if let Some(receiver) = &self.reading {
            match receiver.try_recv() {
                Ok(result) => {
                    self.reading = None;
                    if let Ok(answer) = result {
                        self.answer = Some(answer);
                    }
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => self.reading = None,
            }
        }
        if let Install::Running(receiver) = &self.install {
            let done = match receiver.try_recv() {
                Ok(result) => Some(result),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => {
                    Some(Err("The update ended without an answer".into()))
                }
            };
            if let Some(result) = done {
                self.install = Install::Done(result);
                self.reading = None;
                self.read_round(prw);
            }
        }
    }
}

/// The line or the button in the top bar.
pub struct UpdateSpot<'a> {
    pub line: &'a UpdateLine,
}

impl UpdateSpot<'_> {
    /// Draws it, when the answer says so; true when it was pressed. The line is the download icon, the words in green and the
    /// reason in grey, cut to the room with its whole text on hover. The button is the icon and "Update", with the release on hover.
    pub fn ui(&self, ui: &mut Ui) -> bool {
        let (words, why) = match self.line.show {
            Show::None => return false,
            Show::Line => (self.line.words.as_str(), self.line.why.as_deref()),
            Show::Button => ("Update", None),
        };
        let t = theme::tokens(ui.ctx());
        let said = self.line.said();
        let inner = theme::UPDATE_WIDTH - theme::ICON - theme::SMALL_GAP * 2.0;
        let named = ui
            .painter()
            .layout_no_wrap(words.to_owned(), semibold(theme::BODY), t.green);
        let reason = why.map(|why| {
            let room = (inner - named.size().x - theme::SMALL_GAP).max(theme::NO_GAP);
            let mut job = LayoutJob::simple(
                format!("\u{b7} {why}"),
                theme::regular(theme::BODY),
                t.muted,
                room,
            );
            job.wrap.max_rows = 1;
            job.wrap.break_anywhere = true;
            job.wrap.overflow_character = Some('\u{2026}');
            ui.painter().layout_job(job)
        });
        let reason_width = reason
            .as_ref()
            .map_or(theme::NO_GAP, |galley| galley.size().x + theme::SMALL_GAP);
        let width = theme::ICON + theme::SMALL_GAP * 2.0 + named.size().x + reason_width;
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(width, theme::CONTROL_HIGH), Sense::click());
        // the button is named "Update" and says the release on hover; the line is named by its words
        let name = if self.line.show == Show::Button {
            "Update"
        } else {
            said.as_str()
        };
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
        if response.hovered() || theme::forced_hover(ui.ctx()) {
            ui.painter().rect_filled(rect, theme::corner(), t.hover);
        }
        let middle = rect.center().y;
        let icon_box = egui::Rect::from_center_size(
            egui::pos2(rect.left() + theme::SMALL_GAP + theme::ICON / 2.0, middle),
            egui::Vec2::splat(theme::ICON),
        );
        Icon::Download.paint(ui, icon_box, t.green);
        let mut at = icon_box.right() + theme::SMALL_GAP;
        let after = at + named.size().x + theme::SMALL_GAP;
        ui.painter().galley(
            egui::pos2(at, middle - named.size().y / 2.0),
            named,
            t.green,
        );
        if let Some(galley) = reason {
            at = after;
            ui.painter().galley(
                egui::pos2(at, middle - galley.size().y / 2.0),
                galley,
                t.muted,
            );
        }
        response
            .on_hover_text(said)
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
    }
}

/// What the person answered this frame.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Answer {
    Waiting,
    UpdateNow,
    Close,
}

/// The dialog "Update available" over the window while it is open.
pub struct UpdateDialog;

impl UpdateDialog {
    /// Draws the dialog while it is open. Update now presses the update; Cancel, Done, Escape and a click outside close it,
    /// all but while the update runs.
    pub fn show(ctx: &Context, state: &mut UpdateState, prw: &dyn Prw) {
        if !state.open {
            return;
        }
        let text = state
            .answer
            .as_ref()
            .map(|line| line.dialog.clone())
            .unwrap_or_default();
        let modal = Modal::new(Id::unique("prw-update-available"))
            .show(ctx, |ui| Self::body(ui, &text, &state.install, state.fresh));
        state.fresh = false;
        let running = state.is_installing();
        match modal.inner {
            Answer::UpdateNow => state.install(prw),
            Answer::Close => state.open = false,
            Answer::Waiting if modal.should_close() && !running => state.open = false,
            Answer::Waiting => {}
        }
    }

    /// The head, the reasons, the notes and the foot.
    fn body(ui: &mut Ui, text: &UpdateText, install: &Install, first: bool) -> Answer {
        let t = theme::tokens(ui.ctx());
        ui.set_max_width(theme::DIALOG_WIDTH);
        ui.label(RichText::new("Update available").font(semibold(theme::HEADING)));
        ui.label(RichText::new(&text.sub).color(t.muted));
        ui.add_space(theme::SECTION_GAP);
        for warning in &text.warnings {
            Frame::new()
                .fill(t.raised)
                .corner_radius(theme::corner())
                .inner_margin(Margin::same(theme::SMALL_GAP as i8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(warning).color(t.amber));
                });
            ui.add_space(theme::ROW_GAP);
        }
        match install {
            Install::Idle => Self::notes(ui, &text.notes),
            Install::Running(_) => {
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new().size(theme::SPINNER_SMALL));
                    ui.label("Installing the new version\u{2026}");
                });
            }
            Install::Done(result) => {
                let (words, tone) = match result {
                    Ok(said) => (said, t.green),
                    Err(why) => (why, t.red),
                };
                ui.label(RichText::new(words).color(tone));
            }
        }
        ui.add_space(theme::SECTION_GAP);
        Self::foot(ui, install, first)
    }

    /// The release's notes in a list that scrolls: each release's title, its lines and its parts.
    pub(crate) fn notes(ui: &mut Ui, notes: &[Note]) {
        let t = theme::tokens(ui.ctx());
        ScrollArea::vertical()
            .max_height(theme::DIALOG_LIST)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for note in notes {
                    ui.label(RichText::new(&note.title).font(semibold(theme::BODY)));
                    for line in &note.lines {
                        ui.label(line);
                    }
                    for part in &note.parts {
                        ui.label(RichText::new(&part.title).color(t.muted));
                        for line in &part.lines {
                            ui.label(line);
                        }
                    }
                    ui.add_space(theme::SMALL_GAP);
                }
            });
    }

    /// Cancel and Update now; while the update runs none; once it has answered, Done.
    fn foot(ui: &mut Ui, install: &Install, first: bool) -> Answer {
        let mut answer = Answer::Waiting;
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| match install {
            Install::Idle => {
                if widgets::main_button(ui, "Update now").clicked() {
                    answer = Answer::UpdateNow;
                }
                prw_ui::question::framed(ui);
                let cancel = ui.button("Cancel");
                if first {
                    cancel.request_focus();
                }
                if cancel.clicked() {
                    answer = Answer::Close;
                }
            }
            Install::Running(_) => {}
            Install::Done(_) => {
                prw_ui::question::framed(ui);
                if ui.button("Done").clicked() {
                    answer = Answer::Close;
                }
            }
        });
        answer
    }
}
