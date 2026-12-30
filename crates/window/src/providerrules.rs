use eframe::egui::{RichText, Ui};
use egui_extras::{Column, TableRow};
use prw_core::cli::models::Models;
use prw_core::cli::providerrule::ProviderRule;
use prw_core::cli::savedrule::SavedRule;
use prw_core::cli::Cli;
use prw_core::session::Kind;
use prw_ui::icons::Icon;
use prw_ui::tables::TableParts;
use prw_ui::theme;
use prw_ui::widgets;
use serde_json::Value;

use crate::settings::{SettingsAsk, SettingsState};
use crate::toolparts;

const KEY: &str = "sessions.provider_rules";

struct RowLook<'a> {
    claude_signed_in: bool,
    agy_signed_in: bool,
    signed_in_choices: &'a [&'static str],
    claude_models: &'a Models,
    agy_models: &'a Models,
    lit_row: Option<usize>,
    show_executor: bool,
}

impl<'a> RowLook<'a> {
    fn catalog(&self, cli: Cli) -> &'a Models {
        match cli {
            Cli::Claude => self.claude_models,
            Cli::Agy => self.agy_models,
        }
    }
}

#[derive(Default)]
struct RowOutcome {
    changed: bool,
    remove: bool,
}

pub struct ProviderRulesSection<'a> {
    pub settings: &'a mut SettingsState,
    pub claude_signed_in: bool,
    pub agy_signed_in: bool,
}

impl ProviderRulesSection<'_> {
    pub fn has_rules(settings: &SettingsState) -> bool {
        !Self::rules(settings).is_empty()
    }

    fn saved(settings: &SettingsState) -> Value {
        serde_json::from_str(settings.saved_value(KEY).as_ref()).unwrap_or_default()
    }

    fn rules(settings: &SettingsState) -> Vec<ProviderRule> {
        settings
            .drafts
            .get(KEY)
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or_else(|| ProviderRule::read(&Self::saved(settings)))
    }

    fn unreadable_line(settings: &SettingsState) -> Option<String> {
        if settings.drafts.contains_key(KEY) {
            return None;
        }
        match SavedRule::unreadable(&Self::saved(settings)) {
            0 => None,
            1 => Some("1 rule could not be read and is not used.".into()),
            count => Some(format!("{count} rules could not be read and are not used.")),
        }
    }

    fn draw_row(
        row: &mut TableRow<'_, '_>,
        idx: usize,
        rule: &mut ProviderRule,
        choices: &[Kind],
        look: &RowLook<'_>,
    ) -> RowOutcome {
        let mut outcome = RowOutcome::default();
        let cli = rule.provider().unwrap_or(Cli::Claude);
        let cli_signed_in = match cli {
            Cli::Claude => look.claude_signed_in,
            Cli::Agy => look.agy_signed_in,
        };
        let catalog = look.catalog(cli);
        row.col(|ui| {
            let current = rule.kind().map_or("Pick a session", Kind::label);
            let labels: Vec<&'static str> = choices.iter().copied().map(Kind::label).collect();
            if let Some(picked) =
                toolparts::pick(ui, &format!("rule_session_{idx}"), current, &labels)
            {
                if let Some(kind) = Kind::STARTED.into_iter().find(|k| k.label() == picked) {
                    rule.session = kind.word().into();
                    outcome.changed = true;
                }
            }
        });
        row.col(|ui| {
            if let Some(picked) = toolparts::pick(
                ui,
                &format!("rule_cli_{idx}"),
                cli.name(),
                look.signed_in_choices,
            ) {
                let next_cli = if picked == Cli::Agy.name() {
                    Cli::Agy
                } else {
                    Cli::Claude
                };
                rule.cli = next_cli.word().into();
                rule.model.clear();
                rule.effort.clear();
                rule.executor.clear();
                outcome.changed = true;
            }
        });
        row.col(|ui| {
            let mut model_choices: Vec<&str> = vec!["default"];
            model_choices.extend(catalog.list().iter().map(|m| m.name.as_str()));
            let current_model = if rule.model.is_empty() {
                "default"
            } else {
                catalog
                    .list()
                    .iter()
                    .find(|m| m.id == rule.model)
                    .map_or(rule.model.as_str(), |m| m.name.as_str())
            };
            if let Some(picked) = toolparts::pick(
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
                if !catalog.has_orchestrator(&rule.model) {
                    rule.executor.clear();
                }
                outcome.changed = true;
            }
        });
        row.col(|ui| outcome.changed |= Self::effort_cell(ui, idx, rule, catalog));
        if look.show_executor {
            row.col(|ui| outcome.changed |= Self::executor_cell(ui, idx, rule, catalog));
        }
        row.col(|ui| {
            let t = theme::tokens(ui.ctx());
            let is_lit = look.lit_row == Some(idx);
            if !cli_signed_in {
                ui.label(RichText::new("⚠ signed out").color(t.amber));
            } else if is_lit && rule.kind().is_some() {
                ui.label(RichText::new("already here").color(t.blue));
            }
        });
        row.col(|ui| {
            let name = format!("Remove provider rule {}", idx + 1);
            if widgets::icon_button(ui, Icon::Cross, &name, false).clicked() {
                outcome.remove = true;
            }
        });
        outcome
    }

    fn effort_cell(ui: &mut Ui, idx: usize, rule: &mut ProviderRule, catalog: &Models) -> bool {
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
            let t = theme::tokens(ui.ctx());
            ui.add_space(ui.spacing().button_padding.x);
            ui.label(RichText::new("–").color(t.muted));
            return false;
        }
        let mut effort_choices: Vec<String> = vec!["default".into()];
        effort_choices.extend(efforts);
        let current_effort = if rule.effort.is_empty() {
            "default"
        } else {
            rule.effort.as_str()
        };
        let refs: Vec<&str> = effort_choices.iter().map(String::as_str).collect();
        if let Some(picked) =
            toolparts::pick(ui, &format!("rule_effort_{idx}"), current_effort, &refs)
        {
            rule.effort = if picked == "default" {
                String::new()
            } else {
                picked
            };
            return true;
        }
        false
    }

    fn executor_cell(ui: &mut Ui, idx: usize, rule: &mut ProviderRule, catalog: &Models) -> bool {
        if !catalog.has_orchestrator(&rule.model) {
            let t = theme::tokens(ui.ctx());
            ui.add_space(ui.spacing().button_padding.x);
            ui.label(RichText::new("–").color(t.muted));
            return false;
        }
        let choices = catalog.executor_choices();
        let default_id =
            Models::default_executor_for(&rule.model).unwrap_or(Models::DEFAULT_EXECUTOR);
        let current_id =
            if !rule.executor.is_empty() && choices.iter().any(|(id, _)| id == &rule.executor) {
                rule.executor.as_str()
            } else {
                default_id
            };
        let current_name = choices
            .iter()
            .find(|(id, _)| id == current_id)
            .map_or(current_id, |(_, name)| name.as_str());
        let labels: Vec<&str> = choices.iter().map(|(_, name)| name.as_str()).collect();
        if let Some(picked) =
            toolparts::pick(ui, &format!("rule_executor_{idx}"), current_name, &labels)
        {
            rule.executor = choices
                .iter()
                .find(|(_, name)| name == &picked)
                .map_or(picked, |(id, _)| id.clone());
            return true;
        }
        false
    }

    fn notes(
        &self,
        ui: &mut Ui,
        rules: &[ProviderRule],
        refused: Option<&str>,
        unreadable: Option<&str>,
    ) {
        let t = theme::tokens(ui.ctx());
        let signed_out = rules
            .iter()
            .filter_map(ProviderRule::provider)
            .any(|cli| match cli {
                Cli::Claude => !self.claude_signed_in,
                Cli::Agy => !self.agy_signed_in,
            })
            .then_some("These sessions run on the default until you sign in again.");
        for (words, color) in [
            (refused, t.red),
            (signed_out, t.amber),
            (unreadable, t.amber),
        ] {
            if let Some(words) = words {
                ui.add_space(theme::ROW_GAP);
                ui.label(RichText::new(words).color(color));
            }
        }
    }

    fn rules_table(
        &self,
        ui: &mut Ui,
        rules: &mut [ProviderRule],
        lit_row: Option<usize>,
    ) -> (bool, Option<usize>) {
        let t = theme::tokens(ui.ctx());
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
        let row_choices: Vec<Vec<Kind>> = (0..rules.len())
            .map(|idx| ProviderRule::choices_for(rules, idx))
            .collect();
        let mut look = RowLook {
            claude_signed_in: self.claude_signed_in,
            agy_signed_in: self.agy_signed_in,
            signed_in_choices: &signed_in_choices,
            claude_models: &claude_models,
            agy_models: &agy_models,
            lit_row,
            show_executor: false,
        };
        look.show_executor = rules.iter().any(|rule| {
            look.catalog(rule.provider().unwrap_or(Cli::Claude))
                .has_orchestrator(&rule.model)
        });
        let (mut changed, mut remove_at) = (false, None);
        toolparts::sideways(ui, "provider rules", theme::NO_GAP, |ui| {
            let mut table = TableParts::builder(ui, "provider_rules")
                .column(Column::auto().at_least(theme::KIT_CHIP_SIZE.x))
                .column(Column::auto().at_least(theme::KIT_TABLE_COL))
                .column(Column::auto().at_least(theme::KIT_TABLE_COL))
                .column(Column::auto().at_least(theme::KIT_CHIP_SIZE.x));
            if look.show_executor {
                table = table.column(Column::auto().at_least(theme::KIT_TABLE_COL));
            }
            let heads: &[&str] = if look.show_executor {
                &["Session", "Runs on", "Model", "Effort", "Executor", "", ""]
            } else {
                &["Session", "Runs on", "Model", "Effort", "", ""]
            };
            table
                .column(Column::auto())
                .column(Column::auto().at_least(theme::ICON_BUTTON.x))
                .header(TableParts::HEAD_HIGH, |mut header| {
                    for name in heads {
                        header.col(|ui| {
                            TableParts::head_cell(ui);
                            ui.add_space(ui.spacing().button_padding.x);
                            ui.label(RichText::new(*name).color(t.muted));
                        });
                    }
                })
                .body(|mut body| {
                    for (idx, (rule, choices)) in rules.iter_mut().zip(&row_choices).enumerate() {
                        body.row(TableParts::ROW_HIGH, |mut row| {
                            let outcome = Self::draw_row(&mut row, idx, rule, choices, &look);
                            changed |= outcome.changed;
                            if outcome.remove {
                                remove_at = Some(idx);
                            }
                        });
                    }
                });
        });
        (changed, remove_at)
    }

    pub fn ui(&mut self, ui: &mut Ui, asks: &mut Vec<SettingsAsk>) {
        let t = theme::tokens(ui.ctx());
        let mut rules = Self::rules(self.settings);
        let unreadable_line = Self::unreadable_line(self.settings);

        let both_signed_in = self.claude_signed_in && self.agy_signed_in;
        if !both_signed_in && rules.is_empty() && unreadable_line.is_none() {
            return;
        }

        ui.add_space(theme::SECTION_BREAK);
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("Rules")
                    .font(theme::semibold(theme::BODY))
                    .color(t.text),
            );
            ui.label(RichText::new("· by session kind").color(t.muted));
        });
        ui.add_space(theme::ROW_GAP);

        let validation = ProviderRule::validate(&rules);
        let lit_row = validation.as_ref().err().map(|(bad, _)| *bad);
        let (mut changed, remove_at) = if rules.is_empty() {
            ui.label(RichText::new("No rules. Every session runs on the default.").color(t.muted));
            (false, None)
        } else {
            self.rules_table(ui, &mut rules, lit_row)
        };

        if let Some(idx) = remove_at {
            rules.remove(idx);
            changed = true;
        }

        let refused = validation.as_ref().err().map(|(_, why)| why.as_str());
        self.notes(ui, &rules, refused, unreadable_line.as_deref());

        let available = ProviderRule::available_kinds(&rules);
        if both_signed_in && !available.is_empty() {
            ui.add_space(theme::ROW_GAP);
            let available_labels: Vec<&'static str> =
                available.iter().copied().map(Kind::label).collect();
            if let Some(picked) =
                toolparts::pick_face(ui, "+ Add rule", "", "+ Add rule", &available_labels)
            {
                if let Some(kind) = Kind::STARTED.into_iter().find(|k| k.label() == picked) {
                    let saved_default =
                        Cli::parse(self.settings.saved_value("sessions.cli").as_ref())
                            .unwrap_or(Cli::Claude);
                    rules.push(ProviderRule {
                        session: kind.word().into(),
                        cli: saved_default.other().word().into(),
                        model: String::new(),
                        effort: String::new(),
                        executor: String::new(),
                    });
                    changed = true;
                }
            }
        }

        if changed {
            if let Ok(json_text) = serde_json::to_string(&rules) {
                self.settings.drafts.insert(KEY.into(), json_text.clone());
                if ProviderRule::validate(&rules).is_ok() {
                    asks.push(SettingsAsk::Set {
                        key: KEY.into(),
                        value: json_text,
                    });
                }
            }
        }
    }
}
