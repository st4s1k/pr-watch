// Shared Usage drawing parts: adaptive figure cells (one row when wide, one column when narrow), legend marks, and the
// wrapping legend row. Knows nothing of PR Watch's or the devboard's state.
use crate::parts::{grid, pill, text_width};
use crate::theme::{self, board::Tone, regular, semibold, BODY, SMALL};
use egui::{self, vec2, Color32, Label, RichText, Sense, Ui};

/// The gap between two figures' cells in a row
const CELL_GAP: f32 = 48.0;

const MARK: egui::Vec2 = vec2(14.0, 10.0);

/// One pill shown under a figure's value
#[derive(Clone)]
pub struct FigurePill {
    pub words: String,
    pub tone: Tone,
    pub hover: String,
}

/// One Usage figure: its name, value, tone, pills beside or under the value, and its note
#[derive(Clone)]
pub struct Figure {
    pub name: String,
    pub value: String,
    pub tone: Tone,
    pub pills: Vec<FigurePill>,
    pub note: String,
}

/// Figures in one row of cells packed to the left when each fits with its name above, else in one column
pub fn figures(ui: &mut Ui, all: &[Figure]) {
    if all.is_empty() {
        return;
    }
    if ui.available_width() < row(ui, all) {
        let above = ui.available_width() < beside(ui, all);
        grid(ui, "figures", if above { 1 } else { 2 }, |ui| {
            all.iter().for_each(|f| stacked(ui, f, above))
        });
    } else {
        let cell = cell(ui, all);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = CELL_GAP;
            for (i, f) in all.iter().enumerate() {
                ui.vertical(|ui| {
                    ui.set_width(cell);
                    grid(ui, &format!("figure {i}"), 1, |ui| stacked(ui, f, true));
                });
            }
        });
    }
}

/// One figure with its note under the value: name, then value with its pills and note beneath
fn stacked(ui: &mut Ui, f: &Figure, above: bool) {
    let t = theme::tokens(ui.ctx());
    let name = |ui: &mut Ui| ui.add(Label::new(RichText::new(&f.name).color(t.muted)).extend());
    let body = |ui: &mut Ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let colour = if f.tone == Tone::Plain {
            t.text
        } else {
            f.tone.colour_in(t)
        };
        ui.label(RichText::new(&f.value).font(semibold(BODY)).color(colour));
        if !f.pills.is_empty() {
            ui.horizontal_wrapped(|ui| {
                for p in &f.pills {
                    let res = pill(ui, &p.words, p.tone, false);
                    if !p.hover.is_empty() {
                        res.on_hover_text(&p.hover);
                    }
                }
            });
        }
        ui.label(RichText::new(&f.note).color(t.faint));
    };
    if above {
        ui.vertical(|ui| {
            name(ui);
            body(ui);
        });
    } else {
        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| name(ui));
        ui.vertical(body);
    }
    ui.end_row();
}

/// How wide a column of stacked figures must be for each name to stand beside its value
fn beside(ui: &Ui, rows: &[Figure]) -> f32 {
    let (ctx, gap) = (ui.ctx(), ui.spacing().item_spacing.x);
    let widest = |one: &dyn Fn(&Figure) -> f32| rows.iter().map(one).fold(0.0, f32::max);
    let value = widest(&|f| {
        text_width(ctx, &f.value, semibold(BODY)).max(text_width(ctx, &f.note, regular(BODY)))
    });
    widest(&|f| text_width(ctx, &f.name, regular(BODY))) + value + gap + 4.0
}

/// How wide one cell of a row must be for its figure to fit with its name above it
fn cell(ui: &Ui, all: &[Figure]) -> f32 {
    let ctx = ui.ctx();
    all.iter()
        .map(|f| {
            let pill = f
                .pills
                .iter()
                .map(|p| text_width(ctx, &p.words, semibold(SMALL)) + 12.0)
                .fold(0.0, f32::max);
            text_width(ctx, &f.name, regular(BODY))
                .max(text_width(ctx, &f.value, semibold(BODY)))
                .max(text_width(ctx, &f.note, regular(BODY)))
                .max(pill)
        })
        .fold(0.0, f32::max)
        + 4.0
}

/// How wide a row of figures must be: the cells and the gaps between them
fn row(ui: &Ui, all: &[Figure]) -> f32 {
    let n = all.len() as f32;
    n * cell(ui, all) + (n - 1.0) * CELL_GAP
}

/// A legend's mark: a line, a dashed line, or a band's square, in its colour, and its name
pub struct Swatch {
    pub name: String,
    pub colour: Color32,
    pub kind: Mark,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Line,
    Dashed,
    Dotted,
    Band,
    Ring,
}

impl Swatch {
    pub fn line(name: impl Into<String>, colour: Color32) -> Self {
        Swatch {
            name: name.into(),
            colour,
            kind: Mark::Line,
        }
    }

    pub fn dashed(name: impl Into<String>, colour: Color32) -> Self {
        Swatch {
            name: name.into(),
            colour,
            kind: Mark::Dashed,
        }
    }

    pub fn dotted(name: impl Into<String>, colour: Color32) -> Self {
        Swatch {
            name: name.into(),
            colour,
            kind: Mark::Dotted,
        }
    }

    pub fn ring(name: impl Into<String>, colour: Color32) -> Self {
        Swatch {
            name: name.into(),
            colour,
            kind: Mark::Ring,
        }
    }

    pub fn band(name: impl Into<String>, colour: Color32) -> Self {
        Swatch {
            name: name.into(),
            colour,
            kind: Mark::Band,
        }
    }
}

/// The mark alone, painted: no component draws a legend's line
pub fn swatch(ui: &mut Ui, s: &Swatch) {
    let (r, _) = ui.allocate_exact_size(vec2(MARK.x, MARK.y), Sense::hover());
    paint(ui, s, r);
}

fn paint(ui: &Ui, s: &Swatch, r: egui::Rect) {
    let (y, p) = (r.center().y, ui.painter());
    match s.kind {
        Mark::Line => {
            p.line_segment(
                [egui::pos2(r.left(), y), egui::pos2(r.right(), y)],
                (2.0, s.colour),
            );
        }
        Mark::Dashed => {
            for i in 0..3 {
                let x = r.left() + i as f32 * 5.0;
                p.line_segment([egui::pos2(x, y), egui::pos2(x + 3.0, y)], (2.0, s.colour));
            }
        }
        Mark::Dotted => {
            for i in 0..5 {
                p.circle_filled(
                    egui::pos2(r.left() + 1.0 + i as f32 * 3.0, y),
                    0.5,
                    s.colour,
                );
            }
        }
        Mark::Ring => {
            p.circle_stroke(r.center(), 4.0, (1.5, s.colour));
        }
        Mark::Band => {
            p.rect_filled(
                egui::Rect::from_center_size(r.center(), vec2(10.0, 10.0)),
                2.0,
                s.colour,
            );
        }
    }
}

/// What each line is: its mark and its name as one piece, so a row that wraps never parts them
pub fn legend(ui: &mut Ui, all: &[Swatch]) {
    let t = theme::tokens(ui.ctx());
    for s in all {
        let words =
            egui::WidgetText::from(RichText::new(&s.name).font(regular(SMALL)).color(t.muted));
        let galley = words.into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::TextStyle::Small,
        );
        let size = vec2(MARK.x + 6.0 + galley.size().x, galley.size().y.max(MARK.y));
        let (r, res) = ui.allocate_exact_size(size, Sense::hover());
        res.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, &s.name));
        let mark =
            egui::Rect::from_min_size(egui::pos2(r.left(), r.center().y - MARK.y / 2.0), MARK);
        paint(ui, s, mark);
        let at = egui::pos2(mark.right() + 6.0, r.center().y - galley.size().y / 2.0);
        ui.painter().galley(at, galley, t.muted);
        ui.add_space(8.0);
    }
}
