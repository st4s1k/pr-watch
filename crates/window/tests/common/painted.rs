use eframe::egui::{
    epaint::{RectShape, TextShape},
    Color32, FontId, Rect, Shape,
};
use egui_kittest::Harness;

#[derive(Clone, Debug)]
pub struct Painted {
    pub words: String,
    pub rect: Rect,
    pub clip: Rect,
    pub cut: bool,
    pub lines: usize,
    pub last_line: String,
    pub ink_left: f32,
    pub baseline: f32,
    pub font: FontId,
    pub colour: Color32,
}

impl Painted {
    fn of(text: &TextShape, clip: Rect) -> Self {
        let galley = &text.galley;
        let first = galley
            .rows
            .iter()
            .find_map(|row| Some(row.pos + row.glyphs.first()?.pos.to_vec2()))
            .unwrap_or_default();
        let colour = galley
            .job
            .sections
            .first()
            .map(|section| section.format.color)
            .filter(|colour| *colour != Color32::PLACEHOLDER)
            .or(text.override_text_color)
            .unwrap_or(text.fallback_color);
        Self {
            words: galley.text().to_owned(),
            rect: galley.rect.translate(text.pos.to_vec2()),
            clip,
            cut: galley.elided,
            lines: galley.rows.len(),
            last_line: galley.rows.last().map(|row| row.text()).unwrap_or_default(),
            ink_left: text.pos.x + first.x,
            baseline: text.pos.y + first.y,
            font: galley
                .job
                .sections
                .first()
                .map(|section| section.format.font_id.clone())
                .unwrap_or_default(),
            colour,
        }
    }
}

pub fn painted<S>(harness: &Harness<'_, S>) -> Vec<Painted> {
    fn walk(shape: &Shape, clip: Rect, found: &mut Vec<Painted>) {
        match shape {
            Shape::Text(text) => found.push(Painted::of(text, clip)),
            Shape::Vec(items) => items.iter().for_each(|item| walk(item, clip, found)),
            _ => {}
        }
    }
    let mut found = Vec::new();
    for clipped in &harness.output().shapes {
        walk(&clipped.shape, clipped.clip_rect, &mut found);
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

pub fn count<S>(harness: &Harness<'_, S>, words: &str) -> usize {
    painted(harness)
        .iter()
        .filter(|text| text.words == words)
        .count()
}

pub fn filled<S>(harness: &Harness<'_, S>) -> Vec<RectShape> {
    fn walk(shape: &Shape, found: &mut Vec<RectShape>) {
        match shape {
            Shape::Rect(rect) if rect.fill != Color32::TRANSPARENT => found.push(rect.clone()),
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

pub fn frame_around<S>(harness: &Harness<'_, S>, text: &Painted) -> RectShape {
    filled(harness)
        .into_iter()
        .filter(|frame| frame.rect.contains_rect(text.rect))
        .min_by(|one, other| one.rect.area().total_cmp(&other.rect.area()))
        .unwrap_or_else(|| panic!("nothing filled around {:?}", text.words))
}
