// The Settings sections that `GET /api/settings/fields` fills: General, Checking, Automation, Reviews, My PRs, Tickets,
// Updates and Advanced. Each setting is its name, the control of each part (a switch, a list, a text, a number, a time of
// day) and its help under it; the ones the page keeps under Advanced stand in a fold, closed at first, kept with the layout.
// A change is saved at once through `SettingsState`, as GitHub's and Jira's are, and a refused one says its rule.
use crate::claudesection::ClaudeSection;
use crate::fields::{FieldKind, FieldPart, FieldSetting};
use crate::folds::Folds;
use crate::phonesection::PhoneSection;
use crate::presetsection::PresetsSection;
use crate::reposection::ReposSection;
use crate::rulesection::RulesSection;
use crate::settings::{SettingsAsk, SettingsState};
use crate::statusessection::StatusesSection;
use crate::tools::{ToolAsk, ToolKey};
use eframe::egui::{Label, RichText, Sense, Ui};
use egui_extras::Column;
use prw_ui::controls::{self, Barred};
use prw_ui::tables::TableParts;
use prw_ui::theme;
use prw_ui::widgets::{self, FoldNote};

/// One section's settings, drawn over the state.
pub struct FieldsSection<'a> {
    pub settings: &'a mut SettingsState,
    pub folds: &'a mut Folds,
    /// The section's key in `GET /api/settings/fields`.
    pub key: &'static str,
}

impl FieldsSection<'_> {
    pub fn ui(&mut self, ui: &mut Ui, asks: &mut Vec<SettingsAsk>) {
        crate::profile_fn!();
        let Some(all) = self
            .settings
            .fields
            .answer
            .as_ref()
            .map(|fields| fields.section(self.key).to_vec())
        else {
            return;
        };
        let find = self.settings.find.trim().to_string();
        if all.is_empty() && !find.is_empty() {
            let t = theme::tokens(ui.ctx());
            ui.label(RichText::new(format!("No setting here matches “{find}”.")).color(t.muted));
            return;
        }
        let (plain, advanced): (Vec<_>, Vec<_>) = all.iter().partition(|s| !s.advanced);
        self.list(ui, &plain, asks);
        if advanced.is_empty() {
            return;
        }
        ui.add_space(theme::KIT_SECTION_GAP);
        let fold = Folds::advanced(self.key);
        // a search that keeps an Advanced setting shows it, whatever the fold was left as
        let was = self.folds.open(&fold, false) || !find.is_empty();
        let mut open = was;
        widgets::fold_header(ui, "Advanced", "", FoldNote::default(), None, &mut open);
        if open != was && find.is_empty() {
            self.folds.keep(&fold, open);
        }
        if open {
            self.list(ui, &advanced, asks);
        }
    }

    fn list(&mut self, ui: &mut Ui, settings: &[&FieldSetting], asks: &mut Vec<SettingsAsk>) {
        let t = theme::tokens(ui.ctx());
        for setting in settings {
            ui.add_space(theme::KIT_SECTION_GAP);
            if !setting.group.is_empty() {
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

    /// A setting: its name, its parts in a row and the help under them. A lone switch stands beside its name.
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
            // the plain keys of the setting (the Jira moves' statuses and hows) in a table, its tools under them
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
            ui.add_space(theme::ROW_GAP);
            ui.label(RichText::new(&setting.help).color(t.muted));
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
        ui.add_space(theme::ROW_GAP);
        ui.label(RichText::new(&setting.help).color(t.muted));
    }

    /// The plain keys of a setting as a table: a part's label "Start · status" says its row (the step) and its column
    /// (what of the step), both in the order `prw` gives them.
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
                // the step names give way (cut, whole on hover) before a picker runs past the pane's edge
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

    /// One part's control, with its label before it when its setting has several; a change asks to save its key.
    /// A part hung on a switch that is off is greyed.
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

    /// One part's control and its unit, named by its setting and label, and by `label` for a screen reader.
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
            format!("{}, {}", setting.name, part.label)
        } else {
            setting.name.clone()
        };
        let shown = self
            .settings
            .drafts
            .get(&part.key)
            .map_or(part.value.as_str(), String::as_str)
            .to_string();
        ui.add_enabled_ui(part.live, |ui| match part.kind {
            FieldKind::Switch => {
                let mut on = shown == "true";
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
                    part.words(&shown),
                    &options,
                    &[],
                    None,
                    &Barred::default(),
                    chevron,
                ) {
                    if let Some([value, _]) =
                        part.choices.iter().find(|[_, words]| *words == picked)
                    {
                        if *value != shown {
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
    /// A tool of the section, by its key: each draws over the state its tool keeps, and what it asks is sent as a `ToolAsk`.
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
            ToolKey::Repos => {
                let adding = tools.add_failed.clone();
                ReposSection {
                    state: &mut tools.repos,
                    folds,
                }
                .repos(ui, &adding, &mut tool)
            }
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

/// A column's name with its first letter capital: "status" heads Status.
fn capital(words: &str) -> String {
    let mut chars = words.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}
