use crate::accounts::Login;
use crate::claudesection::ClaudeSection;
use crate::fields::{FieldKind, FieldPart, FieldSetting};
use crate::fieldshape::FieldShape;
use crate::fold::Fold;
use crate::folds::Folds;
use crate::presetsection::PresetsSection;
use crate::providerrules::ProviderRulesSection;
use crate::reposection::ReposSection;
use crate::rulesection::RulesSection;
use crate::settingrow::{SettingRow, Side};
use crate::settings::{ReposTab, Section, SettingsAsk, SettingsState};
use crate::signinbox::SignInBox;
use crate::statusessection::StatusesSection;
use crate::tools::ToolKey;
use eframe::egui::{self, Label, RichText, Sense, Ui};
use egui_extras::Column;
use prw_ui::controls::{self, Barred};
use prw_ui::tables::TableParts;
use prw_ui::theme;
use prw_ui::widgets;
use std::borrow::Cow;

struct SectionLink {
    key: &'static str,
    words: &'static str,
    section: Section,
    tab: ReposTab,
}

const SECTION_LINKS: [SectionLink; 1] = [SectionLink {
    key: "tickets.ask_reviewers",
    words: "Groups \u{203a}",
    section: Section::ReposRules,
    tab: ReposTab::GroupsPresets,
}];

pub struct FieldsSection<'a> {
    pub settings: &'a mut SettingsState,
    pub folds: &'a mut Folds,
    pub key: &'static str,
}

impl FieldsSection<'_> {
    pub fn ui(&mut self, ui: &mut Ui, asks: &mut Vec<SettingsAsk>) {
        let Some(fields) = self.settings.fields.answer.clone() else {
            return;
        };
        let all = fields.section(self.key);
        let finding = self.is_finding();
        if all.is_empty() && finding {
            let t = theme::tokens(ui.ctx());
            let find = self.settings.find.trim();
            ui.label(RichText::new(format!("No setting here matches “{find}”.")).color(t.muted));
            return;
        }
        let visible: Vec<&FieldSetting> = if self.key == "repos" && !finding {
            self.repos_tab_strip(ui);
            let active = self.settings.repos_tab;
            all.iter().filter(|s| active.includes(&s.name)).collect()
        } else {
            all.iter().collect()
        };
        let (plain_and_folded, advanced): (Vec<_>, Vec<_>) =
            visible.into_iter().partition(|s| !s.advanced);
        let (plain, folded): (Vec<_>, Vec<_>) = plain_and_folded
            .into_iter()
            .partition(|s| s.fold.is_empty());

        if self.key == "claude" {
            self.claude_plain(ui, plain, asks);
        } else {
            self.list(ui, &plain, asks);
        }

        let mut fold_names: Vec<&str> = Vec::new();
        for setting in &folded {
            let name = setting.fold.as_str();
            if !fold_names.contains(&name) {
                fold_names.push(name);
            }
        }
        for fold_name in fold_names {
            let group_items: Vec<&FieldSetting> = folded
                .iter()
                .copied()
                .filter(|s| s.fold == fold_name)
                .collect();
            self.named_fold(ui, fold_name, &group_items, asks);
        }

        if advanced.is_empty() {
            return;
        }
        self.fold(
            ui,
            &Folds::advanced(self.key),
            "Advanced",
            &advanced,
            false,
            asks,
        );
    }

    fn repos_tab_strip(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            for (tab, label) in ReposTab::ALL {
                let active = self.settings.repos_tab == tab;
                let hit = ui.selectable_label(active, label);
                if widgets::chosen(ui, active, hit).clicked() {
                    self.settings.repos_tab = tab;
                }
            }
        });
        ui.separator();
        ui.add_space(theme::SECTION_BREAK);
    }

    fn claude_plain(
        &mut self,
        ui: &mut Ui,
        plain: Vec<&FieldSetting>,
        asks: &mut Vec<SettingsAsk>,
    ) {
        let accounts = self.settings.accounts.as_ref().map(|acc| {
            (
                !acc.provider.claude.signed_out(),
                acc.provider.agy.as_ref().is_some_and(|a| !a.signed_out()),
            )
        });
        let single_provider = accounts.is_some_and(|(c, a)| !(c && a));
        let agy_hidden = accounts.is_some_and(|(_, agy_in)| !agy_in);
        let has_rules = ProviderRulesSection::has_rules(self.settings);
        let plain: Vec<_> = plain
            .into_iter()
            .filter(|s| {
                !s.parts.iter().any(|p| {
                    p.key == "sessions.provider_rules"
                        || (single_provider
                            && (p.key == "sessions.cli" || p.key == "sessions.usage_fallback"))
                        || (agy_hidden && p.key == "sessions.agy_use_credits")
                })
            })
            .collect();
        self.provider_status(ui, !has_rules, asks);
        let (provider_fields, other_fields): (Vec<_>, Vec<_>) = plain.into_iter().partition(|s| {
            s.parts.iter().any(|p| {
                p.key == "sessions.cli"
                    || p.key == "sessions.usage_fallback"
                    || p.key == "sessions.agy_use_credits"
            })
        });
        if !provider_fields.is_empty() {
            ui.add_space(theme::SECTION_BREAK);
            self.list(ui, &provider_fields, asks);
        }
        let (claude_in, agy_in) = accounts.unwrap_or((true, true));
        ProviderRulesSection {
            settings: self.settings,
            claude_signed_in: claude_in,
            agy_signed_in: agy_in,
        }
        .ui(ui, asks);
        if !other_fields.is_empty() {
            ui.add_space(theme::SECTION_BREAK);
            self.list(ui, &other_fields, asks);
        }
    }

    fn named_fold(
        &mut self,
        ui: &mut Ui,
        fold_name: &str,
        items: &[&FieldSetting],
        asks: &mut Vec<SettingsAsk>,
    ) {
        let title = if fold_name == "Jira moves" {
            let steps = items
                .first()
                .map_or(0, |setting| Self::jira_move_steps(setting));
            format!("Jira moves · {steps} steps")
        } else {
            fold_name.to_string()
        };
        let auto_pick = self.key == "claude" && fold_name == "Model per kind";
        self.fold(
            ui,
            &Folds::named(self.key, fold_name),
            &title,
            items,
            auto_pick,
            asks,
        );
    }

    fn fold(
        &mut self,
        ui: &mut Ui,
        fold: &Fold<'_>,
        title: &str,
        items: &[&FieldSetting],
        auto_pick: bool,
        asks: &mut Vec<SettingsAsk>,
    ) {
        ui.add_space(theme::SECTION_BREAK);
        let finding = self.is_finding();
        let was = self.folds.open(fold, false) || finding;
        let mut open = was;
        if auto_pick {
            let signed_in = self.settings.accounts.as_ref().is_none_or(|acc| {
                acc.provider.claude.signed_in
                    || acc.provider.agy.as_ref().is_some_and(|a| a.signed_in)
            });
            self.settings
                .auto_pick
                .fold(signed_in)
                .show(ui, title, &mut open, asks, |ui, asks| {
                    self.list(ui, items, asks);
                });
        } else {
            widgets::setting_fold(ui, title, &mut open, |ui| {
                self.list(ui, items, asks);
            });
        }
        if open != was && !finding {
            self.folds.keep(fold, open);
        }
    }

    fn is_finding(&self) -> bool {
        !self.settings.find.trim().is_empty()
    }

    fn jira_move_steps(setting: &FieldSetting) -> usize {
        let mut steps: Vec<&str> = Vec::new();
        for part in setting.parts.iter().filter(|p| !p.kind.is_tool()) {
            let (step, _) = part.label.split_once(" · ").unwrap_or(("", &part.label));
            if !step.is_empty() && !steps.contains(&step) {
                steps.push(step);
            }
        }
        steps.len()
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
            let colour = if login.no_answer.is_some() {
                t.amber
            } else if login.signed_in {
                t.green
            } else {
                t.red
            };
            controls::dot(ui, colour, true);
            ui.label(
                RichText::new(name)
                    .font(theme::semibold(theme::BODY))
                    .color(t.text),
            );
            if login.signed_in {
                ui.label(RichText::new(login.account_shown()).color(t.text));
            }
            if let Some(miss) = &login.no_answer {
                ui.label(RichText::new(miss.words()).color(t.amber));
            } else if !login.signed_in {
                let why = if login.why.is_empty() {
                    fallback_why
                } else {
                    login.why.as_str()
                };
                ui.label(RichText::new(why).color(t.red));
                if login.installed {
                    SignInBox::show_button(ui, target, signing_in, failure.is_some(), asks);
                } else if let Some(url) = login.install_url.as_deref().filter(|u| !u.is_empty()) {
                    controls::web_link(ui, "Install \u{2197}", url);
                }
            }
        });
        if login.installed && login.signed_out() {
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
            self.sign_in_provider_row(ui, "agy", "Antigravity", agy, "Not signed in", asks);
        }
        let claude_in = !provider.claude.signed_out();
        let agy_in = provider.agy.as_ref().is_some_and(|a| !a.signed_out());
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
        for (at, setting) in settings.iter().enumerate() {
            if at > 0 {
                ui.add_space(theme::SECTION_BREAK);
            }
            if !setting.group.is_empty() {
                ui.add_space(theme::ROW_GAP);
                let (line, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), theme::KIT_STROKE),
                    Sense::hover(),
                );
                ui.painter().hline(
                    line.x_range(),
                    line.center().y,
                    egui::Stroke::new(theme::KIT_STROKE, t.hair),
                );
                ui.add_space(theme::ROW_GAP);
                ui.label(
                    RichText::new(&setting.group)
                        .font(theme::semibold(theme::BODY))
                        .color(t.muted),
                );
                ui.add_space(theme::SECTION_BREAK);
            }
            self.setting(ui, setting, asks);
        }
    }

    fn name_with_info(ui: &mut Ui, name: &str, more: &str) -> egui::Response {
        let label = SettingRow::name_label(ui, name);
        controls::info_icon(ui, name, more);
        label
    }

    fn help_with_info(ui: &mut Ui, name: &str, help: &str, more: &str) {
        ui.add_space(theme::ROW_GAP);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(help).color(theme::tokens(ui.ctx()).muted));
            controls::info_icon(ui, name, more);
        });
    }

    fn tool_setting(&mut self, ui: &mut Ui, setting: &FieldSetting, asks: &mut Vec<SettingsAsk>) {
        let tab_says_it = self.key == "repos"
            && !self.is_finding()
            && match self.settings.repos_tab {
                ReposTab::Repos => setting
                    .parts
                    .iter()
                    .any(|part| part.kind == FieldKind::Repos),
                ReposTab::Rules => setting
                    .parts
                    .iter()
                    .any(|part| part.kind == FieldKind::Rules),
                ReposTab::GroupsPresets => false,
            };
        let hide_heading = tab_says_it || setting.fold == setting.name;
        let label_id = if hide_heading {
            Self::help_with_info(ui, &setting.name, &setting.help, &setting.more);
            ui.scope_id()
        } else {
            let label = ui
                .horizontal(|ui| Self::name_with_info(ui, &setting.name, &setting.more))
                .inner;
            Self::help(ui, &setting.help);
            label.id
        };
        ui.add_space(theme::ROW_GAP);
        if setting.parts.iter().any(|part| !part.kind.is_tool()) {
            self.table(ui, setting, label_id, asks);
            for part in setting.parts.iter().filter(|part| !part.kind.is_tool()) {
                self.settings.status(ui, &part.key);
            }
            ui.add_space(theme::ROW_GAP);
        }
        for part in setting.parts.iter().filter(|part| part.kind.is_tool()) {
            self.tool_part(ui, setting, part, asks);
        }
    }

    fn setting(&mut self, ui: &mut Ui, setting: &FieldSetting, asks: &mut Vec<SettingsAsk>) {
        if setting.parts.iter().any(|part| part.kind.is_tool()) {
            self.tool_setting(ui, setting, asks);
            return;
        }

        let lead_switch = setting
            .parts
            .first()
            .filter(|part| part.kind == FieldKind::Switch && part.live);
        let asks_before = asks.len();
        let shape = FieldShape {
            setting,
            settings: self.settings,
        };
        let row = SettingRow {
            name: &setting.name,
            help: &setting.help,
            more: &setting.more,
            presses: lead_switch.is_some(),
            room: shape.room(ui),
            edges: shape.edges(),
        };
        let link = match setting.parts.as_slice() {
            [part] => SECTION_LINKS.iter().find(|link| link.key == part.key),
            _ => None,
        };
        let mut followed = false;
        let shown = row.show(
            ui,
            |ui| {
                followed = link.is_some_and(|link| widgets::link(ui, link.words, false).clicked());
            },
            |ui, label, side| match side {
                Side::Right => {
                    for part in setting.parts.iter().rev() {
                        self.part_row(ui, setting, part, label, asks, side);
                    }
                }
                Side::Under => {
                    ui.horizontal_wrapped(|ui| {
                        for part in &setting.parts {
                            self.part_row(ui, setting, part, label, asks, side);
                        }
                    });
                }
            },
        );
        if let Some(link) = link.filter(|_| followed) {
            self.settings.section = link.section;
            self.settings.repos_tab = link.tab;
        }
        if shown.pressed && asks.len() == asks_before {
            if let Some(part) = lead_switch {
                let on = self.settings.shown(part) != "true";
                asks.push(SettingsAsk::Set {
                    key: part.key.clone(),
                    value: on.to_string(),
                });
            }
        }
        for part in &setting.parts {
            self.settings.status(ui, &part.key);
        }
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
        name: egui::Id,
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
                            ui.add_space(ui.spacing().button_padding.x);
                            ui.label(
                                RichText::new(prw_types::capital::capital(what)).color(t.muted),
                            );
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

    fn part_row(
        &mut self,
        ui: &mut Ui,
        setting: &FieldSetting,
        part: &FieldPart,
        name: egui::Id,
        asks: &mut Vec<SettingsAsk>,
        side: Side,
    ) {
        let t = theme::tokens(ui.ctx());
        let part_label = setting.label_beside(part);
        let label_id = if part_label.is_some() {
            ui.make_persistent_id(("part_label", &setting.name, &part.key))
        } else {
            name
        };
        if side == Side::Right {
            if let Some(unit) = part.unit() {
                ui.label(RichText::new(unit).color(t.muted));
            }
            self.control_core(ui, setting, part, label_id, asks);
            if let Some(words) = part_label {
                ui.push_id(label_id, |ui| {
                    ui.label(RichText::new(words).color(t.muted));
                });
            }
        } else {
            if let Some(words) = part_label {
                ui.push_id(label_id, |ui| {
                    ui.label(RichText::new(words).color(t.muted));
                });
            }
            self.control_core(ui, setting, part, label_id, asks);
            if let Some(unit) = part.unit() {
                ui.label(RichText::new(unit).color(t.muted));
            }
        }
    }

    fn control(
        &mut self,
        ui: &mut Ui,
        setting: &FieldSetting,
        part: &FieldPart,
        label: egui::Id,
        asks: &mut Vec<SettingsAsk>,
    ) {
        let t = theme::tokens(ui.ctx());
        self.control_core(ui, setting, part, label, asks);
        if let Some(unit) = part.unit() {
            ui.label(RichText::new(unit).color(t.muted));
        }
    }

    fn control_core(
        &mut self,
        ui: &mut Ui,
        setting: &FieldSetting,
        part: &FieldPart,
        label: egui::Id,
        asks: &mut Vec<SettingsAsk>,
    ) {
        let part_label = setting.label_beside(part);
        let access = part_label.map_or(Cow::Borrowed(setting.name.as_str()), |words| {
            Cow::Owned(format!("{}, {words}", setting.name))
        });
        ui.add_enabled_ui(part.live, |ui| match part.kind {
            FieldKind::Switch => {
                let mut on = self.settings.shown(part) == "true";
                if SettingRow::checkbox(ui, &mut on, &access, label) {
                    asks.push(SettingsAsk::Set {
                        key: part.key.clone(),
                        value: on.to_string(),
                    });
                }
            }
            FieldKind::Pick | FieldKind::Time => {
                let shown = self.settings.shown(part);
                let options: Vec<&str> = part
                    .choices
                    .iter()
                    .map(|[_, words]| words.as_str())
                    .collect();
                if let Some(picked) = controls::dropdown_with(
                    ui,
                    &access,
                    part.words(shown),
                    &options,
                    &[],
                    None,
                    &Barred::default(),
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
                    theme::KIT_PREVIEW_MIN.min(ui.available_width())
                } else {
                    FieldShape::short_width(ui, &part.default)
                };
                if part_label.is_some() {
                    self.labeled_edit(ui, part, width, asks);
                } else if let Some(ask) =
                    self.settings
                        .edit(ui, &part.key, &part.value, &part.default, label, width)
                {
                    asks.push(ask);
                }
            }
            FieldKind::Other
            | FieldKind::Empty
            | FieldKind::ProviderRules
            | FieldKind::Repos
            | FieldKind::Rules
            | FieldKind::Groups
            | FieldKind::Tool => {}
        });
    }

    fn labeled_edit(
        &mut self,
        ui: &mut Ui,
        part: &FieldPart,
        width: f32,
        asks: &mut Vec<SettingsAsk>,
    ) {
        if let Some(ask) = self.settings.edit_labeled(
            ui,
            &part.key,
            &part.value,
            &part.default,
            &part.label,
            width,
        ) {
            asks.push(ask);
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
            ToolKey::Refs => PresetsSection {
                state: &mut tools.repos,
            }
            .refs(ui, &mut tool),
        }
        asks.extend(tool.into_iter().map(Box::new).map(SettingsAsk::Tool));
    }
}
