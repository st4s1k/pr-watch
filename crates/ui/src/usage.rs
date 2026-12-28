use crate::controls::face_width;
use crate::parts::{grid, pill_width, pill_within, text_width};
use crate::theme::{self, regular, semibold, Tone, BODY, NO_GAP, SMALL, SMALL_GAP};
use egui::{
    self, accesskit::Role, vec2, Align2, Color32, Context, CursorIcon, IdSalt, Label, RichText,
    Sense, Stroke, StrokeKind, Ui, WidgetInfo,
};
use num_traits::ToPrimitive;

const CELL_GAP: f32 = 48.0;

const MARK: egui::Vec2 = vec2(14.0, 10.0);

#[derive(Clone)]
pub struct FigurePill {
    pub words: String,
    pub tone: Tone,
    pub hover: String,
}

#[derive(Clone)]
pub struct Figure {
    pub name: String,
    pub value: String,
    pub tone: Tone,
    pub pills: Vec<FigurePill>,
    pub note: String,
}

pub fn figures(ui: &mut Ui, all: &[Figure]) {
    if all.is_empty() {
        return;
    }
    if ui.available_width() < row(ui, all) {
        let above = ui.available_width() < beside(ui, all);
        grid(ui, "figures", if above { 1 } else { 2 }, |ui| {
            for (i, f) in all.iter().enumerate() {
                let gap = if i == 0 { NO_GAP } else { SMALL_GAP };
                stacked(ui, f, above, gap);
            }
        });
    } else {
        let cell = cell(ui, all);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = CELL_GAP;
            for (i, f) in all.iter().enumerate() {
                ui.vertical(|ui| {
                    ui.set_width(cell);
                    grid(ui, &format!("figure {i}"), 1, |ui| {
                        stacked(ui, f, true, NO_GAP);
                    });
                });
            }
        });
    }
}

fn stacked(ui: &mut Ui, f: &Figure, above: bool, gap: f32) {
    let t = theme::tokens(ui.ctx());
    let name = |ui: &mut Ui| {
        ui.add_space(gap);
        ui.add(Label::new(RichText::new(&f.name).color(t.muted)).extend());
    };
    let body = |ui: &mut Ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let colour = if f.tone == Tone::Plain {
            t.text
        } else {
            f.tone.colour(t)
        };
        ui.add(Label::new(RichText::new(&f.value).font(semibold(BODY)).color(colour)).wrap());
        if !f.pills.is_empty() {
            ui.horizontal_wrapped(|ui| {
                for p in &f.pills {
                    let room = ui.max_rect().width();
                    let res = pill_within(ui, &p.words, p.tone, false, room, Sense::hover());
                    if !p.hover.is_empty() {
                        crate::widgets::tooltip(res, &p.hover);
                    } else if pill_width(ui.ctx(), &p.words) > room {
                        crate::widgets::tooltip(res, &p.words);
                    }
                }
            });
        }
        ui.add(Label::new(RichText::new(&f.note).color(t.faint)).wrap());
    };
    if above {
        ui.vertical(|ui| {
            name(ui);
            body(ui);
        });
    } else {
        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| name(ui));
        ui.vertical(|ui| {
            ui.add_space(gap);
            body(ui);
        });
    }
    ui.end_row();
}

fn widest_pill(ctx: &Context, f: &Figure) -> f32 {
    f.pills
        .iter()
        .map(|p| pill_width(ctx, &p.words))
        .fold(0.0, f32::max)
}

fn beside(ui: &Ui, rows: &[Figure]) -> f32 {
    let (ctx, gap) = (ui.ctx(), ui.spacing().item_spacing.x);
    let widest = |one: &dyn Fn(&Figure) -> f32| rows.iter().map(one).fold(0.0, f32::max);
    let value = widest(&|f| {
        text_width(ctx, &f.value, semibold(BODY))
            .max(text_width(ctx, &f.note, regular(BODY)))
            .max(widest_pill(ctx, f))
    });
    widest(&|f| text_width(ctx, &f.name, regular(BODY))) + value + gap + 4.0
}

fn cell(ui: &Ui, all: &[Figure]) -> f32 {
    let ctx = ui.ctx();
    all.iter()
        .map(|f| {
            text_width(ctx, &f.name, regular(BODY))
                .max(text_width(ctx, &f.value, semibold(BODY)))
                .max(text_width(ctx, &f.note, regular(BODY)))
                .max(widest_pill(ctx, f))
        })
        .fold(0.0, f32::max)
        + 4.0
}

fn row(ui: &Ui, all: &[Figure]) -> f32 {
    let n = all.len().to_f32().unwrap_or_default();
    n * cell(ui, all) + (n - 1.0) * CELL_GAP
}

#[derive(Clone)]
pub struct Swatch {
    pub name: String,
    pub colour: Color32,
    pub kind: Mark,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mark {
    Line,
    Dashed,
    Dotted,
    Stepped,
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

    pub fn stepped(name: impl Into<String>, colour: Color32) -> Self {
        Swatch {
            name: name.into(),
            colour,
            kind: Mark::Stepped,
        }
    }
}

pub fn swatch(ui: &mut Ui, s: &Swatch) {
    let (r, _) = ui.allocate_exact_size(vec2(MARK.x, MARK.y), Sense::hover());
    paint(ui, s, r);
}

fn paint(ui: &Ui, swatch: &Swatch, rect: egui::Rect) {
    let (y, painter) = (rect.center().y, ui.painter());
    match swatch.kind {
        Mark::Line => {
            painter.line_segment(
                [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
                (2.0, swatch.colour),
            );
        }
        Mark::Dashed => {
            for i in 0..3u8 {
                let x = rect.left() + f32::from(i) * 5.0;
                painter.line_segment(
                    [egui::pos2(x, y), egui::pos2(x + 3.0, y)],
                    (2.0, swatch.colour),
                );
            }
        }
        Mark::Dotted => {
            for i in 0..5u8 {
                painter.circle_filled(
                    egui::pos2(rect.left() + 1.0 + f32::from(i) * 3.0, y),
                    0.9,
                    swatch.colour,
                );
            }
        }
        Mark::Stepped => {
            let (lo_y, hi_y, mid_x) = (rect.bottom() - 2.0, rect.top() + 2.0, rect.center().x);
            let stroke = (1.75, swatch.colour);
            painter.line_segment(
                [egui::pos2(rect.left(), lo_y), egui::pos2(mid_x, lo_y)],
                stroke,
            );
            painter.line_segment([egui::pos2(mid_x, lo_y), egui::pos2(mid_x, hi_y)], stroke);
            painter.line_segment(
                [egui::pos2(mid_x, hi_y), egui::pos2(rect.right(), hi_y)],
                stroke,
            );
        }
        Mark::Ring => {
            painter.circle_stroke(rect.center(), 4.0, (1.5, swatch.colour));
        }
        Mark::Band => {
            painter.rect_filled(
                egui::Rect::from_center_size(rect.center(), vec2(10.0, 10.0)),
                2.0,
                swatch.colour,
            );
        }
    }
}

pub fn legend(ui: &mut Ui, all: &[Swatch]) {
    let t = theme::tokens(ui.ctx());
    let prev = ui.spacing().item_spacing.x;
    ui.spacing_mut().item_spacing.x = 8.0 + prev;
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
        let at_pos = egui::pos2(mark.right() + 6.0, r.center().y - galley.size().y / 2.0);
        ui.painter().galley(at_pos, galley, t.muted);
    }
    ui.spacing_mut().item_spacing.x = prev;
}

pub fn keep_beside(ui: &mut Ui, name: &str, control: f32) {
    let wide = text_width(ui.ctx(), name, regular(BODY)) + ui.spacing().item_spacing.x + control;
    if ui.available_size_before_wrap().x < wide && wide <= ui.max_rect().width() {
        ui.end_row();
        ui.set_row_height(theme::CONTROL_HIGH);
    }
}

pub fn keep_beside_list(ui: &mut Ui, name: &str, list: &str) {
    let face = face_width(ui.ctx(), IdSalt::new(list)).unwrap_or(ui.available_width());
    keep_beside(ui, name, face);
}

pub fn chart_pick(ui: &mut Ui, active: &str, has_5h: bool) -> Option<&'static str> {
    let t = theme::tokens(ui.ctx());
    let options: &[&str] = if has_5h {
        &["Week", "Day", "5h"]
    } else {
        &["Week", "Day"]
    };
    let selected = options
        .iter()
        .copied()
        .find(|opt| *opt == active)
        .unwrap_or("Week");
    let selected_fill = if theme::is_dark(t) { t.raised } else { t.panel };
    let high = theme::CONTROL_HIGH;
    let inset = f32::from(theme::TIGHT_MARGIN);
    let pad = theme::PAD;
    let forced = theme::forced_hover(ui.ctx());
    let mut picked = None;
    egui::Frame::new()
        .fill(t.well)
        .stroke(Stroke::new(theme::KIT_STROKE, t.edge))
        .corner_radius(theme::corner())
        .inner_margin(egui::Margin::symmetric(
            theme::TIGHT_MARGIN,
            theme::NO_MARGIN,
        ))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = theme::NO_GAP;
            for &opt in options {
                let on = selected == opt;
                let font = if on { semibold(BODY) } else { regular(BODY) };
                let w = text_width(ui.ctx(), opt, font.clone()) + pad * 2.0;
                let (rect, res) = ui.allocate_exact_size(vec2(w, high), Sense::click());
                res.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), on, opt));
                let paint = rect.shrink2(vec2(theme::NO_GAP, inset));
                if on {
                    ui.painter().rect(
                        paint,
                        theme::corner(),
                        selected_fill,
                        Stroke::new(theme::KIT_STROKE, t.edge),
                        StrokeKind::Inside,
                    );
                } else if res.hovered() || forced {
                    ui.painter().rect_filled(paint, theme::corner(), t.hover);
                }
                let ink = if on { t.text } else { t.muted };
                ui.painter()
                    .text(rect.center(), Align2::CENTER_CENTER, opt, font, ink);
                if res.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    picked = Some(opt);
                }
            }
        });
    picked
}
