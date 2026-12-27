use crate::accounts::{Accounts, JiraAccount};
use crate::prw::Prw;
use crate::reading::Reading;
use crate::settingrow::SettingRow;
use crate::settings::{Settings, SettingsAsk, SettingsState};
use crate::tokenrow::TokenField;
use eframe::egui::{RichText, Ui};
use prw_ui::controls::{self, Kind};
use prw_ui::icons::Icon;
use prw_ui::theme::{self, Palette};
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

        ui.add_space(theme::SECTION_BREAK);
        if let Some(set) = Settings::text_field(
            self.settings,
            ui,
            "jira_site",
            "Site",
            &jira.site,
            "https://acme.atlassian.net",
            "Your Jira address.",
        ) {
            asks.push(set);
        }

        let busy = self.settings.jira.is_busy();
        self.email_field(ui, &jira, busy);
        self.token_row(ui, &jira, busy, asks);
        self.feedback(ui, t);

        ui.add_space(theme::SECTION_BREAK);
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
        if !jira.unread.is_empty() {
            ui.horizontal_wrapped(|ui| {
                controls::dot(ui, t.muted, false);
                ui.label(RichText::new(&jira.unread).color(t.text));
            });
        } else if jira.signed_in {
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
                RichText::new("Tickets stay hidden until you sign in to Jira.").color(t.muted),
            );
        }
    }

    fn email_field(&mut self, ui: &mut Ui, jira: &JiraAccount, busy: bool) {
        ui.add_space(theme::SECTION_BREAK);
        SettingRow::field("Work email", "The email address you sign in to Jira with.").show(
            ui,
            |_| {},
            |ui, email_label_id, _| {
                let mut email = self
                    .settings
                    .jira
                    .email_draft
                    .clone()
                    .unwrap_or_else(|| jira.email.clone());
                let width = theme::KIT_PREVIEW_MIN.min(ui.available_width());
                let email_res = ui
                    .add_enabled(
                        !busy,
                        prw_ui::controls::field(&mut email)
                            .hint_text("you@your-company.com")
                            .desired_width(width),
                    )
                    .labelled_by(email_label_id);
                if email_res.changed() {
                    self.settings.jira.email_draft = Some(email);
                    self.settings.jira.result = None;
                }
            },
        );
    }

    fn token_row(
        &mut self,
        ui: &mut Ui,
        jira: &JiraAccount,
        busy: bool,
        asks: &mut Vec<SettingsAsk>,
    ) {
        let t = theme::tokens(ui.ctx());
        ui.add_space(theme::SECTION_BREAK);
        let field = TokenField {
            hint: if jira.token_saved {
                "saved (leave empty to keep)"
            } else {
                TokenField::PASTE
            },
            busy,
        };
        let room = TokenField::ROW_WIDTH;
        let mut pressed = None;
        let row = SettingRow {
            room,
            ..SettingRow::field("API token", "Atlassian API token for Jira access.")
        };
        row.show_with_foot(
            ui,
            |ui, label, _| {
                let state = &mut self.settings.jira;
                if field.show_width(ui, &mut state.token, label, room) {
                    state.result = None;
                }
            },
            |ui, ()| pressed = JiraPress::buttons(ui, busy),
        );
        asks.extend(pressed.map(|press| self.ask(press, jira)));
        if let Some(note) = jira.token_place.note() {
            ui.add_space(theme::ROW_GAP);
            ui.label(RichText::new(note).color(t.muted));
        }
        ui.add_space(theme::ROW_GAP);
        ui.label(
            RichText::new("Made on Atlassian's token page. Test asks Jira and saves nothing.")
                .color(t.muted),
        );
    }

    fn ask(&self, press: JiraPress, jira: &JiraAccount) -> SettingsAsk {
        let state = &self.settings.jira;
        let email = state.email_draft.as_ref().unwrap_or(&jira.email).clone();
        let token = state.token.clone();
        match press {
            JiraPress::Test => {
                let typed = self.settings.drafts.get("jira_site");
                SettingsAsk::TestJira {
                    site: typed.unwrap_or(&jira.site).clone(),
                    email,
                    token,
                }
            }
            JiraPress::Save => SettingsAsk::SaveJiraLogin { email, token },
        }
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum JiraPress {
    Test,
    Save,
}

impl JiraPress {
    fn buttons(ui: &mut Ui, busy: bool) -> Option<Self> {
        let t = theme::tokens(ui.ctx());
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = theme::ROW_GAP;
            let pressed = ui
                .horizontal(|ui| {
                    let test = controls::button_face(
                        Icon::Check.image(theme::ICON),
                        "Test",
                        Kind::Plain,
                        t,
                    );
                    let test = ui.add_enabled(!busy, test).clicked();
                    let save = ui
                        .add_enabled_ui(!busy, |ui| controls::box_button(ui, "Save"))
                        .inner
                        .clicked();
                    match (test, save) {
                        (true, _) => Some(JiraPress::Test),
                        (_, true) => Some(JiraPress::Save),
                        _ => None,
                    }
                })
                .inner;
            controls::web_link(
                ui,
                "Create a token ↗",
                "https://id.atlassian.com/manage-profile/security/api-tokens",
            );
            pressed
        })
        .inner
    }
}
