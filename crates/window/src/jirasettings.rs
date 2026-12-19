use crate::accounts::{Accounts, JiraAccount};
use crate::prw::Prw;
use crate::reading::Reading;
use crate::settings::{Settings, SettingsAsk, SettingsState};
use eframe::egui::{RichText, TextEdit, Ui};
use prw_ui::controls::{self, Kind};
use prw_ui::icons::Icon;
use prw_ui::theme::{self, Palette};
use prw_ui::widgets;
use std::sync::mpsc::Receiver;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JiraResult {
    Ok(String),
    Err(String),
}

#[derive(Default)]
pub struct JiraState {
    pub email_draft: Option<String>,
    pub token: String,
    pub result: Option<JiraResult>,
    testing: Option<Receiver<Result<String, String>>>,
    saving: Option<(String, Receiver<Result<String, String>>)>,
}

impl JiraState {
    pub fn is_testing(&self) -> bool {
        self.testing.is_some()
    }

    pub fn is_saving(&self) -> bool {
        self.saving.is_some()
    }

    pub fn is_busy(&self) -> bool {
        self.is_testing() || self.is_saving()
    }

    pub fn start_test(&mut self, site: String, email: String, token: String, prw: &dyn Prw) {
        if self.is_busy() {
            return;
        }
        self.result = None;
        self.testing = Some(prw.test_jira(site, email, token));
    }

    pub fn start_save(&mut self, email: String, token: String, prw: &dyn Prw) {
        if self.is_busy() {
            return;
        }
        self.result = None;
        self.saving = Some((email.clone(), prw.save_jira_login(email, token)));
    }

    pub fn poll(&mut self, accounts: Option<&mut Accounts>) -> bool {
        let mut reread = false;
        if let Some(rx) = &self.testing {
            if let Some(result) = Reading::recv(rx, "Testing Jira") {
                self.result = Some(match result {
                    Ok(message) => JiraResult::Ok(message),
                    Err(why) => JiraResult::Err(why),
                });
                self.testing = None;
            }
        }
        if let Some((saved_email, rx)) = &self.saving {
            if let Some(result) = Reading::recv(rx, "Saving Jira login") {
                match result {
                    Ok(message) => {
                        self.result = Some(JiraResult::Ok(message));
                        self.token.clear();
                        self.email_draft = None;
                        if let Some(acc) = accounts {
                            acc.jira.email.clone_from(saved_email);
                            acc.jira.token_saved = true;
                            acc.jira.signed_in = !acc.jira.site.is_empty();
                        }
                        reread = true;
                    }
                    Err(why) => {
                        self.result = Some(JiraResult::Err(why));
                    }
                }
                self.saving = None;
            }
        }
        reread
    }
}

pub struct JiraSection<'a> {
    pub settings: &'a mut SettingsState,
}

impl JiraSection<'_> {
    pub fn ui(&mut self, ui: &mut Ui, asks: &mut Vec<SettingsAsk>) {
        let t = theme::tokens(ui.ctx());
        let Some(jira) = self.settings.accounts.as_ref().map(|a| a.jira.clone()) else {
            return;
        };

        Self::status_row(ui, &jira, t);

        ui.add_space(theme::KIT_SECTION_GAP);
        if let Some(set) = Settings::text_field(
            self.settings,
            ui,
            "jira_site",
            "Site",
            &jira.site,
            "https://acme.atlassian.net",
            "Your Jira address, e.g. https://acme.atlassian.net.",
        ) {
            asks.push(set);
        }

        let busy = self.settings.jira.is_busy();
        self.email_field(ui, &jira, busy, t);
        self.token_field(ui, &jira, busy, t);
        self.token_actions(ui, &jira, busy, t, asks);
        self.feedback(ui, t);

        ui.add_space(theme::KIT_SECTION_GAP);
        if let Some(set) = Settings::text_field(
            self.settings,
            ui,
            "jira_team",
            "Jira team",
            &jira.team,
            "Platform",
            "Your team's value in a ticket's Team field. Optional.",
        ) {
            asks.push(set);
        }
    }

    fn status_row(ui: &mut Ui, jira: &JiraAccount, t: &Palette) {
        if jira.signed_in {
            ui.horizontal_wrapped(|ui| {
                controls::dot(ui, t.green, true);
                let line = if jira.email.is_empty() {
                    format!("Signed in on {}", jira.site)
                } else {
                    format!("Signed in as {} on {}", jira.email, jira.site)
                };
                ui.label(RichText::new(line).color(t.text));
            });
        } else {
            ui.horizontal_wrapped(|ui| {
                controls::dot(ui, t.muted, false);
                ui.label(RichText::new("Not signed in").color(t.text));
            });
            ui.add_space(theme::ROW_GAP);
            ui.label(
                RichText::new(
                    "Tickets stay hidden while Jira is signed out. Enter your Jira site, work email and API token, then press Save to turn tickets on.",
                )
                .color(t.muted),
            );
        }
    }

    fn email_field(&mut self, ui: &mut Ui, jira: &JiraAccount, busy: bool, t: &Palette) {
        ui.add_space(theme::KIT_SECTION_GAP);
        let total = ui.available_width().max(theme::KIT_PREVIEW_MIN);
        let left_w = (total * 0.48)
            .max(theme::KEY_LABEL_WIDTH)
            .min((total - theme::KIT_PREVIEW_MIN - theme::SECTION_GAP).max(120.0));
        let mut email_label_id = ui.id();
        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(
                eframe::egui::vec2(left_w, 0.0),
                eframe::egui::Layout::top_down(eframe::egui::Align::Min),
                |ui| {
                    ui.set_min_width(left_w);
                    email_label_id = ui
                        .label(
                            RichText::new("Work email")
                                .font(theme::semibold(theme::BODY))
                                .color(t.text),
                        )
                        .id;
                    ui.label(
                        RichText::new("The email address you sign in to Jira with.").color(t.muted),
                    );
                },
            );
            ui.with_layout(
                eframe::egui::Layout::right_to_left(eframe::egui::Align::Center),
                |ui| {
                    let mut email = self
                        .settings
                        .jira
                        .email_draft
                        .clone()
                        .unwrap_or_else(|| jira.email.clone());
                    let email_res = ui
                        .add_enabled(
                            !busy,
                            TextEdit::singleline(&mut email)
                                .hint_text("you@your-company.com")
                                .desired_width(theme::KIT_PREVIEW_MIN),
                        )
                        .labelled_by(email_label_id);
                    if email_res.changed() {
                        self.settings.jira.email_draft = Some(email);
                        self.settings.jira.result = None;
                    }
                },
            );
        });
    }

    fn token_field(&mut self, ui: &mut Ui, jira: &JiraAccount, busy: bool, t: &Palette) {
        ui.add_space(theme::KIT_SECTION_GAP);
        let total = ui.available_width().max(theme::KIT_PREVIEW_MIN);
        let left_w = (total * 0.48)
            .max(theme::KEY_LABEL_WIDTH)
            .min((total - theme::KIT_PREVIEW_MIN - theme::SECTION_GAP).max(120.0));
        let mut token_label_id = ui.id();
        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(
                eframe::egui::vec2(left_w, 0.0),
                eframe::egui::Layout::top_down(eframe::egui::Align::Min),
                |ui| {
                    ui.set_min_width(left_w);
                    token_label_id = ui
                        .label(
                            RichText::new("API token")
                                .font(theme::semibold(theme::BODY))
                                .color(t.text),
                        )
                        .id;
                    ui.label(RichText::new("Atlassian API token for Jira access.").color(t.muted));
                },
            );
            ui.with_layout(
                eframe::egui::Layout::right_to_left(eframe::egui::Align::Center),
                |ui| {
                    let token_hint = if jira.token_saved {
                        "saved (leave empty to keep)"
                    } else {
                        "API token"
                    };
                    let token_res = ui
                        .add_enabled(
                            !busy,
                            TextEdit::singleline(&mut self.settings.jira.token)
                                .password(true)
                                .hint_text(token_hint)
                                .desired_width(theme::KIT_PREVIEW_MIN),
                        )
                        .labelled_by(token_label_id);
                    if token_res.changed() {
                        self.settings.jira.result = None;
                    }
                },
            );
        });
    }

    fn token_actions(
        &self,
        ui: &mut Ui,
        jira: &JiraAccount,
        busy: bool,
        t: &Palette,
        asks: &mut Vec<SettingsAsk>,
    ) {
        ui.add_space(theme::ROW_GAP);
        let current_site = self
            .settings
            .drafts
            .get("jira_site")
            .cloned()
            .unwrap_or_else(|| jira.site.clone());
        let current_email = self
            .settings
            .jira
            .email_draft
            .clone()
            .unwrap_or_else(|| jira.email.clone());
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    !busy,
                    controls::button_face(Icon::Check.image(theme::ICON), "Test", Kind::Plain, t),
                )
                .clicked()
            {
                asks.push(SettingsAsk::TestJira {
                    site: current_site,
                    email: current_email.clone(),
                    token: self.settings.jira.token.clone(),
                });
            }
            if ui
                .add_enabled_ui(!busy, |ui| widgets::main_button(ui, "Save"))
                .inner
                .clicked()
            {
                asks.push(SettingsAsk::SaveJiraLogin {
                    email: current_email,
                    token: self.settings.jira.token.clone(),
                });
            }
            controls::web_link(
                ui,
                "Create a token ↗",
                "https://id.atlassian.com/manage-profile/security/api-tokens",
            );
        });
        ui.add_space(theme::ROW_GAP);
        ui.label(
            RichText::new(
                "Made on Atlassian's token page. Test asks Jira and saves nothing. Kept where only you can read it, never in config.json.",
            )
            .color(t.muted),
        );
    }

    fn feedback(&self, ui: &mut Ui, t: &Palette) {
        if self.settings.jira.is_testing() {
            ui.add_space(theme::ROW_GAP);
            Settings::busy(ui, "Testing Jira…");
        } else if self.settings.jira.is_saving() {
            ui.add_space(theme::ROW_GAP);
            Settings::busy(ui, "Saving Jira login…");
        } else if let Some(result) = &self.settings.jira.result {
            ui.add_space(theme::ROW_GAP);
            let (text, colour) = match result {
                JiraResult::Ok(text) => (text.as_str(), t.green),
                JiraResult::Err(text) => (text.as_str(), t.red),
            };
            ui.label(RichText::new(text).color(colour));
        }
    }
}
