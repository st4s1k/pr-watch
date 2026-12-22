use crate::fields::{FieldKind, FieldPart, FieldSetting};
use crate::settingrow::{Edge, Edges, SettingRow};
use crate::settings::SettingsState;
use eframe::egui::{self, Ui};
use num_traits::ToPrimitive;
use prw_ui::parts;
use prw_ui::theme;

pub struct FieldShape<'a> {
    pub setting: &'a FieldSetting,
    pub settings: &'a SettingsState,
}

impl FieldShape<'_> {
    pub fn room(&self, ui: &Ui) -> f32 {
        let gap = ui.spacing().item_spacing.x;
        let parts = &self.setting.parts;
        let rooms = parts.iter().map(|part| {
            let words = self.setting.label_beside(part).or(part.unit());
            let words = words.map_or(theme::NO_GAP, |words| Self::words_width(ui, words) + gap);
            words + self.part_room(ui, part)
        });
        let gaps = parts.len().saturating_sub(1).to_f32().unwrap_or_default();
        rooms.sum::<f32>() + gaps * gap
    }

    pub fn edges(&self) -> Edges {
        let parts = &self.setting.parts;
        Edges {
            first: parts.first().map_or(Edge::Framed, |part| {
                Self::edge(part, self.setting.label_beside(part))
            }),
            last: parts
                .last()
                .map_or(Edge::Framed, |part| Self::edge(part, part.unit())),
        }
    }

    pub fn short_width(ui: &Ui, hint: &str) -> f32 {
        Self::framed_width(ui, hint).max(theme::KIT_FIELD_WIDTH / 3.0)
    }

    fn part_room(&self, ui: &Ui, part: &FieldPart) -> f32 {
        match part.kind {
            FieldKind::Text => theme::KIT_PREVIEW_MIN,
            FieldKind::Switch => SettingRow::checkbox_room(ui),
            FieldKind::Number | FieldKind::Clock => Self::short_width(ui, &part.default),
            FieldKind::Pick | FieldKind::Time => {
                let arrow = ui.spacing().icon_width + ui.spacing().icon_spacing;
                Self::framed_width(ui, part.words(self.settings.shown(part))) + arrow
            }
            FieldKind::Other
            | FieldKind::Empty
            | FieldKind::ProviderRules
            | FieldKind::Repos
            | FieldKind::Rules
            | FieldKind::Groups
            | FieldKind::Tool => theme::NO_GAP,
        }
    }

    fn edge(part: &FieldPart, words_outside: Option<&str>) -> Edge {
        if words_outside.is_none() && matches!(part.kind, FieldKind::Pick | FieldKind::Time) {
            Edge::Padded
        } else {
            Edge::Framed
        }
    }

    fn framed_width(ui: &Ui, words: &str) -> f32 {
        Self::words_width(ui, words) + 2.0 * ui.spacing().button_padding.x
    }

    fn words_width(ui: &Ui, words: &str) -> f32 {
        let font = egui::TextStyle::Body.resolve(ui.style());
        parts::text_width(ui.ctx(), words, font).ceil()
    }
}
