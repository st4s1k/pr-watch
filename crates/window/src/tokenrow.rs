use crate::prw::Prw;
use crate::reading::Reading;
use crate::settingrow::SettingRow;
use crate::settings::Settings;
use eframe::egui::{self, Response, RichText, Ui};
use prw_answers::accounts::PASTE_TOKEN_FIRST;
use prw_core::tokens::TokenPlace;
use prw_ui::controls;
use prw_ui::theme;
use prw_ui::widgets;
use std::collections::BTreeMap;
use std::sync::mpsc::Receiver;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TokenResult {
    Ok(String),
    Err(String),
}

impl TokenResult {
    pub fn from_answer(answer: Result<String, String>) -> Self {
        match answer {
            Ok(message) => Self::Ok(message),
            Err(why) => Self::Err(why),
        }
    }

    pub fn poll_slot(
        slot: &mut Option<Receiver<Result<String, String>>>,
        doing: &str,
    ) -> Option<Result<String, String>> {
        let answer = slot.as_ref().and_then(|rx| Reading::recv(rx, doing))?;
        *slot = None;
        Some(answer)
    }

    pub fn show_feedback(
        ui: &mut Ui,
        busy_label: Option<&str>,
        result: Option<&Self>,
        t: &theme::Palette,
    ) {
        if let Some(label) = busy_label {
            ui.add_space(theme::ROW_GAP);
            Settings::busy(ui, label);
        } else if let Some(result) = result {
            ui.add_space(theme::ROW_GAP);
            let (text, colour) = match result {
                Self::Ok(text) => (text.as_str(), t.green),
                Self::Err(text) => (text.as_str(), t.red),
            };
            ui.label(RichText::new(text).color(colour));
        }
    }
}

#[derive(Default)]
pub struct GithubTokens {
    drafts: BTreeMap<String, String>,
    results: BTreeMap<String, TokenResult>,
    saving: BTreeMap<String, Receiver<Result<String, String>>>,
    pub saved: bool,
}

impl GithubTokens {
    pub fn is_saving(&self, host: &str) -> bool {
        self.saving.contains_key(host)
    }

    pub fn start(&mut self, host: String, token: String, prw: &dyn Prw) {
        if self.is_saving(&host) {
            return;
        }
        self.results.remove(&host);
        self.saving
            .insert(host.clone(), prw.save_github_token(host, token));
    }

    pub fn poll(&mut self) -> bool {
        let mut landed = false;
        let hosts: Vec<String> = self.saving.keys().cloned().collect();
        for host in hosts {
            let Some(answer) = Reading::recv(&self.saving[&host], "Saving the token") else {
                continue;
            };
            self.saving.remove(&host);
            match answer {
                Ok(message) => {
                    self.drafts.remove(&host);
                    self.results.insert(host, TokenResult::Ok(message));
                    landed = true;
                }
                Err(why) => {
                    self.results.insert(host, TokenResult::Err(why));
                }
            }
        }
        self.saved |= landed;
        landed
    }

    fn draft(&mut self, host: &str) -> &mut String {
        self.drafts.entry(host.to_string()).or_default()
    }
}

pub struct TokenRow<'a> {
    pub host: &'a str,
    pub page: &'a str,
    pub place: TokenPlace,
    pub main: bool,
    pub tokens: &'a mut GithubTokens,
}

pub struct TokenField<'a> {
    pub hint: &'a str,
    pub busy: bool,
}

impl TokenField<'_> {
    pub const PASTE: &'static str = "Paste a token";
    pub const ROW_WIDTH: f32 = theme::KIT_PREVIEW_MIN;

    pub fn show(&self, ui: &mut Ui, draft: &mut String, label: egui::Id) -> bool {
        self.show_width(ui, draft, label, theme::KIT_PREVIEW_MIN)
    }

    pub fn show_width(&self, ui: &mut Ui, draft: &mut String, label: egui::Id, width: f32) -> bool {
        let clamped = width.min(ui.available_width());
        ui.add_enabled(
            !self.busy,
            prw_ui::controls::field(draft)
                .password(true)
                .hint_text(self.hint)
                .desired_width(clamped),
        )
        .labelled_by(label)
        .changed()
    }
}

impl TokenRow<'_> {
    pub fn ui(&mut self, ui: &mut Ui) -> Option<(String, String)> {
        let busy = self.tokens.is_saving(self.host);
        let pressed = if self.main {
            self.stacked(ui, busy)
        } else {
            self.row(ui, busy)
        };
        self.page_note(ui);
        self.outcome(ui, busy);
        pressed.then(|| (self.host.to_string(), self.tokens.draft(self.host).clone()))
    }

    fn stacked(&mut self, ui: &mut Ui, busy: bool) -> bool {
        let label = SettingRow::name_label(ui, "Token");
        ui.add_space(theme::ROW_GAP);
        self.field(ui, label.id, busy);
        self.place_note(ui);
        ui.add_space(theme::ROW_GAP);
        let save = self.save(busy);
        ui.horizontal_wrapped(|ui| save.actions(ui, self.page, widgets::main_button))
            .inner
    }

    fn row(&mut self, ui: &mut Ui, busy: bool) -> bool {
        let help = format!("Personal access token for {}.", self.host);
        let mut pressed = false;
        let page = self.page;
        let room = TokenField::ROW_WIDTH;
        SettingRow {
            room,
            ..SettingRow::field("Token", &help)
        }
        .show_with_foot(
            ui,
            |ui, label, _| {
                self.field_width(ui, label, busy, room);
                self.save(busy)
            },
            |ui, save| pressed = save.actions(ui, page, controls::box_button),
        );
        self.place_note(ui);
        pressed
    }

    fn field(&mut self, ui: &mut Ui, label: egui::Id, busy: bool) {
        self.field_width(ui, label, busy, theme::KIT_PREVIEW_MIN);
    }

    fn field_width(&mut self, ui: &mut Ui, label: egui::Id, busy: bool, width: f32) {
        let field = TokenField {
            hint: TokenField::PASTE,
            busy,
        };
        if field.show_width(ui, self.tokens.draft(self.host), label, width) {
            self.tokens.results.remove(self.host);
        }
    }

    fn save(&mut self, busy: bool) -> Save {
        if busy {
            Save::Running
        } else if self.tokens.draft(self.host).trim().is_empty() {
            Save::NothingTyped
        } else {
            Save::Ready
        }
    }

    fn place_note(&self, ui: &mut Ui) {
        if let Some(note) = self.place.note() {
            ui.add_space(theme::ROW_GAP);
            ui.label(RichText::new(note).color(theme::tokens(ui.ctx()).muted));
        }
    }

    fn page_note(&self, ui: &mut Ui) {
        if !self.page.is_empty() {
            ui.add_space(theme::ROW_GAP);
            ui.label(
                RichText::new(
                    "The link pre-ticks the scopes PR Watch needs; pick an expiration and generate the token.",
                )
                .color(theme::tokens(ui.ctx()).muted),
            );
        }
    }

    fn outcome(&self, ui: &mut Ui, busy: bool) {
        let t = theme::tokens(ui.ctx());
        if busy {
            ui.add_space(theme::ROW_GAP);
            Settings::busy(ui, "Checking the token…");
        } else if let Some(result) = self.tokens.results.get(self.host) {
            ui.add_space(theme::ROW_GAP);
            let (text, colour) = match result {
                TokenResult::Ok(text) => (text.as_str(), t.green),
                TokenResult::Err(text) => (text.as_str(), t.red),
            };
            ui.label(RichText::new(text).color(colour));
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Save {
    Ready,
    NothingTyped,
    Running,
}

impl Save {
    fn actions(self, ui: &mut Ui, page: &str, button: fn(&mut Ui, &str) -> Response) -> bool {
        let mut save = ui
            .add_enabled_ui(self == Save::Ready, |ui| button(ui, "Save"))
            .inner;
        if self == Save::NothingTyped {
            save = widgets::disabled_tooltip(save, PASTE_TOKEN_FIRST);
        }
        if !page.is_empty() {
            controls::web_link(ui, "Create a token ↗", page);
        }
        save.clicked()
    }
}
