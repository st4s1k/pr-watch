use eframe::egui::{
    vec2, Align, Align2, Color32, CursorIcon, FontId, Frame, Grid, Layout, Margin, OpenUrl, Sense,
    Separator, Stroke, TextFormat, TextStyle, TextWrapMode, Ui,
};
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};
use prw_ui::codespan::{self, CodeJob, Coded};
use prw_ui::theme::{self, NO_GAP};
use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};
use std::iter::Peekable;

pub struct Markdown;

enum Piece<'a> {
    Prose(String),
    Table(Table<'a>),
}

struct Table<'a> {
    header: Vec<&'a str>,
    rows: Vec<Vec<&'a str>>,
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
enum Kind {
    #[default]
    Words,
    Code,
}

#[derive(Clone, Default, Debug, PartialEq)]
struct Span {
    text: String,
    bold: bool,
    italic: bool,
    strike: bool,
    kind: Kind,
    link: Option<String>,
}

enum Block {
    Text(Vec<Span>, Option<u8>),
    List(Option<u64>, Vec<Vec<Block>>),
    Quote(Vec<Block>),
    Rule,
    Fence(String),
}

struct Cells {
    header: Vec<Vec<Span>>,
    rows: Vec<Vec<Vec<Span>>>,
}

struct Ink {
    font: FontId,
    colour: Color32,
    strong: Color32,
}

type Events<'a> = Peekable<Parser<'a>>;

const LIST_GAP: f32 = 4.0;
const HEADING_STEP: f32 = 0.167;
const TEXT_LINE: f32 = 1.0;
const HOLLOW_LINE: f32 = 0.6;
const LIST_INDENT: f32 = 4.0;
const RULE_SPACE: f32 = 6.0;
const CELL_ROOM: f32 = 8.0;
const QUOTE_INDENT: i8 = 10;
const QUOTE_BAR: f32 = 3.0;
const QUOTE_BAR_INSET: f32 = 5.0;

impl Markdown {
    pub fn show(ui: &mut Ui, marks: &mut CommonMarkCache, md: &str) {
        for piece in Self::split(md) {
            match piece {
                Piece::Prose(text) => {
                    let max_w = ui.available_width().max(0.0);
                    let blocks = Self::blocks(&mut Self::events(&Self::line_breaks(&text)));
                    ui.scope(|ui| {
                        ui.set_max_width(max_w);
                        ui.style_mut().wrap_mode = Some(TextWrapMode::Wrap);
                        ui.spacing_mut().item_spacing = vec2(NO_GAP, NO_GAP);
                        ui.spacing_mut().interact_size.y = ui.text_style_height(&TextStyle::Body);
                        Self::draw(ui, marks, &blocks, false, 0);
                    });
                }
                Piece::Table(table) => Self::show_table(ui, &table),
            }
        }
    }

    pub fn line_breaks(md: &str) -> String {
        let mut code = false;
        let mut out = String::with_capacity(md.len());
        for line in md.lines() {
            code ^= line.trim_start().starts_with("```");
            out.push_str(line);
            out.push_str(if code || line.trim().is_empty() {
                "\n"
            } else {
                "  \n"
            });
        }
        out
    }

    fn events(md: &str) -> Events<'_> {
        Parser::new_ext(md, Options::ENABLE_STRIKETHROUGH).peekable()
    }

    fn blocks(events: &mut Events) -> Vec<Block> {
        let mut out = Vec::new();
        while let Some(event) = events.peek() {
            let block = match event {
                Event::End(TagEnd::Item | TagEnd::BlockQuote(_)) => {
                    events.next();
                    return out;
                }
                Event::Start(Tag::Paragraph) => {
                    events.next();
                    Self::paragraph(events, None)
                }
                Event::Start(Tag::Heading { level, .. }) => {
                    let level = *level as u8;
                    events.next();
                    Self::paragraph(events, Some(level))
                }
                Event::Start(Tag::BlockQuote(_)) => {
                    events.next();
                    Block::Quote(Self::blocks(events))
                }
                Event::Start(Tag::List(first)) => {
                    let first = *first;
                    events.next();
                    Block::List(first, Self::items(events))
                }
                Event::Start(Tag::CodeBlock(kind)) => {
                    let lang = match kind {
                        CodeBlockKind::Fenced(lang) => lang.to_string(),
                        CodeBlockKind::Indented => String::new(),
                    };
                    events.next();
                    Self::fence(events, &lang)
                }
                Event::Rule => {
                    events.next();
                    Block::Rule
                }
                _ => {
                    let spans = Self::inline(events);
                    if spans.is_empty() {
                        events.next();
                        continue;
                    }
                    Block::Text(spans, None)
                }
            };
            out.push(block);
        }
        out
    }

    fn paragraph(events: &mut Events, level: Option<u8>) -> Block {
        let spans = Self::inline(events);
        events.next();
        Block::Text(spans, level)
    }

    fn items(events: &mut Events) -> Vec<Vec<Block>> {
        let mut items = Vec::new();
        while let Some(event) = events.next() {
            match event {
                Event::Start(Tag::Item) => items.push(Self::blocks(events)),
                Event::End(TagEnd::List(_)) => break,
                _ => {}
            }
        }
        items
    }

    fn fence(events: &mut Events, lang: &str) -> Block {
        let mut code = String::new();
        while let Some(Event::Text(text)) = events.peek() {
            code.push_str(text);
            events.next();
        }
        events.next();
        Block::Fence(format!("````{lang}\n{code}````\n"))
    }

    fn inline(events: &mut Events) -> Vec<Span> {
        let mut out = Vec::new();
        let mut now = Span::default();
        while let Some(event) = events.peek() {
            let text = match event {
                Event::Text(t) | Event::InlineHtml(t) | Event::Html(t) => t.to_string(),
                Event::Code(t) => {
                    out.push(Span {
                        text: t.to_string(),
                        kind: Kind::Code,
                        ..now.clone()
                    });
                    events.next();
                    continue;
                }
                Event::SoftBreak => " ".to_string(),
                Event::HardBreak => "\n".to_string(),
                Event::Start(Tag::Emphasis) => {
                    now.italic = true;
                    String::new()
                }
                Event::End(TagEnd::Emphasis) => {
                    now.italic = false;
                    String::new()
                }
                Event::Start(Tag::Strong) => {
                    now.bold = true;
                    String::new()
                }
                Event::End(TagEnd::Strong) => {
                    now.bold = false;
                    String::new()
                }
                Event::Start(Tag::Strikethrough) => {
                    now.strike = true;
                    String::new()
                }
                Event::End(TagEnd::Strikethrough) => {
                    now.strike = false;
                    String::new()
                }
                Event::Start(Tag::Link { dest_url, .. }) => {
                    now.link = Some(dest_url.to_string());
                    String::new()
                }
                Event::End(TagEnd::Link) => {
                    now.link = None;
                    String::new()
                }
                Event::Start(Tag::Image { .. }) | Event::End(TagEnd::Image) => String::new(),
                _ => break,
            };
            if !text.is_empty() {
                out.push(Span {
                    text,
                    ..now.clone()
                });
            }
            events.next();
        }
        out
    }

    fn cell_spans(text: &str) -> Vec<Span> {
        let mut events = Self::events(text);
        events.next_if(|event| matches!(event, Event::Start(Tag::Paragraph)));
        Self::inline(&mut events)
    }

    fn ink(ui: &Ui, heading: Option<u8>, weak: bool) -> Ink {
        let style = ui.style();
        let body = TextStyle::Body.resolve(style);
        let strong = ui.visuals().strong_text_color();
        let colour = if weak {
            ui.visuals().weak_text_color()
        } else {
            ui.visuals().text_color()
        };
        let Some(level) = heading else {
            return Ink {
                font: body,
                colour,
                strong,
            };
        };
        let largest = TextStyle::Heading.resolve(style);
        let (font, bold) = match level {
            1 => (largest, true),
            2..=6 => {
                let share = HEADING_STEP * f32::from(7 - level);
                let size = body.size + (largest.size - body.size) * share;
                (FontId::new(size, body.family.clone()), level <= 4)
            }
            _ => (body, false),
        };
        Ink {
            font,
            colour: if bold { strong } else { colour },
            strong,
        }
    }

    fn coded(ui: &Ui, spans: &[Span], ink: &Ink) -> Coded {
        let mut job = CodeJob::new(ink.font.clone(), theme::CODE_SIZE.min(ink.font.size));
        for span in spans {
            let colour = if span.link.is_some() {
                ui.visuals().hyperlink_color
            } else if span.bold {
                ink.strong
            } else {
                ink.colour
            };
            let line = Stroke::new(TEXT_LINE, colour);
            let format = TextFormat {
                italics: span.italic,
                strikethrough: if span.strike { line } else { Stroke::NONE },
                underline: if span.link.is_some() {
                    line
                } else {
                    Stroke::NONE
                },
                ..TextFormat::simple(ink.font.clone(), colour)
            };
            if span.kind == Kind::Code {
                job.code(ui, &span.text, format);
            } else {
                job.plain(&span.text, format);
            }
        }
        job.finish()
    }

    fn text(ui: &mut Ui, spans: &[Span], ink: &Ink) {
        let shown = codespan::show(ui, Self::coded(ui, spans, ink), TextWrapMode::Wrap, false);
        let mut at = 0;
        let mut links = Vec::new();
        for span in spans {
            let end = at + span.text.chars().count();
            if let Some(url) = &span.link {
                links.push((at..end, url));
            }
            at = end;
        }
        if links.is_empty() {
            return;
        }
        let click = ui.interact(
            shown.response.rect,
            shown.response.id.with("link"),
            Sense::click(),
        );
        let Some(pointer) = click.hover_pos() else {
            return;
        };
        let index = shown.galley.cursor_from_pos(pointer - shown.pos).index.0;
        if let Some((_, url)) = links.iter().find(|(range, _)| range.contains(&index)) {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            if click.clicked() {
                ui.ctx().open_url(OpenUrl::new_tab(url.as_str()));
            }
            click.on_hover_text(url.as_str());
        }
    }

    fn draw(ui: &mut Ui, marks: &mut CommonMarkCache, blocks: &[Block], weak: bool, depth: usize) {
        let font = TextStyle::Body.resolve(ui.style());
        let gap = ui.fonts_mut(|f| {
            f.layout_no_wrap(" ".into(), font.clone(), Color32::TRANSPARENT)
                .size()
                .y
        });
        for (at, block) in blocks.iter().enumerate() {
            let heading = matches!(block, Block::Text(_, Some(_)));
            if at > 0 || heading {
                ui.add_space(gap);
            }
            match block {
                Block::Text(spans, level) => Self::text(ui, spans, &Self::ink(ui, *level, weak)),
                Block::List(first, items) => {
                    for (n, item) in (0..).zip(items) {
                        Self::item(ui, marks, first.map(|first| first + n), item, weak, depth);
                    }
                }
                Block::Quote(inner) => Self::quote(ui, marks, inner, gap),
                Block::Rule => {
                    ui.add_space(gap - RULE_SPACE);
                    ui.add(Separator::default().horizontal().spacing(RULE_SPACE));
                }
                Block::Fence(md) => {
                    let max_w = ui.available_width().max(0.0);
                    ui.scope(|ui| {
                        ui.set_max_width(max_w);
                        ui.spacing_mut().item_spacing = theme::GAP;
                        CommonMarkViewer::new().show(ui, marks, md);
                    });
                }
            }
        }
    }

    fn item(
        ui: &mut Ui,
        marks: &mut CommonMarkCache,
        number: Option<u64>,
        blocks: &[Block],
        weak: bool,
        depth: usize,
    ) {
        let nested = blocks
            .iter()
            .position(|block| matches!(block, Block::List(..)))
            .unwrap_or(blocks.len());
        let space = Self::space_width(ui);
        ui.horizontal_top(|ui| {
            ui.add_space(space * LIST_INDENT * f32::from(u16::try_from(depth).unwrap_or(0)));
            Self::marker(ui, number, depth, space);
            ui.add_space(LIST_GAP);
            ui.vertical(|ui| Self::draw(ui, marks, &blocks[..nested], weak, depth));
        });
        Self::draw(ui, marks, &blocks[nested..], weak, depth + 1);
    }

    fn space_width(ui: &Ui) -> f32 {
        let font = TextStyle::Body.resolve(ui.style());
        ui.fonts_mut(|f| f.glyph_width(&font, ' '))
    }

    fn marker(ui: &mut Ui, number: Option<u64>, depth: usize, space: f32) {
        let high = ui.text_style_height(&TextStyle::Body);
        let (rect, _) = ui.allocate_exact_size(vec2(space * LIST_INDENT, high), Sense::hover());
        let strong = ui.visuals().strong_text_color();
        let painter = ui.painter();
        match number {
            Some(number) => {
                painter.text(
                    rect.right_center(),
                    Align2::RIGHT_CENTER,
                    format!("{number}."),
                    TextStyle::Body.resolve(ui.style()),
                    strong,
                );
            }
            None if depth > 0 => {
                painter.circle(
                    rect.center(),
                    rect.height() / 6.0,
                    Color32::TRANSPARENT,
                    Stroke::new(HOLLOW_LINE, strong),
                );
            }
            None => {
                painter.circle_filled(rect.center(), rect.height() / 6.0, strong);
            }
        }
    }

    fn quote(ui: &mut Ui, marks: &mut CommonMarkCache, blocks: &[Block], gap: f32) {
        let bar = ui.visuals().weak_text_color();
        let framed = Frame::new()
            .outer_margin(Margin {
                left: QUOTE_INDENT,
                ..Margin::ZERO
            })
            .show(ui, |ui| {
                ui.add_space(gap);
                Self::draw(ui, marks, blocks, true, 0);
                ui.add_space(gap);
            });
        let rect = framed.response.rect;
        ui.painter().line_segment(
            [
                rect.left_top() + vec2(NO_GAP, QUOTE_BAR_INSET),
                rect.left_bottom() - vec2(NO_GAP, QUOTE_BAR_INSET),
            ],
            Stroke::new(QUOTE_BAR, bar),
        );
    }

    fn split(md: &str) -> Vec<Piece<'_>> {
        let lines: Vec<&str> = md.lines().collect();
        let mut blocks = Vec::new();
        let mut prose = Vec::new();
        let mut i = 0;
        let mut code = false;

        while i < lines.len() {
            let line = lines[i];
            if line.trim_start().starts_with("```") {
                code = !code;
                prose.push(line);
                i += 1;
                continue;
            }
            if !code && i + 1 < lines.len() && Self::is_separator(lines[i + 1]) {
                let header = Self::cells(line);
                let sep = Self::cells(lines[i + 1]);
                if !header.is_empty() && header.len() == sep.len() {
                    if !prose.is_empty() {
                        blocks.push(Piece::Prose(prose.join("\n")));
                        prose.clear();
                    }
                    let cols = header.len();
                    let mut rows = Vec::new();
                    i += 2;
                    while i < lines.len() && !lines[i].trim().is_empty() && lines[i].contains('|') {
                        let mut row = Self::cells(lines[i]);
                        row.resize(cols, "");
                        rows.push(row);
                        i += 1;
                    }
                    blocks.push(Piece::Table(Table { header, rows }));
                    continue;
                }
            }
            prose.push(line);
            i += 1;
        }
        if !prose.is_empty() {
            blocks.push(Piece::Prose(prose.join("\n")));
        }
        blocks
    }

    fn is_separator(line: &str) -> bool {
        let cells = Self::cells(line);
        !cells.is_empty()
            && cells.iter().all(|c| {
                !c.is_empty()
                    && c.contains('-')
                    && c.chars().all(|ch| matches!(ch, '-' | ':' | ' '))
            })
    }

    fn cells(line: &str) -> Vec<&str> {
        let trimmed = line.trim();
        if !trimmed.contains('|') {
            return Vec::new();
        }
        let inner = trimmed
            .strip_prefix('|')
            .unwrap_or(trimmed)
            .strip_suffix('|')
            .unwrap_or(trimmed.strip_prefix('|').unwrap_or(trimmed));
        inner.split('|').map(str::trim).collect()
    }

    fn words(spans: &[Span]) -> Vec<Vec<Span>> {
        let mut words = Vec::new();
        let mut word: Vec<Span> = Vec::new();
        for span in spans {
            for (at, part) in span.text.split(char::is_whitespace).enumerate() {
                if at > 0 && !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
                if !part.is_empty() {
                    word.push(Span {
                        text: part.to_string(),
                        ..span.clone()
                    });
                }
            }
        }
        if !word.is_empty() {
            words.push(word);
        }
        words
    }

    fn column_widths(ui: &Ui, table: &Cells, inner_w: f32) -> Vec<f32> {
        let t = theme::tokens(ui.ctx());
        let cols = table.header.len();
        let ink = Self::ink(ui, None, false);
        let ink = Ink {
            colour: t.muted,
            ..ink
        };
        let measure = |spans: &[Span]| Self::coded(ui, spans, &ink).width(ui) + CELL_ROOM;
        let mut nat = vec![0.0_f32; cols];
        let mut min_w = vec![0.0_f32; cols];
        for row in std::iter::once(&table.header).chain(&table.rows) {
            for (c, cell) in row.iter().enumerate() {
                nat[c] = nat[c].max(measure(cell));
                for word in Self::words(cell) {
                    min_w[c] = min_w[c].max(measure(&word));
                }
            }
        }
        let sum_nat: f32 = nat.iter().sum();
        if sum_nat <= inner_w {
            let extra = inner_w - sum_nat;
            let total = sum_nat.max(1.0);
            return nat.iter().map(|&w| w + extra * (w / total)).collect();
        }
        let sum_min: f32 = min_w.iter().sum();
        if sum_min >= inner_w {
            let scale = inner_w / sum_min.max(1.0);
            return min_w.iter().map(|&w| (w * scale).max(1.0)).collect();
        }
        let mut widths = min_w;
        let spare = inner_w - sum_min;
        let wants: Vec<f32> = nat
            .iter()
            .zip(&widths)
            .map(|(&n, &m)| (n - m).max(0.0))
            .collect();
        let sum_wants: f32 = wants.iter().sum();
        if sum_wants > 0.0 {
            for (w, want) in widths.iter_mut().zip(wants) {
                *w += spare * (want / sum_wants);
            }
        }
        widths
    }

    fn show_table(ui: &mut Ui, source: &Table<'_>) {
        let t = theme::tokens(ui.ctx());
        let cols = source.header.len();
        if cols == 0 {
            return;
        }
        let table = Cells {
            header: source.header.iter().map(|c| Self::cell_spans(c)).collect(),
            rows: source
                .rows
                .iter()
                .map(|row| row.iter().map(|c| Self::cell_spans(c)).collect())
                .collect(),
        };
        let frame = Frame::group(ui.style());
        let pad_x = f32::from(frame.inner_margin.left) + f32::from(frame.inner_margin.right);
        let gap_x = ui.spacing().item_spacing.x;
        let cols_f = f32::from(u16::try_from(cols).unwrap_or(u16::MAX));
        let inner_w = (ui.available_width() - pad_x - gap_x * (cols_f - 1.0)).max(cols_f);
        let widths = Self::column_widths(ui, &table, inner_w);
        let id = ui.scope_id().with("md_table").with(source.header.join("|"));
        let head = Ink {
            colour: t.text,
            strong: t.text,
            ..Self::ink(ui, None, false)
        };
        let body = Ink {
            colour: t.muted,
            strong: t.text,
            ..Self::ink(ui, None, false)
        };
        frame.show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            Grid::new(id)
                .striped(true)
                .num_columns(cols)
                .min_col_width(NO_GAP)
                .show(ui, |ui| {
                    for (c, cell) in table.header.iter().enumerate() {
                        Self::cell(ui, widths[c], cell, &head);
                    }
                    ui.end_row();
                    for row in &table.rows {
                        for (c, cell) in row.iter().enumerate() {
                            Self::cell(ui, widths[c], cell, &body);
                        }
                        ui.end_row();
                    }
                });
        });
    }

    fn cell(ui: &mut Ui, width: f32, spans: &[Span], ink: &Ink) {
        ui.allocate_ui_with_layout(vec2(width, NO_GAP), Layout::top_down(Align::Min), |ui| {
            ui.set_min_width(width);
            ui.set_max_width(width);
            Self::text(ui, spans, ink);
        });
    }
}
