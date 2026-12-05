use eframe::egui::{RichText, Ui};
use egui_extras::Column;
use prw_core::cli::providerrule::ProviderRule;
use prw_core::cli::Cli;
use prw_ui::controls::{self, Barred};
use prw_ui::tables::TableParts;
use prw_ui::theme;
use prw_ui::widgets;

use crate::settings::{SettingsAsk, SettingsState};
use crate::toolparts;

const SESSIONS: [&str; 6] = ["any session", "review", "fix", "plan", "build", "chat"];

fn pick(ui: &mut Ui, id: &str, shown: &str, options: &[&str]) -> Option<String> {
    controls::dropdown_with(
        ui,
        id,
        shown,
        options,
        &[],
        None,
        &Barred::default(),
        |ui, rect, open| widgets::caret(ui, rect.center(), open),
    )
}

pub struct ProviderRulesSection<'a> {
    pub settings: &'a mut SettingsState,
    pub claude_signed_in: bool,
    pub agy_signed_in: bool,
}

impl ProviderRulesSection<'_> {
    pub fn has_rules(settings: &SettingsState) -> bool {
        let saved_raw = settings.saved_value("sessions.provider_rules");
        let rules: Vec<ProviderRule> = settings
            .drafts
            .get("sessions.provider_rules")
            .and_then(|s| serde_json::from_str(s).ok())
            .or_else(|| serde_json::from_str(saved_raw).ok())
            .unwrap_or_default();
        !rules.is_empty()
    }

    pub fn ui(&mut self, ui: &mut Ui, asks: &mut Vec<SettingsAsk>) {
        let t = theme::tokens(ui.ctx());
        let saved_raw = self
            .settings
            .saved_value("sessions.provider_rules")
            .to_string();
        let mut rules: Vec<ProviderRule> = self
            .settings
            .drafts
            .get("sessions.provider_rules")
            .and_then(|s| serde_json::from_str(s).ok())
            .or_else(|| serde_json::from_str(&saved_raw).ok())
            .unwrap_or_default();

        let both_signed_in = self.claude_signed_in && self.agy_signed_in;
        if !both_signed_in && rules.is_empty() {
            return;
        }

        ui.add_space(theme::KIT_SECTION_GAP);
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("Rules")
                    .font(theme::semibold(theme::BODY))
                    .color(t.text),
            );
            ui.label(RichText::new("· the most specific one wins").color(t.muted));
        });
        ui.add_space(theme::ROW_GAP);

        let validation = ProviderRule::validate(&rules);
        let mut changed = false;
        let mut remove_at: Option<usize> = None;

        if rules.is_empty() {
            ui.label(RichText::new("No rules. Every session runs on the default.").color(t.muted));
        } else {
            let (claude_models, agy_models) = self.settings.provider_models();
            let mut signed_in_choices: Vec<&'static str> = Vec::new();
            if self.claude_signed_in {
                signed_in_choices.push(Cli::Claude.name());
            }
            if self.agy_signed_in {
                signed_in_choices.push(Cli::Agy.name());
            }
            if signed_in_choices.is_empty() {
                signed_in_choices.push(Cli::Claude.name());
                signed_in_choices.push(Cli::Agy.name());
            }

            TableParts::inset(ui, |ui| {
                TableParts::builder(ui, "provider_rules")
                    .column(Column::auto().at_least(theme::KIT_CHIP_SIZE.x))
                    .column(Column::auto().at_least(theme::KIT_CHIP_SIZE.x))
                    .column(Column::auto().at_least(theme::KIT_CHIP_SIZE.x))
                    .column(Column::auto().at_least(theme::KIT_TABLE_COL))
                    .column(Column::auto().at_least(theme::KIT_TABLE_COL))
                    .column(Column::auto().at_least(theme::KIT_CHIP_SIZE.x))
                    .column(Column::auto().at_least(theme::ICON_BUTTON.x))
                    .header(TableParts::HEAD_HIGH, |mut header| {
                        for name in [
                            "Repo", "Author", "Session", "Runs on", "Model", "Effort", "",
                        ] {
                            header.col(|ui| {
                                TableParts::head_cell(ui);
                                ui.label(RichText::new(name).color(t.muted));
                            });
                        }
                    })
                    .body(|mut body| {
                        for (idx, rule) in rules.iter_mut().enumerate() {
                            let is_lit = validation.as_ref().is_err_and(|(bad, _)| *bad == idx);
                            let cli = rule.provider().unwrap_or(Cli::Claude);
                            let cli_signed_in = match cli {
                                Cli::Claude => self.claude_signed_in,
                                Cli::Agy => self.agy_signed_in,
                            };
                            let catalog = match cli {
                                Cli::Claude => &claude_models,
                                Cli::Agy => &agy_models,
                            };
                            let row_num = idx + 1;
                            body.row(TableParts::ROW_HIGH, |mut row| {
                                row.col(|ui| {
                                    let saved = if ProviderRule::is_any(&rule.repo) {
                                        ""
                                    } else {
                                        rule.repo.as_str()
                                    };
                                    let key = format!("provider_rule:{idx}:repo");
                                    if let Some(val) = toolparts::typed(
                                        ui,
                                        &mut self.settings.drafts,
                                        &key,
                                        saved,
                                        "any repo",
                                        &format!("Repo of rule {row_num}"),
                                        theme::KIT_CHIP_SIZE.x,
                                    ) {
                                        rule.repo = if val.is_empty() || val == "any repo" {
                                            "any".into()
                                        } else {
                                            val
                                        };
                                        self.settings.drafts.remove(&key);
                                        changed = true;
                                    }
                                });
                                row.col(|ui| {
                                    let saved = if ProviderRule::is_any(&rule.author) {
                                        ""
                                    } else {
                                        rule.author.as_str()
                                    };
                                    let key = format!("provider_rule:{idx}:author");
                                    if let Some(val) = toolparts::typed(
                                        ui,
                                        &mut self.settings.drafts,
                                        &key,
                                        saved,
                                        "any author",
                                        &format!("Author of rule {row_num}"),
                                        theme::KIT_CHIP_SIZE.x,
                                    ) {
                                        rule.author = if val.is_empty() || val == "any author" {
                                            "any".into()
                                        } else {
                                            val
                                        };
                                        self.settings.drafts.remove(&key);
                                        changed = true;
                                    }
                                });
                                row.col(|ui| {
                                    let current = if ProviderRule::is_any(&rule.session) {
                                        "any session"
                                    } else {
                                        rule.session.as_str()
                                    };
                                    if let Some(picked) =
                                        pick(ui, &format!("rule_session_{idx}"), current, &SESSIONS)
                                    {
                                        rule.session = if picked == "any session" {
                                            "any".into()
                                        } else {
                                            picked
                                        };
                                        changed = true;
                                    }
                                });
                                row.col(|ui| {
                                    if let Some(picked) = pick(
                                        ui,
                                        &format!("rule_cli_{idx}"),
                                        cli.name(),
                                        &signed_in_choices,
                                    ) {
                                        let next_cli = if picked == Cli::Agy.name() {
                                            Cli::Agy
                                        } else {
                                            Cli::Claude
                                        };
                                        rule.cli = next_cli.word().into();
                                        rule.model.clear();
                                        rule.effort.clear();
                                        changed = true;
                                    }
                                });
                                row.col(|ui| {
                                    let mut model_choices: Vec<&str> = vec!["default"];
                                    model_choices
                                        .extend(catalog.list().iter().map(|m| m.name.as_str()));
                                    let current_model = if rule.model.is_empty() {
                                        "default"
                                    } else {
                                        catalog
                                            .list()
                                            .iter()
                                            .find(|m| m.id == rule.model)
                                            .map_or(rule.model.as_str(), |m| m.name.as_str())
                                    };
                                    if let Some(picked) = pick(
                                        ui,
                                        &format!("rule_model_{idx}"),
                                        current_model,
                                        &model_choices,
                                    ) {
                                        rule.model = if picked == "default" {
                                            String::new()
                                        } else {
                                            catalog
                                                .list()
                                                .iter()
                                                .find(|m| m.name == picked)
                                                .map_or(picked, |m| m.id.clone())
                                        };
                                        rule.effort.clear();
                                        changed = true;
                                    }
                                });
                                row.col(|ui| {
                                    let efforts = if rule.model.is_empty() {
                                        Vec::new()
                                    } else {
                                        catalog
                                            .list()
                                            .iter()
                                            .find(|m| m.id == rule.model)
                                            .map(|m| m.efforts.clone())
                                            .unwrap_or_default()
                                    };
                                    if !rule.model.is_empty() && efforts.is_empty() {
                                        ui.label(RichText::new("–").color(t.muted));
                                    } else {
                                        let mut effort_choices: Vec<String> =
                                            vec!["default".into()];
                                        effort_choices.extend(efforts);
                                        let current_effort = if rule.effort.is_empty() {
                                            "default"
                                        } else {
                                            rule.effort.as_str()
                                        };
                                        let refs: Vec<&str> =
                                            effort_choices.iter().map(String::as_str).collect();
                                        if let Some(picked) = pick(
                                            ui,
                                            &format!("rule_effort_{idx}"),
                                            current_effort,
                                            &refs,
                                        ) {
                                            rule.effort = if picked == "default" {
                                                String::new()
                                            } else {
                                                picked
                                            };
                                            changed = true;
                                        }
                                    }
                                });
                                row.col(|ui| {
                                    if !cli_signed_in {
                                        ui.label(RichText::new("⚠ signed out").color(t.amber));
                                    } else if is_lit {
                                        ui.label(RichText::new("already here").color(t.blue));
                                    }
                                    if widgets::link(ui, "×", false).clicked() {
                                        remove_at = Some(idx);
                                    }
                                });
                            });
                        }
                    });
            });
        }

        if let Some(idx) = remove_at {
            rules.remove(idx);
            self.settings
                .drafts
                .retain(|key, _| !key.starts_with("provider_rule:"));
            changed = true;
        }

        if let Err((_, msg)) = &validation {
            ui.add_space(theme::ROW_GAP);
            ui.label(RichText::new(msg).color(t.red));
        }

        if rules.iter().any(|r| {
            r.provider().is_some_and(|c| match c {
                Cli::Claude => !self.claude_signed_in,
                Cli::Agy => !self.agy_signed_in,
            })
        }) {
            ui.add_space(theme::ROW_GAP);
            ui.label(
                RichText::new("These sessions run on the default until you sign in again.")
                    .color(t.amber),
            );
        }

        if both_signed_in {
            ui.add_space(theme::ROW_GAP);
            if widgets::link(ui, "+ Add rule", false).clicked() {
                let saved_default =
                    Cli::parse(self.settings.saved_value("sessions.cli")).unwrap_or(Cli::Claude);
                rules.push(ProviderRule {
                    repo: "any".into(),
                    author: "any".into(),
                    session: "any".into(),
                    cli: saved_default.other().word().into(),
                    model: String::new(),
                    effort: String::new(),
                });
                changed = true;
            }
        }

        if changed {
            if let Ok(json_text) = serde_json::to_string(&rules) {
                self.settings
                    .drafts
                    .insert("sessions.provider_rules".into(), json_text.clone());
                if ProviderRule::validate(&rules).is_ok() {
                    asks.push(SettingsAsk::Set {
                        key: "sessions.provider_rules".into(),
                        value: json_text,
                    });
                }
            }
        }
    }
}
