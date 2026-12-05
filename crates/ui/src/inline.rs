use crate::theme;
use egui::{
    text::LayoutJob, Color32, CornerRadius, FontId, Galley, Pos2, Rect, Response, Role, Sense,
    TextFormat, Ui, WidgetInfo,
};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Piece {
    Text(String),
    Code(String),
    Bold(Vec<Piece>),
}

enum Run<'a> {
    Text { text: &'a str, bold: bool },
    Code(&'a str),
}

enum Placed {
    Pill {
        rect: Rect,
        fill: Color32,
    },
    Galley {
        pos: Pos2,
        galley: Arc<Galley>,
        colour: Color32,
    },
}

pub struct InlineText;

impl InlineText {
    pub fn draw(ui: &mut Ui, pieces: &[Piece], colour: Color32) -> Response {
        let tokens = theme::tokens(ui.ctx());
        let max_width = ui.available_width().max(theme::BODY);
        let regular_font = theme::regular(theme::BODY);
        let bold_font = theme::semibold(theme::BODY);
        let code_font = FontId::monospace(theme::CODE_SIZE);
        let base_line_h = ui
            .painter()
            .layout_no_wrap("Ag".to_owned(), regular_font.clone(), colour)
            .size()
            .y
            + theme::CODE_PAD_Y
            + theme::CODE_PAD_Y;

        let mut runs = Vec::new();
        Self::collect_runs(pieces, false, &mut runs);

        let mut placed = Vec::new();
        let mut x = 0.0_f32;
        let mut y = 0.0_f32;
        let mut row_h = base_line_h;
        let mut max_x = 0.0_f32;
        let mut had_any = false;
        let mut after_wide = false;

        for run in runs {
            match run {
                Run::Code(code) => {
                    if code.is_empty() {
                        continue;
                    }
                    had_any = true;
                    let single =
                        ui.painter()
                            .layout_no_wrap(code.to_owned(), code_font.clone(), colour);
                    let pad_x = theme::CODE_PAD_X + theme::CODE_PAD_X;
                    let pad_y = theme::CODE_PAD_Y + theme::CODE_PAD_Y;
                    let pill_w = single.size().x + pad_x;
                    let pill_h = single.size().y + pad_y;

                    if pill_w <= max_width {
                        if x > 0.0 && x + pill_w > max_width {
                            y += row_h + theme::INLINE_LINE_GAP;
                            x = 0.0;
                            row_h = base_line_h;
                        }
                        let rect = Rect::from_min_size(Pos2::new(x, y), egui::vec2(pill_w, pill_h));
                        placed.push(Placed::Pill {
                            rect,
                            fill: tokens.raised,
                        });
                        placed.push(Placed::Galley {
                            pos: Pos2::new(x + theme::CODE_PAD_X, y + theme::CODE_PAD_Y),
                            galley: single,
                            colour,
                        });
                        x += pill_w;
                        row_h = row_h.max(pill_h);
                        max_x = max_x.max(x);
                    } else {
                        if x > 0.0 {
                            y += row_h + theme::INLINE_LINE_GAP;
                        }
                        let inner_w = (max_width - pad_x).max(theme::CODE_SIZE);
                        let mut job = LayoutJob::single_section(
                            code.to_owned(),
                            TextFormat::simple(code_font.clone(), colour),
                        );
                        job.wrap.max_width = inner_w;
                        job.wrap.break_anywhere = true;
                        let wrapped = ui.painter().layout_job(job);
                        let box_w = (wrapped.size().x + pad_x).min(max_width);
                        let box_h = wrapped.size().y + pad_y;
                        let rect = Rect::from_min_size(Pos2::new(0.0, y), egui::vec2(box_w, box_h));
                        placed.push(Placed::Pill {
                            rect,
                            fill: tokens.raised,
                        });
                        placed.push(Placed::Galley {
                            pos: Pos2::new(theme::CODE_PAD_X, y + theme::CODE_PAD_Y),
                            galley: wrapped,
                            colour,
                        });
                        max_x = max_x.max(box_w);
                        y += box_h + theme::INLINE_LINE_GAP;
                        x = 0.0;
                        row_h = base_line_h;
                        after_wide = true;
                    }
                }
                Run::Text { text, bold } => {
                    let font = if bold { &bold_font } else { &regular_font };
                    for (line_idx, raw_line) in text.split('\n').enumerate() {
                        if line_idx > 0 {
                            if x > 0.0 || !after_wide {
                                y += row_h + theme::INLINE_LINE_GAP;
                            }
                            after_wide = false;
                            x = 0.0;
                            row_h = base_line_h;
                            had_any = true;
                        }
                        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
                        for token in Self::tokens(line) {
                            let is_space = token.chars().all(char::is_whitespace);
                            if is_space && x == 0.0 {
                                continue;
                            }
                            had_any = true;
                            let single =
                                ui.painter()
                                    .layout_no_wrap(token.to_owned(), font.clone(), colour);
                            let width = single.size().x;
                            let height = single.size().y + theme::CODE_PAD_Y + theme::CODE_PAD_Y;

                            if x > 0.0 && x + width > max_width {
                                y += row_h + theme::INLINE_LINE_GAP;
                                x = 0.0;
                                row_h = base_line_h;
                                if is_space {
                                    continue;
                                }
                            }

                            if width <= max_width {
                                placed.push(Placed::Galley {
                                    pos: Pos2::new(x, y + theme::CODE_PAD_Y),
                                    galley: single,
                                    colour,
                                });
                                x += width;
                                row_h = row_h.max(height);
                                max_x = max_x.max(x);
                            } else {
                                let mut job = LayoutJob::single_section(
                                    token.to_owned(),
                                    TextFormat::simple(font.clone(), colour),
                                );
                                job.wrap.max_width = max_width;
                                job.wrap.break_anywhere = true;
                                let wrapped = ui.painter().layout_job(job);
                                let box_w = wrapped.size().x.min(max_width);
                                let box_h =
                                    wrapped.size().y + theme::CODE_PAD_Y + theme::CODE_PAD_Y;
                                placed.push(Placed::Galley {
                                    pos: Pos2::new(0.0, y + theme::CODE_PAD_Y),
                                    galley: wrapped,
                                    colour,
                                });
                                max_x = max_x.max(box_w);
                                y += box_h + theme::INLINE_LINE_GAP;
                                x = 0.0;
                                row_h = base_line_h;
                                after_wide = true;
                            }
                        }
                    }
                }
            }
        }

        let total_h = if !had_any {
            0.0
        } else if x > 0.0 {
            y + row_h
        } else {
            (y - theme::INLINE_LINE_GAP).max(base_line_h)
        };
        let total_w = max_x.min(max_width);
        let (rect, response) = ui.allocate_exact_size(egui::vec2(total_w, total_h), Sense::hover());

        let mut plain = String::new();
        for piece in pieces {
            Self::push_plain(piece, &mut plain);
        }
        response.widget_info(|| WidgetInfo::labeled(Role::Label, ui.is_enabled(), plain.clone()));

        let origin = rect.min.to_vec2();
        let corner = CornerRadius::same(theme::CODE_CORNER);
        for item in placed {
            match item {
                Placed::Pill { rect: r, fill } => {
                    ui.painter().rect_filled(r.translate(origin), corner, fill);
                }
                Placed::Galley {
                    pos,
                    galley,
                    colour: ink,
                } => {
                    ui.painter().galley(pos + origin, galley, ink);
                }
            }
        }
        response
    }

    fn collect_runs<'a>(pieces: &'a [Piece], bold: bool, out: &mut Vec<Run<'a>>) {
        for piece in pieces {
            match piece {
                Piece::Text(text) => out.push(Run::Text { text, bold }),
                Piece::Code(code) => out.push(Run::Code(code)),
                Piece::Bold(inner) => Self::collect_runs(inner, true, out),
            }
        }
    }

    fn tokens(text: &str) -> Vec<&str> {
        let mut out = Vec::new();
        let mut start = 0;
        let mut prev_ws = None;
        for (idx, ch) in text.char_indices() {
            let ws = ch.is_whitespace();
            if let Some(was_ws) = prev_ws {
                if ws != was_ws {
                    out.push(&text[start..idx]);
                    start = idx;
                }
            }
            prev_ws = Some(ws);
        }
        if start < text.len() {
            out.push(&text[start..]);
        }
        out
    }

    fn push_plain(piece: &Piece, out: &mut String) {
        match piece {
            Piece::Text(text) | Piece::Code(text) => out.push_str(text),
            Piece::Bold(inner) => {
                for child in inner {
                    Self::push_plain(child, out);
                }
            }
        }
    }
}
