use crate::chataddress::ChatAddress;
use crate::chatcopy::{ChatCopy, GalleyKind, RecordedSpan, TableCell, INLINE_CODE_PAD};
use crate::chattable::Column;
use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::text_selection::LabelSelectionState;
use eframe::egui::{
    Align, Color32, CursorIcon, Frame, Label, Margin, Pos2, Response, RichText, Role, ScrollArea,
    Sense, Stroke, Ui, Vec2, WidgetInfo,
};
use prw_ui::codeblock::CodeBlock;
use prw_ui::theme::{self, Palette};
use std::sync::Arc;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Span {
    pub text: String,
    pub bold: bool,
    pub code: bool,
    pub link: Option<String>,
}

impl Span {
    fn plain(text: &str) -> Span {
        Span {
            text: text.to_string(),
            ..Span::default()
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    Heading(usize, Vec<Span>),
    Bullets(Vec<Vec<Span>>),
    Numbered(usize, Vec<Vec<Span>>),
    Quote(Vec<Vec<Span>>),
    Code(Vec<String>),
    Table(Vec<Vec<Span>>, Vec<Vec<Vec<Span>>>),
    Paragraph(Vec<Vec<Span>>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RunKind {
    Heading(usize),
    Bullets,
    Numbered,
    Quote,
    Table,
    Code,
    Paragraph,
}

struct Run {
    kind: RunKind,
    lines: Vec<String>,
    start: usize,
}

pub struct ChatText;

impl ChatText {
    fn marked(rest: &str) -> Option<(usize, Span)> {
        if let Some(body) = rest.strip_prefix("**") {
            let end = body.find('*').filter(|end| *end > 0)?;
            return body[end..].starts_with("**").then(|| {
                (
                    end + 4,
                    Span {
                        bold: true,
                        ..Span::plain(&body[..end])
                    },
                )
            });
        }
        if let Some(body) = rest.strip_prefix('*') {
            let end = body.find('*').filter(|end| *end > 0)?;
            let inner = &body[..end];
            let edge = |c: Option<char>| c.is_some_and(|c| !c.is_whitespace());
            return (edge(inner.chars().next()) && edge(inner.chars().last())).then(|| {
                (
                    end + 2,
                    Span {
                        bold: true,
                        ..Span::plain(inner)
                    },
                )
            });
        }
        let body = rest.strip_prefix('[')?;
        let close = body.find(']')?;
        let label = &body[..close];
        let url = body[close..].strip_prefix("](")?;
        let end = url.find(')')?;
        let address = &url[..end];
        let known = ["http://", "https://", "file://", "mailto:"]
            .iter()
            .any(|scheme| address.starts_with(scheme));
        (known
            && !label.is_empty()
            && !label.contains('[')
            && !address.contains(char::is_whitespace))
        .then(|| {
            let code = label.len() > 2 && label.starts_with('`') && label.ends_with('`');
            let shown = if code {
                label[1..label.len() - 1].to_string()
            } else {
                Self::decode_entities(label)
            };
            (
                close + end + 4,
                Span {
                    text: shown,
                    code,
                    link: Some(address.to_string()),
                    ..Span::default()
                },
            )
        })
    }

    pub fn spans(line: &str) -> Vec<Span> {
        let mut out = Vec::new();
        let mut rest = line;
        while let Some(open) = rest.find('`') {
            let after = &rest[open + 1..];
            let linked = rest[..open]
                .ends_with('[')
                .then(|| Self::marked(&rest[open - 1..]))
                .flatten();
            if let Some((taken, span)) = linked {
                Self::inline(&rest[..open - 1], &mut out);
                out.push(span);
                rest = &rest[open - 1 + taken..];
            } else if let Some(close) = after.find('`').filter(|close| *close > 0) {
                Self::inline(&rest[..open], &mut out);
                out.push(Span {
                    code: true,
                    ..Span::plain(&after[..close])
                });
                rest = &after[close + 1..];
            } else {
                Self::inline(&rest[..=open], &mut out);
                rest = after;
            }
        }
        Self::inline(rest, &mut out);
        out
    }

    fn entity(rest: &str) -> Option<(usize, char)> {
        let body = rest.strip_prefix("&#")?;
        let end = body.find(';')?;
        let digits = &body[..end];
        if digits.is_empty() || digits.len() > 7 || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let code: u32 = digits.parse().ok()?;
        let ch = char::from_u32(code)?;
        Some((end + 3, ch))
    }

    fn decode_entities(text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(first) = rest.chars().next() {
            if let Some((taken, ch)) = Self::entity(rest) {
                out.push(ch);
                rest = &rest[taken..];
            } else {
                out.push(first);
                rest = &rest[first.len_utf8()..];
            }
        }
        out
    }

    fn inline(text: &str, out: &mut Vec<Span>) {
        let mut plain = String::new();
        let mut rest = text;
        while let Some(first) = rest.chars().next() {
            if let Some((taken, span)) = Self::marked(rest) {
                if !plain.is_empty() {
                    out.push(Span::plain(&std::mem::take(&mut plain)));
                }
                out.push(span);
                rest = &rest[taken..];
            } else if let Some((taken, decoded)) = Self::entity(rest) {
                plain.push(decoded);
                rest = &rest[taken..];
            } else {
                plain.push(first);
                rest = &rest[first.len_utf8()..];
            }
        }
        if !plain.is_empty() {
            out.push(Span::plain(&plain));
        }
    }

    pub fn plain(spans: &[Span]) -> String {
        spans.iter().map(|span| span.text.as_str()).collect()
    }

    fn cells(line: &str) -> Vec<Vec<Span>> {
        let inner = line.trim().trim_start_matches('|').trim_end_matches('|');
        inner
            .split('|')
            .map(|cell| Self::spans(cell.trim()))
            .collect()
    }

    fn is_rule(line: &str) -> bool {
        let line = line.trim();
        line.len() > 1
            && line.starts_with('|')
            && line.ends_with('|')
            && line
                .chars()
                .all(|c| matches!(c, '|' | '-' | ':' | ' ' | '\t'))
    }

    fn kind(line: &str) -> (RunKind, &str, usize) {
        let hashes = line.chars().take_while(|c| *c == '#').count().min(6);
        if hashes > 0 {
            return (RunKind::Heading(hashes), line[hashes..].trim_start(), 0);
        }
        for bullet in ["- ", "* "] {
            if let Some(words) = line.strip_prefix(bullet) {
                return (RunKind::Bullets, words.trim_start(), 0);
            }
        }
        let digits = line.chars().take_while(char::is_ascii_digit).count();
        if digits > 0 {
            let after = &line[digits..];
            if let Some(words) = after
                .strip_prefix(". ")
                .or_else(|| after.strip_prefix(") "))
            {
                return (
                    RunKind::Numbered,
                    words.trim_start(),
                    line[..digits].parse().unwrap_or(1),
                );
            }
        }
        if let Some(words) = line.strip_prefix('>') {
            return (RunKind::Quote, words.strip_prefix(' ').unwrap_or(words), 0);
        }
        (RunKind::Paragraph, line, 0)
    }

    pub fn blocks(text: &str) -> Vec<Block> {
        let rows: Vec<&str> = text.split('\n').collect();
        let mut runs: Vec<Run> = Vec::new();
        let mut open = false;
        let mut at = 0;
        while at < rows.len() {
            let line = rows[at];
            at += 1;
            if line.trim().is_empty() {
                open = false;
                continue;
            }
            let trimmed = line.trim_start();
            if trimmed.starts_with("```") {
                let indent = line.len() - trimmed.len();
                let mut code = Vec::new();
                while at < rows.len() && !rows[at].trim_start().starts_with("```") {
                    let row = rows[at];
                    let strip = row.bytes().take(indent).take_while(|b| *b == b' ').count();
                    code.push(row[strip..].to_string());
                    at += 1;
                }
                at += 1;
                runs.push(Run {
                    kind: RunKind::Code,
                    lines: code,
                    start: 0,
                });
                open = false;
                continue;
            }
            let (kind, words, number) = if line.starts_with('|') {
                (RunKind::Table, line, 0)
            } else {
                Self::kind(line)
            };
            let heading = matches!(kind, RunKind::Heading(_));
            match runs.last_mut() {
                Some(last) if open && last.kind == kind && !heading => {
                    last.lines.push(words.to_string());
                }
                _ => runs.push(Run {
                    kind,
                    lines: vec![words.to_string()],
                    start: number,
                }),
            }
            open = true;
        }
        runs.into_iter().map(Self::block).collect()
    }

    fn block(run: Run) -> Block {
        let Run { kind, lines, start } = run;
        let spans = |lines: &[String]| -> Vec<Vec<Span>> {
            lines.iter().map(|line| Self::spans(line)).collect()
        };
        match kind {
            RunKind::Code => Block::Code(lines),
            RunKind::Bullets => Block::Bullets(spans(&lines)),
            RunKind::Numbered => Block::Numbered(start, spans(&lines)),
            RunKind::Quote => Block::Quote(spans(&lines)),
            RunKind::Table => {
                let mut rows = lines.iter().filter(|line| !Self::is_rule(line));
                let head = rows.next().map_or_else(Vec::new, |line| Self::cells(line));
                Block::Table(head, rows.map(|line| Self::cells(line)).collect())
            }
            RunKind::Paragraph => Block::Paragraph(spans(&lines)),
            RunKind::Heading(level) => Block::Heading(
                level,
                lines
                    .first()
                    .map_or_else(Vec::new, |line| Self::spans(line)),
            ),
        }
    }
}

#[derive(Clone, Copy)]
struct Ink {
    text: Color32,
    size: f32,
    bold: bool,
}

impl Ink {
    fn plain(t: &Palette) -> Ink {
        Ink {
            text: t.text,
            size: theme::BODY,
            bold: false,
        }
    }
}

pub struct ChatView<'a> {
    pub blocks: &'a [Block],
}

fn combine(acc: Option<Response>, next: Option<Response>) -> Option<Response> {
    match (acc, next) {
        (Some(a), Some(b)) => Some(a.union(b)),
        (a, b) => a.or(b),
    }
}

const INLINE_CODE_WASH: f32 = 0.10;

struct BuiltJob<'a> {
    job: LayoutJob,
    links: Vec<(usize, usize, &'a str)>,
    spans: Vec<RecordedSpan>,
}

impl ChatView<'_> {
    pub fn show(&self, ui: &mut Ui) -> Option<Response> {
        crate::profile_fn!();
        ChatCopy::register(ui.ctx());
        ui.scope(|ui| {
            ui.style_mut().interaction.selectable_labels = true;
            let t = theme::tokens(ui.ctx());
            ui.spacing_mut().item_spacing.y = theme::SMALL_GAP;
            let mut merged = None;
            for (at, block) in self.blocks.iter().enumerate() {
                let response = match block {
                    Block::Heading(level, line) => {
                        if at > 0 {
                            ui.add_space(theme::ROW_GAP);
                        }
                        let ink = Ink {
                            size: if *level <= 2 {
                                theme::HEADING
                            } else {
                                theme::BODY
                            },
                            bold: true,
                            ..Ink::plain(t)
                        };
                        Some(Self::lines(
                            ui,
                            std::slice::from_ref(line),
                            ink,
                            GalleyKind::Heading(*level),
                        ))
                    }
                    Block::Paragraph(lines) => {
                        Some(Self::lines(ui, lines, Ink::plain(t), GalleyKind::Plain))
                    }
                    Block::Bullets(items) => Self::items(
                        ui,
                        items,
                        |_| "\u{2022}".to_string(),
                        |_| GalleyKind::Bullet,
                    ),
                    Block::Numbered(start, items) => {
                        let first = (*start).max(1);
                        Self::items(
                            ui,
                            items,
                            |at| format!("{}.", first + at),
                            |at| GalleyKind::Numbered(first + at),
                        )
                    }
                    Block::Quote(lines) => Some(Self::quote(ui, lines)),
                    Block::Code(lines) => Some(Self::code(ui, lines)),
                    Block::Table(head, rows) => Self::table(ui, head, rows),
                };
                merged = combine(merged, response);
            }
            merged
        })
        .inner
    }

    fn job<'a>(t: &Palette, lines: &'a [Vec<Span>], ink: Ink) -> BuiltJob<'a> {
        let mut job = LayoutJob::default();
        let breaks = lines.len().saturating_sub(1);
        let span_count: usize = lines.iter().map(Vec::len).sum();
        job.sections.reserve(span_count + breaks);
        job.text.reserve(
            lines
                .iter()
                .flatten()
                .map(|span| span.text.len())
                .sum::<usize>()
                + breaks,
        );
        let mut links = Vec::new();
        let mut recorded = Vec::with_capacity(span_count);
        let mut chars = 0;
        for (at, line) in lines.iter().enumerate() {
            if at > 0 {
                job.append(
                    "\n",
                    0.0,
                    TextFormat::simple(theme::regular(ink.size), ink.text),
                );
                chars += 1;
            }
            for span in line {
                let font = if span.code {
                    eframe::egui::FontId::monospace(theme::CODE_SIZE)
                } else if span.bold || ink.bold {
                    theme::semibold(ink.size)
                } else {
                    theme::regular(ink.size)
                };
                let mut format = TextFormat::simple(font, ink.text);
                if span.code {
                    format.background = t.text.gamma_multiply(INLINE_CODE_WASH);
                }
                if span.link.is_some() {
                    format.color = t.blue;
                    format.underline = Stroke::new(1.0, t.blue);
                }
                let byte_start = job.text.len();
                let length = if span.code {
                    let padded = format!("{INLINE_CODE_PAD}{}{INLINE_CODE_PAD}", span.text);
                    let count = padded.chars().count();
                    job.append(&padded, 0.0, format);
                    count
                } else {
                    job.append(&span.text, 0.0, format);
                    span.text.chars().count()
                };
                let byte_end = job.text.len();
                recorded.push(RecordedSpan {
                    start: byte_start,
                    end: byte_end,
                    bold: span.bold,
                    code: span.code,
                    link: span.link.clone(),
                });
                if let Some(address) = &span.link {
                    links.push((chars, chars + length, address.as_str()));
                }
                chars += length;
            }
        }
        BuiltJob {
            job,
            links,
            spans: recorded,
        }
    }

    fn plain_lines(lines: &[Vec<Span>]) -> String {
        lines
            .iter()
            .map(|line| ChatText::plain(line))
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn lines(ui: &mut Ui, lines: &[Vec<Span>], ink: Ink, kind: GalleyKind) -> Response {
        let t = theme::tokens(ui.ctx());
        let BuiltJob {
            mut job,
            links,
            spans,
        } = Self::job(t, lines, ink);
        job.wrap.max_width = ui.available_width();
        let galley = ui.painter().layout_job(job);
        let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::click_and_drag());
        ChatCopy::record(ui.ctx(), galley.text().to_string(), spans, kind, rect);
        let label = Self::plain_lines(lines);
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, label.as_str()));
        let at_link = |pos: Pos2| {
            let index = galley.cursor_from_pos(pos - rect.min).index.0;
            links
                .iter()
                .find(|(from, to, _)| (*from..*to).contains(&index))
                .map(|(_, _, address)| *address)
        };
        LabelSelectionState::label_text_selection(
            ui,
            &response,
            rect.min,
            Arc::clone(&galley),
            ink.text,
            Stroke::NONE,
        );
        if let Some(pos) = response.hover_pos() {
            if at_link(pos).is_some() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
        }
        if response.clicked() && !response.dragged() {
            if let Some(address) = response.interact_pointer_pos().and_then(at_link) {
                ChatAddress(address).open(ui.ctx());
            }
        }
        response
    }

    fn items(
        ui: &mut Ui,
        items: &[Vec<Span>],
        marker: impl Fn(usize) -> String,
        kind: impl Fn(usize) -> GalleyKind,
    ) -> Option<Response> {
        let t = theme::tokens(ui.ctx());
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = theme::ROW_GAP;
            let mut merged = None;
            for (at, item) in items.iter().enumerate() {
                let response = ui
                    .horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = theme::TIGHT_GAP;
                        let marker = marker(at);
                        let column = theme::PAD + theme::SMALL_GAP;
                        ui.allocate_ui_with_layout(
                            Vec2::new(column, theme::ROW),
                            eframe::egui::Layout::top_down(Align::RIGHT),
                            |ui| {
                                ui.add(
                                    Label::new(RichText::new(marker).color(t.muted))
                                        .selectable(false),
                                );
                            },
                        );
                        ui.vertical(|ui| {
                            Self::lines(ui, std::slice::from_ref(item), Ink::plain(t), kind(at))
                        })
                        .inner
                    })
                    .inner;
                merged = combine(merged, Some(response));
            }
            merged
        })
        .inner
    }

    fn quote(ui: &mut Ui, lines: &[Vec<Span>]) -> Response {
        let t = theme::tokens(ui.ctx());
        let response = Frame::new()
            .inner_margin(Margin {
                left: theme::SMALL_MARGIN,
                ..Margin::ZERO
            })
            .show(ui, |ui| {
                let ink = Ink {
                    text: t.muted,
                    ..Ink::plain(t)
                };
                Self::lines(ui, lines, ink, GalleyKind::Quote)
            })
            .inner;
        let rect = ui.min_rect();
        ui.painter()
            .vline(rect.left() + 1.0, rect.y_range(), Stroke::new(2.0, t.edge));
        response
    }

    fn code(ui: &mut Ui, lines: &[String]) -> Response {
        let joined = lines.join("\n");
        let response = CodeBlock::show(ui, &joined);
        ChatCopy::record(
            ui.ctx(),
            joined,
            Vec::new(),
            GalleyKind::CodeBlock,
            response.rect,
        );
        response
    }

    fn table(ui: &mut Ui, head: &[Vec<Span>], rows: &[Vec<Vec<Span>>]) -> Option<Response> {
        let t = theme::tokens(ui.ctx());
        let heading = Ink {
            bold: true,
            ..Ink::plain(t)
        };
        let all = || {
            std::iter::once((head, heading))
                .chain(rows.iter().map(|row| (row.as_slice(), Ink::plain(t))))
        };
        let mut columns = vec![Column::default(); all().map(|(row, _)| row.len()).max()?];
        for (row, ink) in all() {
            for (cell, column) in row.iter().zip(&mut columns) {
                let built = Self::job(t, std::slice::from_ref(cell), ink);
                column.fit(&ui.painter().layout_job(built.job));
            }
        }
        let table = ChatCopy::next_table(ui.ctx());
        let cols = columns.len();
        let gaps: f32 = columns.iter().skip(1).map(|_| theme::WIDE_GAP).sum();
        let available = ui.available_width();
        let widths = Column::widths(&columns, available - gaps);
        let total = widths.iter().sum::<f32>() + gaps;
        let draw_rows = |ui: &mut Ui| {
            ui.spacing_mut().item_spacing = Vec2::new(theme::WIDE_GAP, theme::ROW_GAP);
            let mut merged = None;
            for (row_idx, (row, ink)) in all().enumerate() {
                ui.horizontal_top(|ui| {
                    for (col_idx, (cell, width)) in row.iter().zip(&widths).enumerate() {
                        let kind = GalleyKind::TableCell(TableCell {
                            table,
                            row: row_idx,
                            col: col_idx,
                            cols,
                            header: row_idx == 0,
                        });
                        let response = ui.vertical(|ui| {
                            ui.set_width(*width);
                            Self::lines(ui, std::slice::from_ref(cell), ink, kind)
                        });
                        merged = combine(merged.take(), Some(response.inner));
                    }
                });
                if row_idx == 0 && !rows.is_empty() {
                    let (line, _) = ui
                        .allocate_exact_size(Vec2::new(total.min(available), 1.0), Sense::hover());
                    ui.painter().rect_filled(line, 0.0, t.hair);
                }
            }
            merged
        };
        if total > available + 1.0 {
            ScrollArea::horizontal()
                .id_salt(ui.next_auto_id())
                .show(ui, draw_rows)
                .inner
        } else {
            ui.scope(draw_rows).inner
        }
    }
}
