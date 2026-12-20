use crate::accounts::Login;
use crate::claudesection::ClaudeSection;
use crate::fields::{FieldKind, FieldPart, FieldSetting};
use crate::folds::Folds;
use crate::presetsection::PresetsSection;
use crate::providerrules::ProviderRulesSection;
use crate::reposection::ReposSection;
use crate::rulesection::RulesSection;
use crate::settings::{ReposTab, Section, SettingsAsk, SettingsState};
use crate::signinbox::SignInBox;
use crate::statusessection::StatusesSection;
use crate::tools::ToolKey;
use eframe::egui::{self, Align, Label, Layout, RichText, Sense, Ui};
use egui_extras::Column;
use prw_ui::controls::{self, Barred};
use prw_ui::icons::Icon;
use prw_ui::tables::TableParts;
use prw_ui::theme;
use prw_ui::widgets::{self, FoldNote};
use std::borrow::Cow;

const SECTION_LINKS: [(&str, &str, Section); 1] = [(
    "tickets.ask_reviewers",
    "Groups \u{203a}",
    Section::ReposRules,
)];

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
            self.named_fold(ui, fold_name, &group_items, finding, asks);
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

    fn repos_tab_strip(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            for (tab, label) in ReposTab::ALL {
                let active = self.settings.repos_tab == tab;
                if ui.selectable_label(active, label).clicked() {
                    self.settings.repos_tab = tab;
                }
            }
        });
        ui.separator();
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
        let has_rules = ProviderRulesSection::has_rules(self.settings);
        let plain: Vec<_> = plain
            .into_iter()
            .filter(|s| {
                !s.parts.iter().any(|p| {
                    p.key == "sessions.provider_rules"
                        || (single_provider
                            && (p.key == "sessions.cli" || p.key == "sessions.usage_fallback"))
                })
            })
            .collect();
        self.provider_status(ui, !has_rules, asks);
        let (provider_fields, other_fields): (Vec<_>, Vec<_>) = plain.into_iter().partition(|s| {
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
    }

    fn named_fold(
        &mut self,
        ui: &mut Ui,
        fold_name: &str,
        items: &[&FieldSetting],
        finding: bool,
        asks: &mut Vec<SettingsAsk>,
    ) {
        ui.add_space(theme::KIT_SECTION_GAP);
        let fold = Folds::named(self.key, fold_name);
        let was = self.folds.open(&fold, false) || finding;
        let mut open = was;
        let title = if fold_name == "Jira moves" {
            let steps = items
                .first()
                .map_or(0, |setting| Self::jira_move_steps(setting));
            format!("Jira moves · {steps} steps")
        } else {
            fold_name.to_string()
        };
        widgets::fold_header(ui, &title, "", FoldNote::default(), None, &mut open);
        if open != was && !finding {
            self.folds.keep(&fold, open);
        }
        if open {
            self.list(ui, items, asks);
        }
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
                SignInBox::show_button(ui, target, signing_in, failure.is_some(), asks);
            }
        });
        if login.signed_out() {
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
        for setting in settings {
            ui.add_space(theme::KIT_SECTION_GAP);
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
                ui.add_space(theme::KIT_SECTION_GAP);
            }
            self.setting(ui, setting, asks);
        }
    }

    pub(crate) fn info_icon(ui: &mut Ui, name: &str, more: &str) {
        if more.is_empty() {
            return;
        }
        let t = theme::tokens(ui.ctx());
        let (rect, res) = ui.allocate_exact_size(egui::Vec2::splat(theme::ICON), Sense::hover());
        let hovered = res.hovered() || theme::forced_hover(ui.ctx());
        if hovered {
            ui.painter().rect_filled(rect, theme::corner(), t.hover);
        }
        let ink = if hovered { t.text } else { t.muted };
        Icon::Info.paint(ui, rect, ink);
        res.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::accesskit::Role::Image,
                true,
                format!("More about {name}"),
            )
        });
        res.on_hover_text(more);
    }

    pub(crate) fn checkbox_label(ui: &mut Ui, name: &str, enabled: bool) -> egui::Response {
        let t = theme::tokens(ui.ctx());
        let bg = ui.painter().add(egui::Shape::Noop);
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let res = ui.add(
            Label::new(
                RichText::new(name)
                    .font(theme::semibold(theme::BODY))
                    .color(t.text),
            )
            .sense(sense),
        );
        if enabled && (res.hovered() || theme::forced_hover(ui.ctx())) {
            ui.painter().set(
                bg,
                egui::Shape::rect_filled(
                    res.rect.expand2(egui::vec2(2.0, 1.0)),
                    theme::corner(),
                    t.hover,
                ),
            );
        }
        if enabled {
            res.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            res
        }
    }

    fn name_with_info(ui: &mut Ui, name: &str, more: &str, clickable: bool) -> egui::Response {
        let label = if clickable {
            Self::checkbox_label(ui, name, true)
        } else {
            let t = theme::tokens(ui.ctx());
            ui.label(
                RichText::new(name)
                    .font(theme::semibold(theme::BODY))
                    .color(t.text),
            )
        };
        Self::info_icon(ui, name, more);
        label
    }

    fn help_with_info(ui: &mut Ui, name: &str, help: &str, more: &str) {
        ui.horizontal_wrapped(|ui| {
            Self::help(ui, help);
            Self::info_icon(ui, name, more);
        });
    }

    fn setting(&mut self, ui: &mut Ui, setting: &FieldSetting, asks: &mut Vec<SettingsAsk>) {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let tools = setting.parts.iter().any(|part| part.kind.is_tool());
        if tools {
            let hide_heading = self.key == "repos"
                && self.settings.find.trim().is_empty()
                && self.settings.repos_tab == ReposTab::Repos
                && setting
                    .parts
                    .iter()
                    .any(|part| part.kind == FieldKind::Repos);
            let label_id = if hide_heading {
                Self::help_with_info(ui, &setting.name, &setting.help, &setting.more);
                ui.scope_id()
            } else {
                let label = ui
                    .horizontal(|ui| Self::name_with_info(ui, &setting.name, &setting.more, false))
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
            return;
        }

        let lead_switch = setting
            .parts
            .first()
            .filter(|part| part.kind == FieldKind::Switch && part.live);
        let clickable = lead_switch.is_some();
        let total = ui.available_width();
        let right_reserve = if setting.parts.len() > 1 {
            280.0
        } else if setting
            .parts
            .first()
            .is_some_and(|p| p.kind == FieldKind::Text)
        {
            theme::KIT_PREVIEW_MIN + theme::SECTION_GAP
        } else if setting
            .parts
            .first()
            .is_some_and(|p| p.kind == FieldKind::Switch)
        {
            ui.spacing().icon_width + theme::SECTION_GAP
        } else {
            210.0
        };
        let mut label_id = ui.scope_id();
        let mut label_clicked = false;
        let asks_before = asks.len();
        if let Some(left_w) = crate::settings::Settings::field_row_split(total, right_reserve) {
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(left_w, 0.0),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_min_width(left_w);
                        ui.horizontal_wrapped(|ui| {
                            let label =
                                Self::name_with_info(ui, &setting.name, &setting.more, clickable);
                            label_id = label.id;
                            label_clicked = label.clicked();
                            if let [part] = setting.parts.as_slice() {
                                self.section_link(ui, &part.key);
                            }
                        });
                        if !setting.help.is_empty() {
                            ui.label(RichText::new(&setting.help).color(t.muted));
                        }
                    },
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    for part in setting.parts.iter().rev() {
                        self.part_row(ui, setting, part, label_id, asks, true);
                    }
                });
            });
        } else {
            ui.horizontal_wrapped(|ui| {
                let label = Self::name_with_info(ui, &setting.name, &setting.more, clickable);
                label_id = label.id;
                label_clicked = label.clicked();
                if let [part] = setting.parts.as_slice() {
                    self.section_link(ui, &part.key);
                }
            });
            if !setting.help.is_empty() {
                ui.label(RichText::new(&setting.help).color(t.muted));
            }
            ui.add_space(theme::ROW_GAP);
            ui.horizontal_wrapped(|ui| {
                for part in &setting.parts {
                    self.part_row(ui, setting, part, label_id, asks, false);
                }
            });
        }
        if label_clicked && asks.len() == asks_before {
            if let Some(part) = lead_switch {
                let on = self.shown(part) != "true";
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

    fn section_link(&mut self, ui: &mut Ui, key: &str) {
        for (_, words, section) in SECTION_LINKS.iter().filter(|(own, _, _)| *own == key) {
            if widgets::link(ui, words, false).clicked() {
                self.settings.section = *section;
                if *section == Section::ReposRules {
                    self.settings.repos_tab = ReposTab::GroupsPresets;
                }
            }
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

    fn part_row(
        &mut self,
        ui: &mut Ui,
        setting: &FieldSetting,
        part: &FieldPart,
        name: egui::Id,
        asks: &mut Vec<SettingsAsk>,
        rtl: bool,
    ) {
        let t = theme::tokens(ui.ctx());
        let has_label = setting.parts.len() > 1 && !part.label.is_empty();
        let label_id = if has_label {
            ui.make_persistent_id(("part_label", &setting.name, &part.key))
        } else {
            name
        };
        if rtl {
            if let Some(unit) = part.unit() {
                ui.label(RichText::new(unit).color(t.muted));
            }
            self.control_core(ui, setting, part, label_id, asks);
            if has_label {
                ui.push_id(label_id, |ui| {
                    ui.label(RichText::new(&part.label).color(t.muted));
                });
            }
        } else {
            if has_label {
                ui.push_id(label_id, |ui| {
                    ui.label(RichText::new(&part.label).color(t.muted));
                });
            }
            self.control_core(ui, setting, part, label_id, asks);
            if let Some(unit) = part.unit() {
                ui.label(RichText::new(unit).color(t.muted));
            }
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
        let several = setting.parts.len() > 1;
        let access = if several && !part.label.is_empty() {
            Cow::Owned(format!("{}, {}", setting.name, part.label))
        } else {
            Cow::Borrowed(setting.name.as_str())
        };
        ui.add_enabled_ui(part.live, |ui| match part.kind {
            FieldKind::Switch => {
                let mut on = self.shown(part) == "true";
                let res = controls::checkbox(ui, &mut on, "");
                res.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::accesskit::Role::CheckBox,
                        ui.is_enabled(),
                        on,
                        access.as_ref(),
                    )
                });
                if res.labelled_by(label).changed() {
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
                    theme::KIT_FIELD_WIDTH / 3.0
                };
                if several && !part.label.is_empty() {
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

fn capital(words: &str) -> String {
    let mut chars = words.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}
