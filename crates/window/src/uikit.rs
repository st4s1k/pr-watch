use eframe::egui::{self, CentralPanel, Frame, Panel, RichText, ScrollArea, Stroke, Ui};
use prw_ui::kit::{Catalog, Fixture, Part, PartKind, PartState, Setting, SettingValue, StateEntry};
use prw_ui::parts;
use prw_ui::theme;
use prw_ui::widgets;
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
struct FixtureKey {
    id: &'static str,
    state: PartState,
}

pub struct UiKitState {
    catalog: Catalog,
    selected: &'static str,
    fixtures: BTreeMap<FixtureKey, Fixture>,
}

impl UiKitState {
    pub fn new() -> Self {
        let catalog = Catalog::toolkit();
        let selected = catalog.parts().first().map_or("", |part| part.id());
        UiKitState {
            catalog,
            selected,
            fixtures: BTreeMap::new(),
        }
    }

    pub fn catalog(&self) -> &Catalog {
        &self.catalog
    }

    pub fn selected(&self) -> &'static str {
        self.selected
    }

    pub fn select(&mut self, id: &'static str) {
        if self.catalog.by_id(id).is_some() {
            self.selected = id;
        }
    }
}

impl Default for UiKitState {
    fn default() -> Self {
        Self::new()
    }
}

pub struct UiKit<'a> {
    pub state: &'a mut UiKitState,
}

impl UiKit<'_> {
    pub fn ui(&mut self, ui: &mut Ui) {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let avail = ui.available_width().max(0.0);
        let index_max = theme::INDEX_MAX.min(avail * theme::INDEX_MAX_SHARE);
        let index_min = theme::INDEX_MIN.min(index_max);
        let index_default = theme::INDEX_WIDTH.clamp(index_min, index_max);
        let index_frame = Frame::new().fill(t.side).inner_margin(theme::KIT_MARGIN);
        Panel::left("ui_kit_index")
            .resizable(true)
            .default_size(index_default)
            .size_range(index_min..=index_max)
            .frame(index_frame)
            .show(ui, |ui| self.index(ui));

        let page_frame = Frame::new().fill(t.bg).inner_margin(theme::KIT_MARGIN);
        CentralPanel::default()
            .frame(page_frame)
            .show(ui, |ui| self.page(ui));
    }

    fn index(&mut self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        let mut pick = None;
        ScrollArea::vertical()
            .id_salt("ui_kit_index_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for kind in PartKind::ALL {
                    let group = self.state.catalog.by_kind(kind);
                    if group.is_empty() {
                        continue;
                    }
                    ui.label(
                        RichText::new(kind.title())
                            .font(theme::semibold(theme::SMALL))
                            .color(t.muted),
                    );
                    ui.add_space(theme::KIT_ROW_GAP);
                    for part in group {
                        let active = self.state.selected == part.id();
                        if prw_ui::widgets::picked_line(ui, active, part.title()).clicked() {
                            pick = Some(part.id());
                        }
                    }
                    ui.add_space(theme::KIT_GROUP_GAP);
                }
            });
        if let Some(id) = pick {
            self.state.select(id);
        }
    }

    fn page(&mut self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        let selected_id = self.state.selected;
        let mut navigate = None;

        ScrollArea::vertical()
            .id_salt("ui_kit_page_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let page_width = ui.available_width();
                let Some(part) = self.state.catalog.by_id(selected_id) else {
                    ui.label(RichText::new("No toolkit part selected.").color(t.muted));
                    return;
                };

                ui.label(
                    RichText::new(part.title())
                        .font(theme::semibold(theme::TITLE))
                        .color(t.text),
                );
                ui.add_space(theme::KIT_GROUP_GAP);

                Self::block_what_it_is(ui, part);
                ui.add_space(theme::KIT_SECTION_GAP);

                if let Some(target) = Self::block_composition(ui, &self.state.catalog, part) {
                    navigate = Some(target);
                }
                ui.add_space(theme::KIT_SECTION_GAP);

                let settings = part.settings();
                Self::block_settings(ui, part.id(), &settings);
                ui.add_space(theme::KIT_SECTION_GAP);

                Self::block_how_it_looks(ui, part, &settings, &mut self.state.fixtures, page_width);
            });

        if let Some(id) = navigate {
            self.state.select(id);
        }
    }

    fn section_heading(ui: &mut Ui, title: &str) {
        let t = theme::tokens(ui.ctx());
        ui.label(
            RichText::new(title)
                .font(theme::semibold(theme::HEADING))
                .color(t.text),
        );
        ui.add_space(theme::KIT_ROW_GAP);
    }

    fn block_what_it_is(ui: &mut Ui, part: &dyn Part) {
        let t = theme::tokens(ui.ctx());
        Self::section_heading(ui, "What it is");
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Kind:").color(t.muted));
            ui.label(
                RichText::new(part.kind().label())
                    .font(theme::semibold(theme::BODY))
                    .color(t.text),
            );
        });
        ui.add_space(theme::KIT_ROW_GAP);
        ui.label(RichText::new(part.note()).color(t.muted));
    }

    fn block_composition(ui: &mut Ui, catalog: &Catalog, part: &dyn Part) -> Option<&'static str> {
        let t = theme::tokens(ui.ctx());
        let mut clicked = None;

        Self::section_heading(ui, "Made of");
        let made_of: Vec<&dyn Part> = part
            .made_of()
            .iter()
            .filter_map(|id| catalog.by_id(id))
            .collect();
        if made_of.is_empty() {
            ui.label(RichText::new("Nothing else in the toolkit.").color(t.muted));
        } else {
            ui.horizontal_wrapped(|ui| {
                for dep in made_of {
                    if widgets::link(ui, dep.title(), false).clicked() {
                        clicked = Some(dep.id());
                    }
                }
            });
        }

        ui.add_space(theme::KIT_GROUP_GAP);
        Self::section_heading(ui, "Part of");
        let part_of = catalog.part_of(part.id());
        if part_of.is_empty() {
            ui.label(RichText::new("Nothing else in the toolkit.").color(t.muted));
        } else {
            ui.horizontal_wrapped(|ui| {
                for user in part_of {
                    if widgets::link(ui, user.title(), false).clicked() {
                        clicked = Some(user.id());
                    }
                }
            });
        }

        ui.add_space(theme::KIT_GROUP_GAP);
        Self::section_heading(ui, "Used in");
        let words = if part.places().is_empty() {
            "No app place yet.".to_string()
        } else {
            part.places().join(", ")
        };
        ui.label(RichText::new(words).color(t.muted));

        clicked
    }

    fn block_settings(ui: &mut Ui, part_id: &str, settings: &[Setting]) {
        let t = theme::tokens(ui.ctx());
        Self::section_heading(ui, "Settings");
        if settings.is_empty() {
            ui.label(RichText::new("No settings.").color(t.muted));
            return;
        }
        let grid_id = format!("ui_kit_settings_{part_id}");
        parts::grid(ui, &grid_id, 4, |ui| {
            for col in ["Name", "Type", "Default", "Meaning"] {
                ui.label(
                    RichText::new(col)
                        .font(theme::semibold(theme::SMALL))
                        .color(t.muted),
                );
            }
            ui.end_row();
            for setting in settings {
                ui.label(RichText::new(setting.name).color(t.text));
                ui.label(RichText::new(setting.default.type_name()).color(t.muted));
                ui.label(RichText::new(setting.default.display_value()).color(t.muted));
                ui.label(RichText::new(setting.meaning).color(t.muted));
                ui.end_row();
            }
        });
    }

    fn block_how_it_looks(
        ui: &mut Ui,
        part: &dyn Part,
        settings: &[Setting],
        fixtures: &mut BTreeMap<FixtureKey, Fixture>,
        page_width: f32,
    ) {
        let t = theme::tokens(ui.ctx());
        Self::section_heading(ui, "How it looks");
        let states = part.states();
        let card_inner_width = (page_width - f32::from(theme::KIT_CARD_PAD) * 2.0).max(0.0);

        for state in PartState::ALL {
            let card = Frame::new()
                .fill(t.head)
                .stroke(Stroke::new(theme::KIT_STROKE, t.edge))
                .corner_radius(theme::corner())
                .inner_margin(theme::KIT_CARD_PAD);
            card.show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(
                    RichText::new(state.title())
                        .font(theme::semibold(theme::BODY))
                        .color(t.text),
                );
                ui.add_space(theme::KIT_ROW_GAP);

                match states.get(state) {
                    StateEntry::Lacks(reason) => {
                        ui.scope(|ui| {
                            ui.set_max_width(card_inner_width);
                            ui.add(egui::Label::new(RichText::new(reason).color(t.muted)).wrap());
                        });
                    }
                    StateEntry::Shown => {
                        let key = FixtureKey {
                            id: part.id(),
                            state,
                        };
                        let fixture = fixtures
                            .entry(key)
                            .or_insert_with(|| Fixture::from_settings(settings));
                        let card_width = ui.available_width();
                        let side_by_side = !settings.is_empty()
                            && card_width
                                >= theme::KIT_PREVIEW_MIN
                                    + theme::KIT_SECTION_GAP
                                    + theme::KIT_FIELDS_MIN;
                        if side_by_side {
                            let preview_max =
                                card_width - theme::KIT_SECTION_GAP - theme::KIT_FIELDS_MIN;
                            ui.horizontal_top(|ui| {
                                ui.vertical(|ui| {
                                    ui.set_max_width(preview_max);
                                    ui.set_min_width(theme::KIT_PREVIEW_MIN.min(preview_max));
                                    Catalog::draw_state(part, ui, state, fixture);
                                });
                                ui.add_space(theme::KIT_SECTION_GAP);
                                ui.vertical(|ui| {
                                    Self::fixture_fields(ui, part.id(), state, settings, fixture);
                                });
                            });
                        } else {
                            ui.vertical(|ui| {
                                ui.set_min_width(theme::KIT_PREVIEW_MIN.min(card_width));
                                Catalog::draw_state(part, ui, state, fixture);
                            });
                            if !settings.is_empty() {
                                ui.add_space(theme::KIT_GROUP_GAP);
                                Self::fixture_fields(ui, part.id(), state, settings, fixture);
                            }
                        }
                    }
                }
            });
            ui.add_space(theme::KIT_GROUP_GAP);
        }
    }

    fn fixture_fields(
        ui: &mut Ui,
        part_id: &'static str,
        state: PartState,
        settings: &[Setting],
        fixture: &mut Fixture,
    ) {
        let t = theme::tokens(ui.ctx());
        let grid_id = format!("ui_kit_fields_{part_id}_{state:?}");
        parts::grid(ui, &grid_id, 2, |ui| {
            for setting in settings {
                let field_name = format!("{} ({})", setting.name, state.title());
                ui.label(RichText::new(setting.name).color(t.muted));
                if let Some(value) = fixture.get_mut(setting.name) {
                    match value {
                        SettingValue::Text(text) => {
                            let res = ui.add(
                                prw_ui::controls::field(text).desired_width(theme::KIT_FIELD_WIDTH),
                            );
                            ui.ctx().accesskit_node_builder(res.id, |node| {
                                node.set_label(field_name);
                            });
                        }
                        SettingValue::Bool(flag) => {
                            let res = ui.checkbox(flag, "");
                            ui.ctx().accesskit_node_builder(res.id, |node| {
                                node.set_label(field_name);
                            });
                        }
                        SettingValue::Number(num) => {
                            let res = ui.add(egui::DragValue::new(num));
                            ui.ctx().accesskit_node_builder(res.id, |node| {
                                node.set_label(field_name);
                            });
                        }
                        SettingValue::Choice { selected, options } => {
                            let current = options.get(*selected).copied().unwrap_or("");
                            let res = egui::ComboBox::from_id_salt((part_id, state, setting.name))
                                .selected_text(current)
                                .show_ui(ui, |ui| {
                                    for (idx, opt) in options.iter().enumerate() {
                                        ui.selectable_value(selected, idx, *opt);
                                    }
                                });
                            ui.ctx().accesskit_node_builder(res.response.id, |node| {
                                node.set_label(field_name);
                            });
                        }
                    }
                }
                ui.end_row();
            }
        });
    }
}
