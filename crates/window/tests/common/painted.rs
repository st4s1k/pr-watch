use eframe::egui::{
    epaint::{ClippedShape, RectShape, TextShape},
    Color32, FontId, Rect, Shape,
};
use egui_kittest::Harness;

#[derive(Clone, Debug)]
pub struct PaintedLine {
    pub words: String,
    pub rect: Rect,
}

#[derive(Clone, Debug)]
pub struct Painted {
    pub words: String,
    pub rect: Rect,
    pub visual_rect: Rect,
    pub clip: Rect,
    pub cut: bool,
    pub lines: usize,
    pub rows: Vec<PaintedLine>,
    pub last_line: String,
    pub ink_left: f32,
    pub mesh_left: f32,
    pub baseline: f32,
    pub font: FontId,
    pub colour: Color32,
    pub inks: Vec<Color32>,
    pub faded: bool,
}

impl Painted {
    fn of(text: &TextShape, clip: Rect) -> Self {
        let galley = &text.galley;
        let at = text.pos.to_vec2();
        let first = galley
            .rows
            .iter()
            .find_map(|row| Some(row.pos + row.glyphs.first()?.pos.to_vec2()))
            .unwrap_or_default();
        let mesh_left = galley.rows.first().map_or(text.pos.x, |row| {
            text.pos.x + row.pos.x + row.visuals.mesh_bounds.left()
        });
        let colour = text.override_text_color.unwrap_or_else(|| {
            galley
                .job
                .sections
                .first()
                .map(|section| section.format.color)
                .filter(|colour| *colour != Color32::PLACEHOLDER)
                .unwrap_or(text.fallback_color)
        });
        let rows: Vec<PaintedLine> = galley
            .rows
            .iter()
            .map(|row| PaintedLine {
                words: row.text(),
                rect: row.rect_without_leading_space().translate(at),
            })
            .collect();
        Self {
            words: galley.text().to_owned(),
            rect: galley.rect.translate(at),
            visual_rect: text.visual_bounding_rect(),
            clip,
            cut: galley.elided,
            lines: galley.rows.len(),
            last_line: rows.last().map(|row| row.words.clone()).unwrap_or_default(),
            rows,
            ink_left: text.pos.x + first.x,
            mesh_left,
            baseline: text.pos.y + first.y,
            font: galley
                .job
                .sections
                .first()
                .map(|section| section.format.font_id.clone())
                .unwrap_or_default(),
            colour,
            inks: galley
                .job
                .sections
                .iter()
                .map(|section| section.format.color)
                .collect(),
            faded: text.opacity_factor < 1.0,
        }
    }
}

pub fn shapes(clipped: &[ClippedShape]) -> Vec<&Shape> {
    fn walk<'a>(shape: &'a Shape, found: &mut Vec<&'a Shape>) {
        match shape {
            Shape::Vec(items) => items.iter().for_each(|item| walk(item, found)),
            one => found.push(one),
        }
    }
    let mut found = Vec::new();
    for one in clipped {
        walk(&one.shape, &mut found);
    }
    found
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

pub fn words_ink_in<S>(harness: &Harness<'_, S>, words: &str, within: Rect) -> Option<Color32> {
    painted(harness)
        .into_iter()
        .find(|text| {
            text.words == words && !text.inks.is_empty() && within.contains(text.rect.center())
        })
        .map(|text| text.colour)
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
    first(harness, words, |said| {
        said.starts_with(words) || said.replace('\u{a0}', " ").starts_with(words)
    })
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
