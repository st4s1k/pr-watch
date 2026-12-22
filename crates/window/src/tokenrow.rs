use crate::prw::Prw;
use crate::reading::Reading;
use crate::settingrow::SettingRow;
use crate::settings::Settings;
use eframe::egui::{RichText, TextEdit, Ui};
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

impl TokenRow<'_> {
    pub fn ui(&mut self, ui: &mut Ui) -> Option<(String, String)> {
        let t = theme::tokens(ui.ctx());
        let busy = self.tokens.is_saving(self.host);
        let changed = if self.main {
            let label = ui.label(
                RichText::new("Token")
                    .font(theme::semibold(theme::BODY))
                    .color(t.text),
            );
            ui.add_space(theme::ROW_GAP);
            ui.add_enabled(
                !busy,
                TextEdit::singleline(self.tokens.draft(self.host))
                    .password(true)
                    .hint_text("Paste a token")
                    .desired_width(theme::KIT_PREVIEW_MIN),
            )
            .labelled_by(label.id)
            .changed()
        } else {
            let help = format!("Personal access token for {}.", self.host);
            let row = SettingRow::field("Token", &help).show(
                ui,
                |_| {},
                |ui, label_id, _| {
                    ui.add_enabled(
                        !busy,
                        TextEdit::singleline(self.tokens.draft(self.host))
                            .password(true)
                            .hint_text("Paste a token")
                            .desired_width(theme::KIT_PREVIEW_MIN),
                    )
                    .labelled_by(label_id)
                    .changed()
                },
            );
            row.control
        };
        if changed {
            self.tokens.results.remove(self.host);
        }
        if let Some(note) = self.place.note() {
            ui.add_space(theme::ROW_GAP);
            ui.label(RichText::new(note).color(t.muted));
        }
        ui.add_space(theme::ROW_GAP);
        let mut pressed = None;
        ui.horizontal_wrapped(|ui| {
            let save = ui
                .add_enabled_ui(!busy, |ui| {
                    if self.main {
                        widgets::main_button(ui, "Save")
                    } else {
                        controls::box_button(ui, "Save")
                    }
                })
                .inner;
            if save.clicked() {
                pressed = Some((self.host.to_string(), self.tokens.draft(self.host).clone()));
            }
            if !self.page.is_empty() {
                controls::web_link(ui, "Create a token ↗", self.page);
            }
        });
        if !self.page.is_empty() {
            ui.add_space(theme::ROW_GAP);
            ui.label(
                RichText::new(
                    "The link pre-ticks the scopes PR Watch needs; pick an expiration and generate the token.",
                )
                .color(t.muted),
            );
        }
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
        pressed
    }
}
