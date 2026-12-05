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

struct Flow<'u> {
    ui: &'u Ui,
    colour: Color32,
    max_width: f32,
    base_line_h: f32,
    raised: Color32,
    placed: Vec<Placed>,
    x: f32,
    y: f32,
    row_h: f32,
    max_x: f32,
    had_any: bool,
    after_wide: bool,
}

impl Flow<'_> {
    fn next_row(&mut self) {
        self.y += self.row_h + theme::INLINE_LINE_GAP;
        self.x = 0.0;
        self.row_h = self.base_line_h;
    }

    fn wrapped(&self, text: &str, font: &FontId, max_width: f32) -> Arc<Galley> {
        let mut job = LayoutJob::single_section(
            text.to_owned(),
            TextFormat::simple(font.clone(), self.colour),
        );
        job.wrap.max_width = max_width;
        job.wrap.break_anywhere = true;
        self.ui.painter().layout_job(job)
    }

    fn galley_at(&mut self, pos: Pos2, galley: Arc<Galley>) {
        self.placed.push(Placed::Galley {
            pos,
            galley,
            colour: self.colour,
        });
    }

    fn pill_at(&mut self, rect: Rect) {
        self.placed.push(Placed::Pill {
            rect,
            fill: self.raised,
        });
    }

    fn place_code(&mut self, code: &str) {
        if code.is_empty() {
            return;
        }
        self.had_any = true;
        let code_font = FontId::monospace(theme::CODE_SIZE);
        let single =
            self.ui
                .painter()
                .layout_no_wrap(code.to_owned(), code_font.clone(), self.colour);
        let pad_x = theme::CODE_PAD_X + theme::CODE_PAD_X;
        let pad_y = theme::CODE_PAD_Y + theme::CODE_PAD_Y;
        let pill_w = single.size().x + pad_x;
        let pill_h = single.size().y + pad_y;

        if pill_w <= self.max_width {
            if self.x > 0.0 && self.x + pill_w > self.max_width {
                self.next_row();
            }
            let (x, y) = (self.x, self.y);
            self.pill_at(Rect::from_min_size(
                Pos2::new(x, y),
                egui::vec2(pill_w, pill_h),
            ));
            self.galley_at(
                Pos2::new(x + theme::CODE_PAD_X, y + theme::CODE_PAD_Y),
                single,
            );
            self.x += pill_w;
            self.row_h = self.row_h.max(pill_h);
            self.max_x = self.max_x.max(self.x);
        } else {
            if self.x > 0.0 {
                self.y += self.row_h + theme::INLINE_LINE_GAP;
            }
            let inner_w = (self.max_width - pad_x).max(theme::CODE_SIZE);
            let wrapped = self.wrapped(code, &code_font, inner_w);
            let box_w = (wrapped.size().x + pad_x).min(self.max_width);
            let box_h = wrapped.size().y + pad_y;
            let y = self.y;
            self.pill_at(Rect::from_min_size(
                Pos2::new(0.0, y),
                egui::vec2(box_w, box_h),
            ));
            self.galley_at(Pos2::new(theme::CODE_PAD_X, y + theme::CODE_PAD_Y), wrapped);
            self.max_x = self.max_x.max(box_w);
            self.y += box_h + theme::INLINE_LINE_GAP;
            self.x = 0.0;
            self.row_h = self.base_line_h;
            self.after_wide = true;
        }
    }

    fn place_text(&mut self, text: &str, font: &FontId) {
        for (line_idx, raw_line) in text.split('\n').enumerate() {
            if line_idx > 0 {
                if self.x > 0.0 || !self.after_wide {
                    self.y += self.row_h + theme::INLINE_LINE_GAP;
                }
                self.after_wide = false;
                self.x = 0.0;
                self.row_h = self.base_line_h;
                self.had_any = true;
            }
            let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
            for token in InlineText::tokens(line) {
                self.place_token(token, font);
            }
        }
    }

    fn place_token(&mut self, token: &str, font: &FontId) {
        let is_space = token.chars().all(char::is_whitespace);
        if is_space && self.x == 0.0 {
            return;
        }
        self.had_any = true;
        let single = self
            .ui
            .painter()
            .layout_no_wrap(token.to_owned(), font.clone(), self.colour);
        let width = single.size().x;
        let height = single.size().y + theme::CODE_PAD_Y + theme::CODE_PAD_Y;

        if self.x > 0.0 && self.x + width > self.max_width {
            self.next_row();
            if is_space {
                return;
            }
        }

        if width <= self.max_width {
            let pos = Pos2::new(self.x, self.y + theme::CODE_PAD_Y);
            self.galley_at(pos, single);
            self.x += width;
            self.row_h = self.row_h.max(height);
            self.max_x = self.max_x.max(self.x);
        } else {
            let wrapped = self.wrapped(token, font, self.max_width);
            let box_w = wrapped.size().x.min(self.max_width);
            let box_h = wrapped.size().y + theme::CODE_PAD_Y + theme::CODE_PAD_Y;
            let pos = Pos2::new(0.0, self.y + theme::CODE_PAD_Y);
            self.galley_at(pos, wrapped);
            self.max_x = self.max_x.max(box_w);
            self.y += box_h + theme::INLINE_LINE_GAP;
            self.x = 0.0;
            self.row_h = self.base_line_h;
            self.after_wide = true;
        }
    }

    fn finish(self) -> (Vec<Placed>, f32, f32) {
        let total_h = if !self.had_any {
            0.0
        } else if self.x > 0.0 {
            self.y + self.row_h
        } else {
            (self.y - theme::INLINE_LINE_GAP).max(self.base_line_h)
        };
        (self.placed, self.max_x.min(self.max_width), total_h)
    }
}

pub struct InlineText;

impl InlineText {
    pub fn draw(ui: &mut Ui, pieces: &[Piece], colour: Color32) -> Response {
        let max_width = ui.available_width().max(theme::BODY);
        let regular_font = theme::regular(theme::BODY);
        let base_line_h = ui
            .painter()
            .layout_no_wrap("Ag".to_owned(), regular_font.clone(), colour)
            .size()
            .y
            + theme::CODE_PAD_Y
            + theme::CODE_PAD_Y;

        let mut runs = Vec::new();
        Self::collect_runs(pieces, false, &mut runs);

        let mut flow = Flow {
            ui,
            colour,
            max_width,
            base_line_h,
            raised: theme::tokens(ui.ctx()).raised,
            placed: Vec::new(),
            x: 0.0,
            y: 0.0,
            row_h: base_line_h,
            max_x: 0.0,
            had_any: false,
            after_wide: false,
        };
        let bold_font = theme::semibold(theme::BODY);
        for run in runs {
            match run {
                Run::Code(code) => flow.place_code(code),
                Run::Text { text, bold } => {
                    flow.place_text(text, if bold { &bold_font } else { &regular_font });
                }
            }
        }
        let (placed, total_w, total_h) = flow.finish();

        let (rect, response) = ui.allocate_exact_size(egui::vec2(total_w, total_h), Sense::hover());

        let mut plain = String::new();
        for piece in pieces {
            Self::push_plain(piece, &mut plain);
        }
        response.widget_info(|| WidgetInfo::labeled(Role::Label, ui.is_enabled(), plain.clone()));

        Self::paint(ui, placed, rect.min.to_vec2());
        response
    }

    fn paint(ui: &Ui, placed: Vec<Placed>, origin: egui::Vec2) {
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
