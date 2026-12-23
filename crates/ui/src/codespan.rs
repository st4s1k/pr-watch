use crate::theme::{self, Palette};
use egui::epaint::{CornerRadius, PathShape, PathStroke, RectShape, TextShape};
use egui::text::{LayoutJob, TextFormat};
use egui::text_selection::LabelSelectionState;
use egui::{
    pos2, Align, Color32, FontId, Galley, Label, Painter, Pos2, Rect, Response, Shape, Stroke,
    StrokeKind, TextWrapMode, Ui,
};
use std::f32::consts::{FRAC_PI_2, PI};
use std::sync::Arc;

const CORNER_STEPS: u8 = 5;

pub struct CodeJob {
    job: LayoutJob,
    code: Vec<bool>,
    owed: f32,
    plain_font: FontId,
    code_size: f32,
    line: Option<f32>,
    row_height: Option<f32>,
}

pub struct Coded {
    job: LayoutJob,
    code: Vec<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CodeBox {
    pub rect: Rect,
    pub open_left: bool,
    pub open_right: bool,
}

pub struct Laid {
    pub galley: Arc<Galley>,
    code: Vec<bool>,
}

impl CodeJob {
    pub fn new(plain_font: FontId, code_size: f32) -> Self {
        Self {
            job: LayoutJob::default(),
            code: Vec::new(),
            owed: 0.0,
            plain_font,
            code_size,
            line: None,
            row_height: None,
        }
    }

    fn baseline_line(&mut self, ui: &Ui) -> f32 {
        let code_font = FontId::monospace(self.code_size);
        let mut row_height = 0.0;
        let line = ui.ctx().fonts_mut(|f| {
            let base = f.layout_no_wrap("x".into(), self.plain_font.clone(), Color32::TRANSPARENT);
            let row = base.rows[0].glyphs[0].line_height + theme::INLINE_CODE_LINE_EXTRA;
            row_height = row;
            let mut plain_job = LayoutJob::default();
            plain_job.append(
                "x",
                0.0,
                TextFormat {
                    line_height: Some(row),
                    ..TextFormat::simple(self.plain_font.clone(), Color32::TRANSPARENT)
                },
            );
            let a = f.layout_job(plain_job);
            let b = f.layout_no_wrap("x".into(), code_font, Color32::TRANSPARENT);
            let (ga, gb) = (&a.rows[0].glyphs[0], &b.rows[0].glyphs[0]);
            let want = ga.pos.y;
            let line = 2.0 * (gb.font_face_ascent + row - 0.5 * gb.font_face_height - want);
            line.clamp(self.code_size / 2.0, row)
        });
        self.job.first_row_min_height = row_height;
        self.row_height = Some(row_height);
        line
    }

    pub fn plain(&mut self, text: &str, format: TextFormat) -> &mut Self {
        if text.is_empty() {
            return self;
        }
        let lead = std::mem::take(&mut self.owed);
        self.push(text, lead, format, false);
        self
    }

    pub fn code(&mut self, ui: &Ui, text: &str, format: TextFormat) -> &mut Self {
        if text.is_empty() {
            return self;
        }
        let line = self.line.unwrap_or_else(|| self.baseline_line(ui));
        self.line = Some(line);
        let format = TextFormat {
            font_id: FontId::monospace(self.code_size),
            background: Color32::TRANSPARENT,
            line_height: Some(line),
            valign: Align::Max,
            ..format
        };
        let lead = std::mem::take(&mut self.owed) + theme::CODE_GAP_X + theme::CODE_PAD_X;
        self.push(text, lead, format, true);
        self.owed = theme::CODE_PAD_X + theme::CODE_GAP_X;
        self
    }

    fn push(&mut self, text: &str, lead: f32, format: TextFormat, code: bool) {
        let before = self.job.sections.len();
        self.job.append(text, lead, format);
        if self.job.sections.len() > before {
            self.code.push(code);
        }
    }

    pub fn text_len(&self) -> usize {
        self.job.text.len()
    }

    pub fn finish(mut self) -> Coded {
        if self.owed > 0.0 {
            let format = TextFormat::simple(self.plain_font.clone(), Color32::TRANSPARENT);
            let owed = std::mem::take(&mut self.owed);
            self.push("", owed, format, false);
        }
        if let Some(row_height) = self.row_height {
            for (section, is_code) in self.job.sections.iter_mut().zip(&self.code) {
                if !is_code && section.format.line_height.is_none() {
                    section.format.line_height = Some(row_height);
                }
            }
        }
        Coded {
            job: self.job,
            code: self.code,
        }
    }
}

pub fn backticks(text: &str) -> Vec<(&str, bool)> {
    let lone = if text.matches('`').count() % 2 == 1 {
        text.rfind('`')
    } else {
        None
    };
    let (paired, rest) = text.split_at(lone.unwrap_or(text.len()));
    let mut out: Vec<_> = paired
        .split('`')
        .enumerate()
        .map(|(i, p)| (p, i % 2 == 1))
        .collect();
    out.push((rest, false));
    out.retain(|(p, _)| !p.is_empty());
    out
}

impl Coded {
    pub fn from_backticks(ui: &Ui, text: &str, font: FontId, colour: Color32) -> Self {
        let size = theme::INLINE_CODE_SIZE.min(font.size);
        let mut job = CodeJob::new(font.clone(), size);
        let format = TextFormat::simple(font, colour);
        for (piece, code) in backticks(text) {
            if code {
                job.code(ui, piece, format.clone());
            } else {
                job.plain(piece, format.clone());
            }
        }
        job.finish()
    }

    pub fn text(&self) -> &str {
        &self.job.text
    }

    pub fn marks(&self) -> &[bool] {
        &self.code
    }

    pub fn width(&self, ui: &Ui) -> f32 {
        ui.fonts_mut(|f| f.layout_job(self.job.clone()).size().x)
    }

    pub fn layout(mut self, ui: &Ui, max_width: f32) -> Laid {
        self.job.wrap.max_width = max_width;
        Laid {
            galley: ui.painter().layout_job(self.job),
            code: self.code,
        }
    }
}

impl Laid {
    pub fn paint_boxes(&self, painter: &Painter, pos: Pos2, p: &Palette) -> Vec<CodeBox> {
        paint_boxes(painter, pos, &self.galley, &self.code, p)
    }
}

struct Run {
    row: usize,
    x0: f32,
    x1: f32,
    open_left: bool,
    open_right: bool,
}

fn runs(galley: &Galley, code: &[bool], from: f32, to: f32) -> Vec<Run> {
    let mut ends = Vec::with_capacity(galley.job.sections.len());
    let mut total = 0;
    for section in &galley.job.sections {
        total += galley.job.text[section.byte_range.start.0..section.byte_range.end.0]
            .chars()
            .count();
        ends.push(total);
    }
    let section_at = |ci: usize| ends.partition_point(|&e| e <= ci);
    let is_code = |s: usize| code.get(s).copied().unwrap_or(false);
    let last_row = galley.rows.len().saturating_sub(1);
    let mut out: Vec<Run> = Vec::new();
    let mut ci = 0;
    let mut prev: Option<usize> = None;
    for (at, placed) in galley.rows.iter().enumerate() {
        let top = placed.pos.y;
        let bottom = top + placed.row.size.y;
        let count = placed.row.glyphs.len();
        if bottom < from {
            ci += count;
            prev = count.checked_sub(1).map(|_| section_at(ci - 1));
            if placed.ends_with_newline {
                ci += 1;
                prev = None;
            }
            continue;
        }
        if top > to {
            break;
        }
        let elided = galley.elided && at == last_row;
        let shown = if elided {
            count.saturating_sub(1)
        } else {
            count
        };
        let mut cur: Option<(usize, Run)> = None;
        for glyph in &placed.row.glyphs[..shown] {
            let s = section_at(ci);
            ci += 1;
            if !is_code(s) {
                out.extend(cur.take().map(|(_, run)| run));
            } else if let Some((_, run)) = cur.as_mut().filter(|(cs, _)| *cs == s) {
                if !glyph.chr.is_whitespace() {
                    run.x1 = glyph.pos.x + glyph.advance_width;
                }
            } else {
                out.extend(cur.take().map(|(_, run)| run));
                cur = Some((
                    s,
                    Run {
                        row: at,
                        x0: glyph.pos.x,
                        x1: glyph.pos.x + glyph.advance_width,
                        open_left: prev == Some(s),
                        open_right: false,
                    },
                ));
            }
            prev = Some(s);
        }
        if let Some((s, mut run)) = cur {
            run.open_right = !elided && !placed.ends_with_newline && section_at(ci) == s;
            out.push(run);
        }
        if placed.ends_with_newline {
            ci += 1;
            prev = None;
        }
    }
    out
}

fn arc(out: &mut Vec<Pos2>, centre: Pos2, r: f32, from: f32) {
    for i in 0..=CORNER_STEPS {
        let a = from + FRAC_PI_2 * f32::from(i) / f32::from(CORNER_STEPS);
        out.push(pos2(centre.x + r * a.cos(), centre.y + r * a.sin()));
    }
}

fn outline(rect: Rect, r: f32, left: bool, right: bool) -> Vec<Vec<Pos2>> {
    let (min, max) = (rect.min, rect.max);
    let corner = |centre: Pos2, from: f32| {
        let mut v = Vec::new();
        arc(&mut v, centre, r, from);
        v
    };
    let nw = corner(pos2(min.x + r, min.y + r), PI);
    let ne = corner(pos2(max.x - r, min.y + r), -FRAC_PI_2);
    let se = corner(pos2(max.x - r, max.y - r), 0.0);
    let sw = corner(pos2(min.x + r, max.y - r), FRAC_PI_2);
    match (left, right) {
        (true, true) => vec![[nw, ne, se, sw].concat()],
        (true, false) => {
            let mut v = vec![pos2(max.x, max.y)];
            v.extend(sw);
            v.extend(nw);
            v.push(pos2(max.x, min.y));
            vec![v]
        }
        (false, true) => {
            let mut v = vec![pos2(min.x, min.y)];
            v.extend(ne);
            v.extend(se);
            v.push(pos2(min.x, max.y));
            vec![v]
        }
        (false, false) => vec![
            vec![pos2(min.x, min.y), pos2(max.x, min.y)],
            vec![pos2(min.x, max.y), pos2(max.x, max.y)],
        ],
    }
}

pub fn paint_boxes(
    painter: &Painter,
    pos: Pos2,
    galley: &Galley,
    code: &[bool],
    p: &Palette,
) -> Vec<CodeBox> {
    let fill = p.text.gamma_multiply(theme::CODE_WASH);
    let edge = p.text.gamma_multiply(theme::CODE_EDGE);
    let clip = painter.clip_rect();
    let all = runs(galley, code, clip.min.y - pos.y, clip.max.y - pos.y);
    let mut boxes = Vec::with_capacity(all.len());
    let radius = f32::from(theme::CODE_CORNER);
    let stroke = Stroke::new(theme::CODE_EDGE_WIDTH, edge);
    for run in all {
        let placed = &galley.rows[run.row];
        let top = pos.y + placed.pos.y + theme::CODE_INSET_Y;
        let bottom = pos.y + placed.pos.y + placed.row.size.y - theme::CODE_INSET_Y;
        let left = pos.x + run.x0
            - if run.open_left {
                0.0
            } else {
                theme::CODE_PAD_X
            };
        let right = pos.x
            + run.x1
            + if run.open_right {
                0.0
            } else {
                theme::CODE_PAD_X
            };
        let rect = Rect::from_min_max(pos2(left, top), pos2(right, bottom));
        let (closed_l, closed_r) = (!run.open_left, !run.open_right);
        boxes.push(CodeBox {
            rect,
            open_left: run.open_left,
            open_right: run.open_right,
        });
        let corner = |closed: bool| if closed { theme::CODE_CORNER } else { 0 };
        painter.add(RectShape::filled(
            rect,
            CornerRadius {
                nw: corner(closed_l),
                sw: corner(closed_l),
                ne: corner(closed_r),
                se: corner(closed_r),
            },
            fill,
        ));
        if closed_l && closed_r {
            painter.add(RectShape::stroke(
                rect,
                CornerRadius::same(theme::CODE_CORNER),
                stroke,
                StrokeKind::Inside,
            ));
        } else {
            let inner = rect.shrink(theme::CODE_EDGE_WIDTH / 2.0);
            for points in outline(
                inner,
                radius - theme::CODE_EDGE_WIDTH / 2.0,
                closed_l,
                closed_r,
            ) {
                painter.add(Shape::Path(PathShape {
                    points,
                    closed: false,
                    fill: Color32::TRANSPARENT,
                    stroke: PathStroke::from(stroke),
                }));
            }
        }
    }
    boxes
}

pub struct Shown {
    pub response: Response,
    pub pos: Pos2,
    pub galley: Arc<Galley>,
}

pub fn label(ui: &mut Ui, coded: Coded, mode: TextWrapMode, tip: bool) -> Response {
    show(ui, coded, mode, tip).response
}

pub fn show(ui: &mut Ui, coded: Coded, mode: TextWrapMode, tip: bool) -> Shown {
    let Coded { job, code } = coded;
    let (pos, galley, mut response) = Label::new(job).wrap_mode(mode).layout_in_ui(ui);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Label, ui.is_enabled(), galley.text())
    });
    if !ui.is_rect_visible(response.rect) {
        return Shown {
            response,
            pos,
            galley,
        };
    }
    if tip && galley.elided {
        let full = LayoutJob {
            sections: galley.job.sections.clone(),
            text: galley.job.text.clone(),
            ..LayoutJob::default()
        };
        response = response.on_hover_text(full);
    }
    let p = theme::tokens(ui.ctx());
    paint_boxes(ui.painter(), pos, &galley, &code, p);
    let colour = ui.visuals().text_color();
    if ui.style().interaction.selectable_labels {
        LabelSelectionState::label_text_selection(
            ui,
            &response,
            pos,
            Arc::clone(&galley),
            colour,
            Stroke::NONE,
        );
    } else {
        ui.painter()
            .add(TextShape::new(pos, Arc::clone(&galley), colour));
    }
    Shown {
        response,
        pos,
        galley,
    }
}
