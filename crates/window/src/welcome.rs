use crate::prw::Prw;
use crate::reading::Reading;
use crate::settings::{Section, SettingsAsk};
use crate::tokenrow::{GithubTokens, TokenRow};
use eframe::egui::{Frame, OpenUrl, RichText, ScrollArea, Ui};
use prw_core::tokens::TokenPlace;
use prw_ui::{theme, widgets};
use serde::Deserialize;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Welcome {
    pub rows: Vec<MissingRow>,
}

impl Welcome {
    pub fn parse(body: &str) -> Result<Welcome, serde_json::Error> {
        serde_json::from_str(body)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Choice {
    pub value: String,
    pub label: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MissingRow {
    pub key: String,
    pub title: String,
    pub say: String,
    pub button: String,
    pub link: String,
    pub after: String,
    pub token: String,
    pub token_page: String,
    pub choices: Vec<Choice>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Go {
    Settings(Section),
    AddRepo,
    PickProvider(String),
    SaveToken { host: String, token: String },
}

impl MissingRow {
    pub fn go(&self) -> Option<Go> {
        if self.key == "login" || self.key.starts_with("login:") {
            Some(Go::Settings(Section::Accounts))
        } else if self.key == "jira" {
            cfg!(feature = "plus").then_some(Go::Settings(Section::Accounts))
        } else if self.key == "provider-none" {
            Some(Go::Settings(Section::Claude))
        } else if self.key == "repo" {
            Some(Go::AddRepo)
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    Open,
    Close,
    Keep,
}

#[derive(Default)]
pub struct WelcomeState {
    reading: Reading<Welcome>,
    answered_once: bool,
    had_rows: bool,
}

impl WelcomeState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn answer(&self) -> Option<&Welcome> {
        self.reading.answer()
    }

    pub fn failed(&self) -> Option<&str> {
        self.reading.failed()
    }

    pub fn set_answer(&mut self, answer: Option<Welcome>) {
        self.reading.set_answer(answer);
    }

    pub fn read(&mut self, prw: &dyn Prw) {
        if !self.reading.is_reading() {
            self.reading.replace_as("Reading Welcome", prw.welcome());
        }
    }

    pub fn read_by_hand(&mut self, prw: &dyn Prw) {
        self.answered_once = true;
        self.had_rows = false;
        self.read(prw);
    }

    pub fn awaits_first_answer(&self) -> bool {
        !self.answered_once
    }

    pub fn poll(&mut self) -> Shown {
        let Some(answer) = self.reading.poll_once() else {
            return Shown::Keep;
        };
        let has_rows = !answer.rows.is_empty();
        let first = !std::mem::replace(&mut self.answered_once, true);
        let emptied = std::mem::replace(&mut self.had_rows, has_rows) && !has_rows;
        match (first, has_rows, emptied) {
            (true, true, _) => Shown::Open,
            (true, false, _) | (false, _, true) => Shown::Close,
            _ => Shown::Keep,
        }
    }

    pub fn go(&mut self, go: Go) -> WelcomeOut {
        match go {
            Go::Settings(section) => WelcomeOut::Settings(section),
            Go::SaveToken { host, token } => {
                WelcomeOut::SettingsAsk(SettingsAsk::SaveGithubToken { host, token })
            }
            Go::AddRepo => WelcomeOut::AddRepo,
            Go::PickProvider(cli) => WelcomeOut::PickProvider(cli),
        }
    }
}

pub enum WelcomeOut {
    Settings(Section),
    AddRepo,
    SettingsAsk(SettingsAsk),
    PickProvider(String),
}

pub struct WelcomePane<'a> {
    pub state: &'a WelcomeState,
    pub tokens: &'a mut GithubTokens,
}

impl WelcomePane<'_> {
    pub fn ui(&mut self, ui: &mut Ui) -> Option<Go> {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let mut pressed = None;
        Frame::new()
            .fill(t.bg)
            .inner_margin(theme::KIT_MARGIN)
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .id_salt("welcome_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new("Welcome to PR Watch")
                                .font(theme::semibold(theme::TITLE))
                                .color(t.text),
                        );
                        ui.add_space(theme::ROW_GAP);
                        if let Some(why) = self.state.failed() {
                            ui.label(RichText::new(why).color(t.red));
                        }
                        let Some(answer) = self.state.answer() else {
                            ui.label(RichText::new("Looking at what is missing…").color(t.muted));
                            return;
                        };
                        if answer.rows.is_empty() {
                            ui.label(RichText::new("Nothing is missing.").color(t.muted));
                            return;
                        }
                        ui.label(RichText::new("Each row says what to do.").color(t.muted));
                        for row in answer
                            .rows
                            .iter()
                            .filter(|row| cfg!(feature = "plus") || row.key != "jira")
                        {
                            ui.add_space(theme::KIT_SECTION_GAP);
                            if let Some(go) = Self::row(ui, row, self.tokens) {
                                pressed = Some(go);
                            }
                        }
                    });
            });
        pressed
    }

    fn row(ui: &mut Ui, row: &MissingRow, tokens: &mut GithubTokens) -> Option<Go> {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        ui.label(
            RichText::new(&row.title)
                .font(theme::semibold(theme::BODY))
                .color(t.text),
        );
        ui.label(RichText::new(&row.say).color(t.muted));
        ui.add_space(theme::ROW_GAP);
        if !row.after.is_empty() {
            ui.label(RichText::new(&row.after).color(t.muted));
            return None;
        }
        if !row.token.is_empty() {
            return TokenRow {
                host: &row.token,
                page: &row.token_page,
                place: TokenPlace::None,
                tokens,
            }
            .ui(ui)
            .map(|(host, token)| Go::SaveToken { host, token });
        }
        if !row.choices.is_empty() {
            let mut picked = None;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = theme::WIDE_GAP;
                for choice in &row.choices {
                    if widgets::link(ui, &choice.label, false).clicked() {
                        picked = Some(Go::PickProvider(choice.value.clone()));
                    }
                }
            });
            return picked;
        }
        let pressed = if let Some(go) = row.go() {
            widgets::link(ui, &row.button, false)
                .clicked()
                .then_some(go)
        } else {
            if !row.link.is_empty() && widgets::link(ui, &row.button, true).clicked() {
                ui.ctx().open_url(OpenUrl::new_tab(&row.link));
            }
            None
        };
        pressed
    }
}
