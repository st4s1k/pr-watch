use crate::chattext::{ChatText, ChatView};
use crate::myprs::null_default;
use crate::prw::Prw;
use eframe::egui::{
    self, text::LayoutJob, Context, Frame, Id, Margin, Modal, RichText, Role, ScrollArea, Sense,
    Ui, WidgetInfo,
};
use prw_ui::dialogfoot::{Foot, Press, Pressed};
use prw_ui::icons::Icon;
use prw_ui::theme::{self, semibold};
use serde::Deserialize;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Show {
    Line,
    Button,
    #[default]
    #[serde(other)]
    None,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct NotePart {
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    #[serde(deserialize_with = "null_default")]
    pub lines: Vec<String>,
}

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

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UpdateLine {
    #[serde(deserialize_with = "null_default")]
    pub show: Show,
    #[serde(deserialize_with = "null_default")]
    pub words: String,
    pub why: Option<String>,
    #[serde(deserialize_with = "null_default")]
    pub migrate_to_plus: bool,
    #[serde(deserialize_with = "null_default")]
    pub dialog: UpdateText,
}

impl UpdateLine {
    pub fn parse(body: &str) -> Result<UpdateLine, serde_json::Error> {
        serde_json::from_str(body)
    }

    pub fn said(&self) -> String {
        match &self.why {
            Some(why) => format!("{} \u{b7} {why}", self.words),
            None => self.words.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstallDone {
    pub message: String,
    pub installed_app: Option<PathBuf>,
}

impl InstallDone {
    pub fn message(text: impl Into<String>) -> Self {
        InstallDone {
            message: text.into(),
            installed_app: None,
        }
    }
}

enum Install {
    Idle,
    Running(Receiver<Result<InstallDone, String>>),
    Done(Result<String, String>),
}

pub struct UpdateState {
    pub answer: Option<UpdateLine>,
    reading: Option<Receiver<Result<UpdateLine, String>>>,
    open: bool,
    fresh: bool,
    install: Install,
    switch_to: Option<PathBuf>,
}

impl Default for UpdateState {
    fn default() -> Self {
        UpdateState {
            answer: None,
            reading: None,
            open: false,
            fresh: true,
            install: Install::Idle,
            switch_to: None,
        }
    }
}

impl UpdateState {
    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn is_installing(&self) -> bool {
        matches!(self.install, Install::Running(_))
    }

    pub fn take_switch_to(&mut self) -> Option<PathBuf> {
        self.switch_to.take()
    }

    pub fn read_round(&mut self, prw: &dyn Prw) {
        if self.reading.is_none() {
            self.reading = Some(prw.update_line());
        }
    }

    pub fn open(&mut self) {
        self.open = true;
        self.fresh = true;
        self.install = Install::Idle;
    }

    pub fn install(&mut self, prw: &dyn Prw) {
        self.install_edition(prw, None);
    }

    pub fn install_edition(&mut self, prw: &dyn Prw, edition: Option<&str>) {
        if !self.is_installing() {
            let rx = match edition {
                Some(edition) => prw.update_now_edition(Some(edition.to_string())),
                None => prw.update_now(),
            };
            self.install = Install::Running(rx);
        }
    }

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
                self.install = Install::Done(match result {
                    Ok(done) => {
                        if let Some(app) = done.installed_app {
                            self.switch_to = Some(app);
                        }
                        Ok(done.message)
                    }
                    Err(why) => Err(why),
                });
                self.reading = None;
                self.read_round(prw);
            }
        }
    }
}

pub struct UpdateSpot<'a> {
    pub line: &'a UpdateLine,
}

impl UpdateSpot<'_> {
    pub fn min_width(&self, ui: &Ui) -> f32 {
        let words = match self.line.show {
            Show::None => return 0.0,
            Show::Line => self.line.words.as_str(),
            Show::Button => "Update",
        };
        let named = prw_ui::parts::text_width(ui.ctx(), words, semibold(theme::BODY));
        (theme::ICON + theme::SMALL_GAP * 2.0 + named).min(theme::UPDATE_WIDTH)
    }

    pub fn ui(&self, ui: &mut Ui) -> bool {
        let (words, why) = match self.line.show {
            Show::None => return false,
            Show::Line => (self.line.words.as_str(), self.line.why.as_deref()),
            Show::Button => ("Update", None),
        };
        let t = theme::tokens(ui.ctx());
        let green = t.on_chrome_tone(prw_ui::theme::Tone::Green);
        let said = self.line.said();
        let max_width = theme::UPDATE_WIDTH
            .min(ui.available_width())
            .max(theme::NO_GAP);
        let inner = (max_width - theme::ICON - theme::SMALL_GAP * 2.0).max(theme::NO_GAP);
        let mut named_job =
            LayoutJob::simple(words.to_owned(), semibold(theme::BODY), green, inner);
        named_job.wrap.max_rows = 1;
        named_job.wrap.break_anywhere = true;
        named_job.wrap.overflow_character = Some('\u{2026}');
        let named = ui.painter().layout_job(named_job);
        let reason = why
            .filter(|_| inner > named.size().x + theme::SMALL_GAP * 2.0)
            .map(|why| {
                let room = (inner - named.size().x - theme::SMALL_GAP).max(theme::NO_GAP);
                let mut job = LayoutJob::simple(
                    format!("\u{b7} {why}"),
                    theme::regular(theme::BODY),
                    t.on_chrome_muted,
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
        let width =
            (theme::ICON + theme::SMALL_GAP * 2.0 + named.size().x + reason_width).min(max_width);
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(width, theme::CONTROL_HIGH), Sense::click());
        let name = if self.line.show == Show::Button {
            "Update"
        } else {
            said.as_str()
        };
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
        if response.hovered() || theme::forced_hover(ui.ctx()) {
            ui.painter()
                .rect_filled(rect, theme::corner(), t.chrome_hover);
        }
        let middle = rect.center().y;
        let icon_box = egui::Rect::from_center_size(
            egui::pos2(rect.left() + theme::SMALL_GAP + theme::ICON / 2.0, middle),
            egui::Vec2::splat(theme::ICON),
        );
        Icon::Download.paint(ui, icon_box, green);
        let mut at = icon_box.right() + theme::SMALL_GAP;
        let after = at + named.size().x + theme::SMALL_GAP;
        ui.painter()
            .galley(egui::pos2(at, middle - named.size().y / 2.0), named, green);
        if let Some(galley) = reason {
            at = after;
            ui.painter().galley(
                egui::pos2(at, middle - galley.size().y / 2.0),
                galley,
                t.on_chrome_muted,
            );
        }
        prw_ui::widgets::tooltip(response, &said)
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Answer {
    Waiting,
    UpdateNow,
    UpdatePlus,
    SwitchBase,
    Close,
}

pub struct UpdateDialog;

impl UpdateDialog {
    pub fn show(ctx: &Context, state: &mut UpdateState, prw: &dyn Prw) {
        if !state.open {
            return;
        }
        let (text, migrate_to_plus) = state.answer.as_ref().map_or_else(
            || (UpdateText::default(), false),
            |line| (line.dialog.clone(), line.migrate_to_plus),
        );
        let modal = Modal::new(Id::unique("prw-update-available")).show(ctx, |ui| {
            Self::body(ui, &text, migrate_to_plus, &state.install, state.fresh)
        });
        state.fresh = false;
        let running = state.is_installing();
        match modal.inner {
            Answer::UpdateNow => state.install(prw),
            Answer::UpdatePlus => state.install_edition(prw, Some("plus")),
            Answer::SwitchBase => state.install_edition(prw, Some("app")),
            Answer::Close => state.open = false,
            Answer::Waiting if modal.should_close() && !running => state.open = false,
            Answer::Waiting => {}
        }
    }

    fn body(
        ui: &mut Ui,
        text: &UpdateText,
        migrate_to_plus: bool,
        install: &Install,
        first: bool,
    ) -> Answer {
        let t = theme::tokens(ui.ctx());
        ui.set_max_width(theme::DIALOG_WIDTH);
        ui.label(RichText::new("Update available").font(semibold(theme::HEADING)));
        ui.label(RichText::new(&text.sub).color(t.muted));
        ui.add_space(theme::SECTION_GAP);
        for warning in &text.warnings {
            Frame::new()
                .fill(t.raised)
                .corner_radius(theme::corner())
                .inner_margin(Margin::same(theme::SMALL_MARGIN))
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
        Self::foot(ui, migrate_to_plus, install, first)
    }

    pub(crate) fn notes(ui: &mut Ui, notes: &[Note]) {
        let t = theme::tokens(ui.ctx());
        ScrollArea::vertical()
            .max_height(theme::DIALOG_LIST)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for note in notes {
                    ui.label(RichText::new(&note.title).font(semibold(theme::BODY)));
                    Self::marked(ui, &note.lines);
                    for part in &note.parts {
                        ui.label(RichText::new(&part.title).color(t.muted));
                        Self::marked(ui, &part.lines);
                    }
                    ui.add_space(theme::SMALL_GAP);
                }
            });
    }

    fn marked(ui: &mut Ui, lines: &[String]) {
        if lines.is_empty() {
            return;
        }
        ChatView {
            blocks: &ChatText::blocks(&lines.join("\n")),
        }
        .show(ui);
    }

    fn foot(ui: &mut Ui, migrate_to_plus: bool, install: &Install, first: bool) -> Answer {
        let update = [Press::main("Update now")];
        let migrate = [
            Press::main("Update to PR Watch Plus"),
            Press::boxed("Switch to PR Watch (reviews only)"),
        ];
        let (cancel, presses): (_, &[Press]) = match install {
            Install::Idle if migrate_to_plus => ("Cancel", &migrate),
            Install::Idle => ("Cancel", &update),
            Install::Running(_) => return Answer::Waiting,
            Install::Done(_) => ("Done", &[]),
        };
        let foot = Foot {
            cancel: Some(Press::boxed(cancel)),
            presses,
            first: first && matches!(install, Install::Idle),
        };
        match foot.show_holding_cancel(ui) {
            Pressed::Press(0) if migrate_to_plus => Answer::UpdatePlus,
            Pressed::Press(1) if migrate_to_plus => Answer::SwitchBase,
            Pressed::Press(_) => Answer::UpdateNow,
            Pressed::Cancel => Answer::Close,
            Pressed::Waiting => Answer::Waiting,
        }
    }
}
