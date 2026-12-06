use crate::accounts::Login;
use crate::claudesection::ClaudeSection;
use crate::fields::{FieldKind, FieldPart, FieldSetting};
use crate::folds::Folds;
use crate::phonesection::PhoneSection;
use crate::presetsection::PresetsSection;
use crate::providerrules::ProviderRulesSection;
use crate::reposection::ReposSection;
use crate::rulesection::RulesSection;
use crate::settings::{SettingsAsk, SettingsState};
use crate::signinbox::SignInBox;
use crate::statusessection::StatusesSection;
use crate::tools::{ToolAsk, ToolKey};
use eframe::egui::{Label, RichText, Sense, Ui};
use egui_extras::Column;
use prw_ui::controls::{self, Barred};
use prw_ui::tables::TableParts;
use prw_ui::theme;
use prw_ui::widgets::{self, FoldNote};
use std::borrow::Cow;

pub struct FieldsSection<'a> {
    pub settings: &'a mut SettingsState,
    pub folds: &'a mut Folds,
    pub key: &'static str,
}

impl FieldsSection<'_> {
    pub fn ui(&mut self, ui: &mut Ui, asks: &mut Vec<SettingsAsk>) {
        crate::profile_fn!();
        let Some(fields) = self.settings.fields.answer.clone() else {
            return;
        };
        let all = fields.section(self.key);
        let finding = !self.settings.find.trim().is_empty();
        if all.is_empty() && finding {
            let t = theme::tokens(ui.ctx());
            let find = self.settings.find.trim();
            ui.label(RichText::new(format!("No setting here matches “{find}”.")).color(t.muted));
            return;
        }
        let (plain, advanced): (Vec<_>, Vec<_>) = all.iter().partition(|s| !s.advanced);
        let accounts = self.settings.accounts.as_ref().map(|acc| {
            (
                acc.provider.claude.signed_in,
                acc.provider.agy.as_ref().is_some_and(|a| a.signed_in),
            )
        });
        let single_provider = accounts.is_some_and(|(c, a)| !(c && a));
        let has_rules = self.key == "claude" && ProviderRulesSection::has_rules(self.settings);
        let plain: Vec<_> = if self.key == "claude" {
            plain
                .into_iter()
                .filter(|s| {
                    !s.parts.iter().any(|p| {
                        p.key == "sessions.provider_rules"
                            || (single_provider
                                && (p.key == "sessions.cli" || p.key == "sessions.usage_fallback"))
                    })
                })
                .collect()
        } else {
            plain
        };
        if self.key == "claude" {
            self.provider_status(ui, !has_rules, asks);
            let (provider_fields, other_fields): (Vec<_>, Vec<_>) =
                plain.into_iter().partition(|s| {
                    s.parts
                        .iter()
                        .any(|p| p.key == "sessions.cli" || p.key == "sessions.usage_fallback")
                });
            self.list(ui, &provider_fields, asks);
            let (claude_in, agy_in) = accounts.unwrap_or((true, true));
            ProviderRulesSection {
                settings: self.settings,
                claude_signed_in: claude_in,
                agy_signed_in: agy_in,
            }
            .ui(ui, asks);
            self.list(ui, &other_fields, asks);
        } else {
            self.list(ui, &plain, asks);
        }
        if advanced.is_empty() {
            return;
        }
        ui.add_space(theme::KIT_SECTION_GAP);
        let fold = Folds::advanced(self.key);
        let was = self.folds.open(&fold, false) || finding;
        let mut open = was;
        widgets::fold_header(ui, "Advanced", "", FoldNote::default(), None, &mut open);
        if open != was && !finding {
            self.folds.keep(&fold, open);
        }
        if open {
            self.list(ui, &advanced, asks);
        }
    }

    fn sign_in_provider_row(
        &mut self,
        ui: &mut Ui,
        target: &str,
        name: &str,
        login: &Login,
        fallback_why: &str,
        asks: &mut Vec<SettingsAsk>,
    ) {
        let t = theme::tokens(ui.ctx());
        let signing_in = self.settings.row_signing_in(target, login.sign_in.as_ref());
        let failure = self.settings.row_failure(target, login.sign_in.as_ref());
        ui.horizontal_wrapped(|ui| {
            let colour = if login.signed_in { t.green } else { t.red };
            controls::dot(ui, colour, true);
            ui.label(
                RichText::new(name)
                    .font(theme::semibold(theme::BODY))
                    .color(t.text),
            );
            if login.signed_in {
                ui.label(RichText::new(login.account_shown()).color(t.text));
            } else {
                let why = if login.why.is_empty() {
                    fallback_why
                } else {
                    login.why.as_str()
                };
                ui.label(RichText::new(why).color(t.red));
                SignInBox::show_button(ui, target, signing_in, failure.is_some(), asks);
            }
        });
        if !login.signed_in {
            if let Some(sign_in) = login.sign_in.as_ref().filter(|s| s.running()) {
                SignInBox {
                    target,
                    name,
                    sign_in,
                    settings: self.settings,
                }
                .ui(ui, asks);
            } else if let Some(why) = failure {
                ui.add_space(theme::ROW_GAP);
                ui.label(RichText::new(why).color(t.red));
            }
        }
    }

    fn hint_provider_row(ui: &mut Ui, name: &str, login: &Login, fallback_why: &str, hint: &str) {
        let t = theme::tokens(ui.ctx());
        ui.horizontal_wrapped(|ui| {
            let colour = if login.signed_in { t.green } else { t.red };
            controls::dot(ui, colour, true);
            ui.label(
                RichText::new(name)
                    .font(theme::semibold(theme::BODY))
                    .color(t.text),
            );
            if login.signed_in {
                ui.label(RichText::new(login.account_shown()).color(t.text));
            } else {
                let why = if login.why.is_empty() {
                    fallback_why
                } else {
                    login.why.as_str()
                };
                ui.label(RichText::new(why).color(t.red));
            }
        });
        if !login.signed_in {
            ui.add_space(theme::ROW_GAP);
            ui.label(RichText::new(hint).color(t.muted));
        }
    }

    fn provider_status(&mut self, ui: &mut Ui, show_line: bool, asks: &mut Vec<SettingsAsk>) {
        let Some(provider) = self.settings.accounts.as_ref().map(|a| a.provider.clone()) else {
            return;
        };
        let t = theme::tokens(ui.ctx());
        self.sign_in_provider_row(
            ui,
            "claude",
            "Claude Code",
            &provider.claude,
            "Not signed in",
            asks,
        );
        if let Some(agy) = &provider.agy {
            ui.add_space(theme::ROW_GAP);
            Self::hint_provider_row(
                ui,
                "Antigravity",
                agy,
                "Not signed in",
                &format!(
                    "Run {} in a terminal.",
                    prw_core::cli::Cli::Agy.sign_in_command_text()
                ),
            );
        }
        let claude_in = provider.claude.signed_in;
        let agy_in = provider.agy.as_ref().is_some_and(|a| a.signed_in);
        if show_line && !(claude_in && agy_in) {
            let line = match (claude_in, agy_in) {
                (true, false) => "New sessions run on Claude Code.",
                (false, true) => "New sessions run on Antigravity.",
                (false, false) => "Sign in to Claude Code or Antigravity to start sessions.",
                (true, true) => "",
            };
            if !line.is_empty() {
                ui.add_space(theme::ROW_GAP);
                ui.label(RichText::new(line).color(t.muted));
            }
        }
    }

    fn list(&mut self, ui: &mut Ui, settings: &[&FieldSetting], asks: &mut Vec<SettingsAsk>) {
        let t = theme::tokens(ui.ctx());
        for setting in settings {
            ui.add_space(theme::KIT_SECTION_GAP);
            if !setting.group.is_empty() {
                ui.add_space(theme::ROW_GAP);
                let (line, _) = ui.allocate_exact_size(
                    eframe::egui::vec2(ui.available_width(), theme::KIT_STROKE),
                    eframe::egui::Sense::hover(),
                );
                ui.painter().hline(
                    line.x_range(),
                    line.center().y,
                    eframe::egui::Stroke::new(theme::KIT_STROKE, t.hair),
                );
                ui.add_space(theme::ROW_GAP);
                ui.label(
                    RichText::new(&setting.group)
                        .font(theme::semibold(theme::BODY))
                        .color(t.muted),
                );
                ui.add_space(theme::KIT_SECTION_GAP);
            }
            self.setting(ui, setting, asks);
        }
    }

    fn setting(&mut self, ui: &mut Ui, setting: &FieldSetting, asks: &mut Vec<SettingsAsk>) {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let name = |ui: &mut Ui| {
            ui.label(
                RichText::new(&setting.name)
                    .font(theme::semibold(theme::BODY))
                    .color(t.text),
            )
        };
        let tools = setting.parts.iter().any(|part| part.kind.is_tool());
        if tools {
            let label = name(ui);
            ui.add_space(theme::ROW_GAP);
            if setting.parts.iter().any(|part| !part.kind.is_tool()) {
                self.table(ui, setting, label.id, asks);
                for part in setting.parts.iter().filter(|part| !part.kind.is_tool()) {
                    self.settings.status(ui, &part.key);
                }
                ui.add_space(theme::ROW_GAP);
            }
            for part in setting.parts.iter().filter(|part| part.kind.is_tool()) {
                self.tool_part(ui, setting, part, asks);
            }
            Self::help(ui, &setting.help);
            return;
        }
        let lone_switch = matches!(
            setting.parts.as_slice(),
            [part] if part.kind == FieldKind::Switch
        );
        if lone_switch {
            ui.horizontal(|ui| {
                let label = name(ui);
                self.part(ui, setting, &setting.parts[0], label.id, asks);
            });
        } else {
            let label = name(ui);
            ui.add_space(theme::ROW_GAP);
            ui.horizontal_wrapped(|ui| {
                for part in &setting.parts {
                    self.part(ui, setting, part, label.id, asks);
                }
            });
        }
        for part in &setting.parts {
            self.settings.status(ui, &part.key);
        }
        Self::help(ui, &setting.help);
    }

    fn help(ui: &mut Ui, help: &str) {
        if help.is_empty() {
            return;
        }
        ui.add_space(theme::ROW_GAP);
        ui.label(RichText::new(help).color(theme::tokens(ui.ctx()).muted));
    }

    fn table(
        &mut self,
        ui: &mut Ui,
        setting: &FieldSetting,
        name: eframe::egui::Id,
        asks: &mut Vec<SettingsAsk>,
    ) {
        let t = theme::tokens(ui.ctx());
        let cells: Vec<(&str, &str, &FieldPart)> = setting
            .parts
            .iter()
            .filter(|part| !part.kind.is_tool())
            .map(|part| {
                let (step, what) = part.label.split_once(" · ").unwrap_or(("", &part.label));
                (step, what, part)
            })
            .collect();
        let (mut steps, mut whats) = (Vec::<&str>::new(), Vec::<&str>::new());
        for (step, what, _) in &cells {
            if !steps.contains(step) {
                steps.push(step);
            }
            if !whats.contains(what) {
                whats.push(what);
            }
        }
        TableParts::inset(ui, |ui| {
            let mut table = TableParts::builder(ui, &format!("{} keys", setting.name))
                .sense(Sense::hover())
                .column(
                    Column::remainder()
                        .at_least(theme::STEP_NAME_MIN)
                        .at_most(theme::STEP_NAME_MAX)
                        .clip(true),
                );
            for _ in &whats {
                table = table.column(Column::auto());
            }
            table
                .header(TableParts::HEAD_HIGH, |mut header| {
                    header.col(|ui| TableParts::head_cell(ui));
                    for what in &whats {
                        header.col(|ui| {
                            TableParts::head_cell(ui);
                            ui.label(RichText::new(capital(what)).color(t.muted));
                        });
                    }
                })
                .body(|mut body| {
                    for step in &steps {
                        body.row(TableParts::ROW_HIGH, |mut row| {
                            row.col(|ui| {
                                ui.add(Label::new(RichText::new(*step).color(t.muted)).truncate());
                            });
                            for what in &whats {
                                row.col(|ui| {
                                    if let Some((_, _, part)) =
                                        cells.iter().find(|c| c.0 == *step && c.1 == *what)
                                    {
                                        self.control(ui, setting, part, name, asks);
                                    }
                                });
                            }
                        });
                    }
                });
        });
    }

    fn part(
        &mut self,
        ui: &mut Ui,
        setting: &FieldSetting,
        part: &FieldPart,
        name: eframe::egui::Id,
        asks: &mut Vec<SettingsAsk>,
    ) {
        let t = theme::tokens(ui.ctx());
        if setting.parts.len() > 1 && !part.label.is_empty() {
            let label = ui.label(RichText::new(&part.label).color(t.muted));
            self.control(ui, setting, part, label.id, asks);
        } else {
            self.control(ui, setting, part, name, asks);
        }
    }

    fn shown<'a>(&'a self, part: &'a FieldPart) -> &'a str {
        self.settings
            .drafts
            .get(&part.key)
            .map_or(part.value.as_str(), String::as_str)
    }

    fn control(
        &mut self,
        ui: &mut Ui,
        setting: &FieldSetting,
        part: &FieldPart,
        label: eframe::egui::Id,
        asks: &mut Vec<SettingsAsk>,
    ) {
        let t = theme::tokens(ui.ctx());
        let several = setting.parts.len() > 1;
        let access = if several && !part.label.is_empty() {
            Cow::Owned(format!("{}, {}", setting.name, part.label))
        } else {
            Cow::Borrowed(setting.name.as_str())
        };
        ui.add_enabled_ui(part.live, |ui| match part.kind {
            FieldKind::Switch => {
                let mut on = self.shown(part) == "true";
                if widgets::switch(ui, &mut on, &access)
                    .labelled_by(label)
                    .changed()
                {
                    asks.push(SettingsAsk::Set {
                        key: part.key.clone(),
                        value: on.to_string(),
                    });
                }
            }
            FieldKind::Pick | FieldKind::Time => {
                let shown = self.shown(part);
                let options: Vec<&str> = part
                    .choices
                    .iter()
                    .map(|[_, words]| words.as_str())
                    .collect();
                let chevron = |ui: &Ui, rect: eframe::egui::Rect, open: bool| {
                    widgets::caret(ui, rect.center(), open);
                };
                if let Some(picked) = controls::dropdown_with(
                    ui,
                    &access,
                    part.words(shown),
                    &options,
                    &[],
                    None,
                    &Barred::default(),
                    chevron,
                ) {
                    if let Some([value, _]) =
                        part.choices.iter().find(|[_, words]| *words == picked)
                    {
                        if value != shown {
                            asks.push(SettingsAsk::Set {
                                key: part.key.clone(),
                                value: value.clone(),
                            });
                        }
                    }
                }
            }
            FieldKind::Text | FieldKind::Number | FieldKind::Clock => {
                let width = if part.kind == FieldKind::Text {
                    theme::KIT_PREVIEW_MIN
                } else {
                    theme::KIT_FIELD_WIDTH / 3.0
                };
                if let Some(ask) =
                    self.settings
                        .edit(ui, &part.key, &part.value, &part.default, label, width)
                {
                    asks.push(ask);
                }
            }
            FieldKind::Other
            | FieldKind::Repos
            | FieldKind::Rules
            | FieldKind::Groups
            | FieldKind::Lines
            | FieldKind::Tool => {}
        });
        if let Some(unit) = part.unit() {
            ui.label(RichText::new(unit).color(t.muted));
        }
    }
}

impl FieldsSection<'_> {
    fn tool_part(
        &mut self,
        ui: &mut Ui,
        setting: &FieldSetting,
        part: &FieldPart,
        asks: &mut Vec<SettingsAsk>,
    ) {
        let Some(key) = ToolKey::of(&part.key) else {
            return;
        };
        let mut tool = Vec::new();
        let tools = &mut self.settings.tools;
        let folds = &mut *self.folds;
        match key {
            ToolKey::Phone => {
                if let Some(on) = (PhoneSection {
                    state: &tools.phone,
                })
                .ui(ui)
                {
                    tool.push(ToolAsk::Phone(on));
                }
            }
            ToolKey::Claude(which) => ClaudeSection {
                state: &mut tools.claude,
                folds,
            }
            .switch(ui, which, &setting.name, &mut tool),
            ToolKey::Instructions => ClaudeSection {
                state: &mut tools.claude,
                folds,
            }
            .instructions(ui, &mut tool),
            ToolKey::PermissionRules => ClaudeSection {
                state: &mut tools.claude,
                folds,
            }
            .permission_rules(ui, &mut tool),
            ToolKey::Mine => ClaudeSection {
                state: &mut tools.claude,
                folds,
            }
            .mine(ui, &mut tool),
            ToolKey::Statuses => StatusesSection {
                state: &tools.statuses,
            }
            .ui(ui, &mut tool),
            ToolKey::Repos => ReposSection {
                state: &mut tools.repos,
                folds,
            }
            .repos(ui, &tools.add_failed, &mut tool),
            ToolKey::Groups => ReposSection {
                state: &mut tools.repos,
                folds,
            }
            .groups(ui, &mut tool),
            ToolKey::Rules => RulesSection {
                state: &mut tools.repos,
            }
            .rules(ui, &mut tool),
            ToolKey::Effective => RulesSection {
                state: &mut tools.repos,
            }
            .grid(ui),
            ToolKey::Presets => PresetsSection {
                state: &mut tools.repos,
            }
            .presets(ui, &mut tool),
            ToolKey::Folders => PresetsSection {
                state: &mut tools.repos,
            }
            .folders(ui, &part.value, &mut tool),
            ToolKey::Refs => PresetsSection {
                state: &mut tools.repos,
            }
            .refs(ui, &mut tool),
        }
        asks.extend(tool.into_iter().map(SettingsAsk::Tool));
    }
}

fn capital(words: &str) -> String {
    let mut chars = words.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}
