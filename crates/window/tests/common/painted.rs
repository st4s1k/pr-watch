use eframe::egui::{epaint::TextShape, FontId, Rect, Shape};
use egui_kittest::Harness;

#[derive(Clone, Debug)]
pub struct Painted {
    pub words: String,
    pub rect: Rect,
    pub cut: bool,
    pub lines: usize,
    pub ink_left: f32,
    pub baseline: f32,
    pub font: FontId,
}

impl Painted {
    fn of(text: &TextShape) -> Self {
        let galley = &text.galley;
        let first = galley
            .rows
            .iter()
            .find_map(|row| Some(row.pos + row.glyphs.first()?.pos.to_vec2()))
            .unwrap_or_default();
        Self {
            words: galley.text().to_owned(),
            rect: galley.rect.translate(text.pos.to_vec2()),
            cut: galley.elided,
            lines: galley.rows.len(),
            ink_left: text.pos.x + first.x,
            baseline: text.pos.y + first.y,
            font: galley.job.sections[0].format.font_id.clone(),
        }
    }
}

pub fn painted<S>(harness: &Harness<'_, S>) -> Vec<Painted> {
    fn walk(shape: &Shape, found: &mut Vec<Painted>) {
        match shape {
            Shape::Text(text) => found.push(Painted::of(text)),
            Shape::Vec(items) => items.iter().for_each(|item| walk(item, found)),
            _ => {}
        }
    }
    let mut found = Vec::new();
    for clipped in &harness.output().shapes {
        walk(&clipped.shape, &mut found);
    }
    found
}

fn first<S>(harness: &Harness<'_, S>, words: &str, is: impl Fn(&str) -> bool) -> Painted {
    painted(harness)
        .into_iter()
        .find(|text| is(&text.words))
        .unwrap_or_else(|| panic!("{words:?} is not drawn"))
}

pub fn find<S>(harness: &Harness<'_, S>, words: &str) -> Painted {
    first(harness, words, |said| said == words)
}

pub fn within<S>(harness: &Harness<'_, S>, words: &str, place: Rect) -> Painted {
    painted(harness)
        .into_iter()
        .find(|text| text.words == words && place.contains_rect(text.rect))
        .unwrap_or_else(|| panic!("{words:?} is not drawn inside {place:?}"))
}

pub fn starting<S>(harness: &Harness<'_, S>, words: &str) -> Painted {
    first(harness, words, |said| said.starts_with(words))
}
