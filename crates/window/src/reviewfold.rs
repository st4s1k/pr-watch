use crate::myprs::{null_default, FoldRow};
use eframe::egui::{RichText, Ui};
use prw_ui::theme;
use serde::Deserialize;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Piece {
    #[serde(deserialize_with = "null_default")]
    pub text: String,
    #[serde(deserialize_with = "null_default")]
    pub b: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Fact {
    #[serde(deserialize_with = "null_default")]
    pub pieces: Vec<Piece>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct FactLine {
    #[serde(deserialize_with = "null_default")]
    pub mode: String,
    #[serde(deserialize_with = "null_default")]
    pub facts: Vec<Fact>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ReviewFacts {
    pub mac: FactLine,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct FixedHead {
    #[serde(deserialize_with = "null_default")]
    pub text: String,
    #[serde(deserialize_with = "null_default")]
    pub dir: String,
    #[serde(deserialize_with = "null_default")]
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct FixedItem {
    #[serde(deserialize_with = "null_default")]
    pub line: String,
    #[serde(deserialize_with = "null_default")]
    pub problem: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct FixedFile {
    pub head: FixedHead,
    #[serde(deserialize_with = "null_default")]
    pub items: Vec<FixedItem>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ReviewFixed {
    #[serde(deserialize_with = "null_default")]
    pub summary: String,
    #[serde(deserialize_with = "null_default")]
    pub files: Vec<FixedFile>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct SettledSection {
    #[serde(deserialize_with = "null_default")]
    pub heading: String,
    #[serde(deserialize_with = "null_default")]
    pub rows: Vec<FoldRow>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ReviewSettled {
    #[serde(deserialize_with = "null_default")]
    pub summary: String,
    #[serde(deserialize_with = "null_default")]
    pub count: usize,
    #[serde(deserialize_with = "null_default")]
    pub sections: Vec<SettledSection>,
}

pub fn facts_line(ui: &mut Ui, facts: &ReviewFacts) {
    let line = &facts.mac;
    if line.mode == "none" || line.facts.is_empty() {
        return;
    }
    let t = theme::tokens(ui.ctx());
    ui.add_space(theme::TIGHT_GAP);
    ui.horizontal_wrapped(|ui| {
        for piece in line.facts.iter().flat_map(|fact| &fact.pieces) {
            let text = RichText::new(&piece.text).color(t.muted);
            ui.label(if piece.b {
                text.font(theme::semibold(theme::BODY))
            } else {
                text
            });
        }
    });
}

pub fn fixed(ui: &mut Ui, fixed: &ReviewFixed) {
    let t = theme::tokens(ui.ctx());
    ui.add_space(theme::ROW_GAP);
    ui.label(
        RichText::new(&fixed.summary)
            .font(theme::semibold(theme::BODY))
            .color(t.text),
    );
    for file in &fixed.files {
        let place = if file.head.name.is_empty() {
            &file.head.text
        } else {
            &file.head.name
        };
        for item in &file.items {
            ui.add_space(theme::TIGHT_GAP);
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(place).color(t.muted));
                if !item.line.is_empty() {
                    ui.label(RichText::new(format!(":{}", item.line)).color(t.muted));
                }
                ui.label(RichText::new(&item.problem).color(t.text));
            });
        }
    }
}
