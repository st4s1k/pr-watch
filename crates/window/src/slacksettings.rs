use std::sync::mpsc::Receiver;

use eframe::egui::{RichText, Ui};
use prw_answers::accounts::Accounts;
use prw_answers::slack::SlackAccount;
use prw_ui::controls::{self, Barred, Kind};
use prw_ui::icons::Icon;
use prw_ui::theme::{self, Palette};

use crate::prw::Prw;
use crate::settingrow::SettingRow;
use crate::settings::{Settings, SettingsAsk, SettingsState};
use crate::tokenrow::{TokenField, TokenResult};

pub type SlackResult = TokenResult;

#[derive(Default)]
pub struct SlackState {
    pub token: String,
    pub paste_open: bool,
    pub result: Option<SlackResult>,
    open_url: Option<String>,
    testing: Option<Receiver<Result<String, String>>>,
    saving: Option<Receiver<Result<String, String>>>,
    pkce_starting: Option<Receiver<Result<String, String>>>,
    pkce_cancelling: Option<Receiver<Result<String, String>>>,
}

impl SlackState {
    pub fn is_testing(&self) -> bool {
        self.testing.is_some()
    }

    pub fn is_saving(&self) -> bool {
        self.saving.is_some()
    }

    pub fn is_pkce_busy(&self) -> bool {
        self.pkce_starting.is_some() || self.pkce_cancelling.is_some()
    }

    pub fn is_busy(&self) -> bool {
        self.is_testing() || self.is_saving() || self.is_pkce_busy()
    }

    pub fn start_test(&mut self, token: String, prw: &dyn Prw) {
        if self.is_busy() {
            return;
        }
        self.result = None;
        self.testing = Some(prw.test_slack(token));
    }

    pub fn start_save(&mut self, token: String, prw: &dyn Prw) {
        if self.is_busy() {
            return;
        }
        self.result = None;
        self.saving = Some(prw.save_slack_token(token));
    }

    pub fn start_pkce(&mut self, client_id: String, prw: &dyn Prw) {
        if self.is_busy() {
            return;
        }
        self.result = None;
        self.pkce_starting = Some(prw.start_slack_pkce(client_id));
    }

    pub fn cancel_pkce(&mut self, prw: &dyn Prw) {
        if self.pkce_cancelling.is_some() {
            return;
        }
        self.pkce_cancelling = Some(prw.cancel_slack_pkce());
    }

    pub fn poll(&mut self, accounts: Option<&mut Accounts>) -> bool {
        let mut reread = false;
        if let Some(answer) = TokenResult::poll_slot(&mut self.testing, "Checking Slack access") {
            self.result = Some(TokenResult::from_answer(answer));
        }
        if let Some(answer) = TokenResult::poll_slot(&mut self.saving, "Saving Slack token") {
            let saved = answer.is_ok();
            self.result = Some(TokenResult::from_answer(answer));
            if saved {
                self.token.clear();
                if let Some(acc) = accounts {
                    acc.slack.token_saved = true;
                }
                reread = true;
            }
        }
        if let Some(answer) =
            TokenResult::poll_slot(&mut self.pkce_starting, "Starting Slack sign-in")
        {
            match answer {
                Ok(url) => {
                    if !url.is_empty() {
                        self.open_url = Some(url);
                    }
                    reread = true;
                }
                Err(why) => {
                    self.result = Some(TokenResult::Err(why));
                }
            }
        }
        if TokenResult::poll_slot(&mut self.pkce_cancelling, "Cancelling Slack sign-in").is_some() {
            reread = true;
        }
        reread
    }
}

pub struct SlackSection<'a> {
    pub settings: &'a mut SettingsState,
}

impl SlackSection<'_> {
    pub fn ui(&mut self, ui: &mut Ui, asks: &mut Vec<SettingsAsk>) {
        if let Some(url) = self.settings.slack.open_url.take() {
            prw_ui::weburl::WebUrl::open(ui.ctx(), &url);
        }
        let t = theme::tokens(ui.ctx());
        let Some(slack) = self.settings.accounts.as_ref().map(|a| a.slack.clone()) else {
            return;
        };

        Self::status_row(ui, &slack, t);

        let busy = self.settings.slack.is_busy();
        self.oauth_row(ui, &slack, busy, t, asks);
        self.paste_row(ui, &slack, busy, t, asks);
        self.feedback(ui, t);
        self.polling_fields(ui, &slack, asks);
    }

    fn status_row(ui: &mut Ui, slack: &SlackAccount, t: &Palette) {
        if !slack.unread.is_empty() {
            ui.horizontal_wrapped(|ui| {
                controls::dot(ui, t.muted, false);
                ui.label(RichText::new(&slack.unread).color(t.text));
            });
        } else if slack.signed_in {
            ui.horizontal_wrapped(|ui| {
                controls::dot(ui, t.green, true);
                let line = if slack.user.is_empty() && slack.team.is_empty() {
                    "Connected to Slack".to_string()
                } else {
                    format!("Connected as {} in {}", slack.user, slack.team)
                };
                ui.label(RichText::new(line).color(t.text));
            });
        } else {
            ui.horizontal_wrapped(|ui| {
                controls::dot(ui, t.muted, false);
                ui.label(RichText::new("Slack not connected").color(t.text));
            });
            ui.add_space(theme::ROW_GAP);
            ui.label(
                RichText::new("Read-only Slack mentions and threads stay hidden until enabled.")
                    .color(t.muted),
            );
        }
    }

    fn oauth_row(
        &mut self,
        ui: &mut Ui,
        slack: &SlackAccount,
        busy: bool,
        t: &Palette,
        asks: &mut Vec<SettingsAsk>,
    ) {
        ui.add_space(theme::SECTION_BREAK);
        if let Some(set) = Settings::text_field(
            self.settings,
            ui,
            "slack.client_id",
            "Client ID",
            &slack.client_id,
            "1234567890.1234567890",
            "Your internal Slack app Client ID for browser sign-in.",
        ) {
            asks.push(set);
        }
        ui.add_space(theme::ROW_GAP);
        ui.horizontal_wrapped(|ui| {
            if slack.pkce.running {
                Settings::busy(ui, "Waiting for Slack sign-in…");
                if !slack.pkce.url.is_empty() {
                    controls::web_link(ui, "Open sign-in page ↗", &slack.pkce.url);
                }
                if ui
                    .add_enabled_ui(!busy, |ui| controls::box_button(ui, "Cancel"))
                    .inner
                    .clicked()
                {
                    asks.push(SettingsAsk::CancelSlackPkce);
                }
            } else {
                let sign_in = ui
                    .add_enabled_ui(!busy, |ui| controls::box_button(ui, "Sign in to Slack"))
                    .inner;
                if sign_in.clicked() {
                    let typed = self
                        .settings
                        .drafts
                        .get("slack.client_id")
                        .cloned()
                        .unwrap_or_else(|| slack.client_id.clone());
                    asks.push(SettingsAsk::StartSlackPkce { client_id: typed });
                }
                let check = controls::button_face(
                    Icon::Check.image(theme::ICON),
                    "Check Slack access",
                    Kind::Plain,
                    t,
                );
                if ui.add_enabled(!busy, check).clicked() {
                    asks.push(SettingsAsk::TestSlack {
                        token: self.settings.slack.token.clone(),
                    });
                }
            }
        });
        if !slack.pkce.error.is_empty() {
            ui.add_space(theme::ROW_GAP);
            ui.label(RichText::new(&slack.pkce.error).color(t.red));
        }
    }

    fn paste_row(
        &mut self,
        ui: &mut Ui,
        slack: &SlackAccount,
        busy: bool,
        t: &Palette,
        asks: &mut Vec<SettingsAsk>,
    ) {
        ui.add_space(theme::SECTION_BREAK);
        let toggle = controls::box_button(ui, "Or paste a token");
        if toggle.clicked() {
            self.settings.slack.paste_open = !self.settings.slack.paste_open;
        }
        if !self.settings.slack.paste_open {
            if let Some(note) = slack.token_place.note() {
                ui.add_space(theme::ROW_GAP);
                ui.label(RichText::new(note).color(t.muted));
            }
            return;
        }
        ui.add_space(theme::ROW_GAP);
        let field = TokenField {
            hint: if slack.token_saved {
                "saved (leave empty to keep)"
            } else {
                "xoxp-…"
            },
            busy,
        };
        let room = TokenField::ROW_WIDTH;
        let mut save_clicked = false;
        let row = SettingRow {
            room,
            ..SettingRow::field("Slack user token", "User OAuth token starting with xoxp-.")
        };
        row.show_with_foot(
            ui,
            |ui, label, _| {
                let state = &mut self.settings.slack;
                if field.show_width(ui, &mut state.token, label, room) {
                    state.result = None;
                }
            },
            |ui, ()| {
                save_clicked = ui
                    .add_enabled_ui(!busy, |ui| controls::box_button(ui, "Save"))
                    .inner
                    .clicked();
            },
        );
        if save_clicked {
            asks.push(SettingsAsk::SaveSlackToken {
                token: self.settings.slack.token.clone(),
            });
        }
        if let Some(note) = slack.token_place.note() {
            ui.add_space(theme::ROW_GAP);
            ui.label(RichText::new(note).color(t.muted));
        }
    }

    fn feedback(&self, ui: &mut Ui, t: &Palette) {
        let busy = if self.settings.slack.is_testing() {
            Some("Checking Slack access…")
        } else if self.settings.slack.is_saving() {
            Some("Saving Slack token…")
        } else {
            None
        };
        TokenResult::show_feedback(ui, busy, self.settings.slack.result.as_ref(), t);
    }

    fn polling_fields(&mut self, ui: &mut Ui, slack: &SlackAccount, asks: &mut Vec<SettingsAsk>) {
        ui.add_space(theme::SECTION_BREAK);
        SettingRow::field(
            "Read Slack",
            "Poll watched channels, direct messages, and mentions.",
        )
        .show(
            ui,
            |_| {},
            |ui, label, _| {
                let mut on = self
                    .settings
                    .drafts
                    .get("slack.on")
                    .map_or(slack.on, |v| v == "true");
                if ui.checkbox(&mut on, "").labelled_by(label).changed() {
                    asks.push(SettingsAsk::Set {
                        key: "slack.on".into(),
                        value: on.to_string(),
                    });
                }
            },
        );
        ui.add_space(theme::SECTION_BREAK);
        let saved_channels = slack.channels.join(", ");
        if let Some(set) = Settings::text_field(
            self.settings,
            ui,
            "slack.channels",
            "Watched channels",
            &saved_channels,
            "build, releases",
            "Comma-separated channel names or IDs. Direct messages are always read when on.",
        ) {
            asks.push(set);
        }
        ui.add_space(theme::SECTION_BREAK);
        let saved_interval = slack.interval.max(60).to_string();
        let shown = self
            .settings
            .drafts
            .get("slack.interval")
            .map_or(saved_interval.as_str(), String::as_str)
            .to_string();
        let choices = Self::interval_choices(slack, &shown);
        let current_label = choices
            .iter()
            .find(|[secs, _]| secs == &shown)
            .map_or(shown.as_str(), |[_, words]| words.as_str());
        let options: Vec<&str> = choices.iter().map(|[_, words]| words.as_str()).collect();
        SettingRow::field("Read Slack every", "How often PR Watch reads Slack.").show(
            ui,
            |_| {},
            |ui, _, _| {
                if let Some(picked) = controls::dropdown_with(
                    ui,
                    "Read Slack every",
                    current_label,
                    &options,
                    &[],
                    None,
                    &Barred::default(),
                ) {
                    if let Some([value, _]) = choices.iter().find(|[_, words]| *words == picked) {
                        if value != &shown {
                            asks.push(SettingsAsk::Set {
                                key: "slack.interval".into(),
                                value: value.clone(),
                            });
                        }
                    }
                }
            },
        );
    }

    fn interval_choices(slack: &SlackAccount, shown: &str) -> Vec<[String; 2]> {
        if !slack.interval_choices.is_empty() {
            return slack.interval_choices.clone();
        }
        let mut choices: Vec<[String; 2]> = [
            ("60", "1 min"),
            ("300", "5 min"),
            ("900", "15 min"),
            ("1800", "30 min"),
            ("3600", "1 h"),
        ]
        .into_iter()
        .map(|(secs, label)| [secs.into(), label.into()])
        .collect();
        if let Ok(secs) = shown.parse::<u64>() {
            if !choices.iter().any(|[v, _]| v == shown) {
                let label = if secs.is_multiple_of(3600) {
                    format!("{} h", secs / 3600)
                } else if secs.is_multiple_of(60) {
                    format!("{} min", secs / 60)
                } else {
                    format!("{secs} s")
                };
                choices.push([shown.to_string(), label]);
            }
        }
        choices
    }
}
