use crate::longlist::LongList;
use crate::prw::Prw;
use crate::reading;
use crate::settings::Settings;
use eframe::egui::{
    self, Align, Id, IdSalt, Label, Layout, Pos2, Rect, RichText, Sense, TextEdit, Ui, UiBuilder,
    Vec2, WidgetInfo,
};
pub use prw_answers::settings::SeenRepo;
use prw_ui::controls::{self, Kind};
use prw_ui::dialog::Dialog;
use prw_ui::dialogfoot::{self, Foot, Press};
use prw_ui::icons::Icon;
use prw_ui::parts;
use prw_ui::splitrow::SplitRow;
use prw_ui::{theme, widgets};
use std::sync::mpsc::Receiver;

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
                if listed.iter().any(|path| {
                    path == prw_types::hostpath::HostPath::trim_end(
                        prw_types::System::current(),
                        &one.folder,
                    )
                }) =>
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
        let modal = Dialog::modal(ctx, Id::unique("prw-add-repo")).show(ctx, |ui| dialog.body(ui));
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
            if let Some(result) = reading::Reading::recv(answer, "the read") {
                match result {
                    Ok(list) => {
                        self.list = list;
                        self.reading = Reading::Done;
                    }
                    Err(why) => self.reading = Reading::Failed(why),
                }
            }
        }
        let (_, answer) = self.adding.as_ref()?;
        let reply = reading::Reading::recv(answer, "Add repo")?;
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
        let max_w = Dialog::room(ui.ctx()).x.max(theme::MIN_DIALOG_WIDTH);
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
            Reading::Wanted | Reading::Waiting(_) => Settings::busy(ui, "Reading your repos…"),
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
            Settings::busy(ui, &format!("Adding {repo}…"));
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
        let font = theme::regular(theme::BODY);
        let repo_width = parts::text_width(ui.ctx(), &one.repo, font.clone());
        let note_width = SplitRow::small_w(ui, &standing.note);
        let gap = if standing.note.is_empty() {
            theme::NO_GAP
        } else {
            theme::SMALL_GAP
        };
        let room = (inner.width() - gap).max(0.0);
        let note_room = note_width.min((room - repo_width).max(room / 2.0));
        let repo_room = room - note_room;
        let galley = widgets::truncated(ui, &one.repo, font, name, repo_room);
        ui.painter_at(inner.intersect(ui.clip_rect())).galley(
            Pos2::new(inner.left(), inner.center().y - galley.size().y / 2.0),
            galley,
            name,
        );
        let note_rect =
            Rect::from_min_max(Pos2::new(inner.right() - note_room, inner.top()), inner.max);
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
        let is_cut = repo_width > repo_room || note_width > note_room;
        let whole = format!("{}\n{}", one.repo, standing.note);
        let response = widgets::tooltip(response, if is_cut { whole.trim_end() } else { "" });
        pressable && response.clicked()
    }
}
