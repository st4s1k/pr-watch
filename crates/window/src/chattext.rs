// A chat message's words as Jira shows them (the page's `chatText`): `#` headings, `**bold**` and `*single stars*` (bold, as
// the ticket's body sends them), `code`, `[links](https://…)`, bullet and numbered lists, `|` tables, `>` quotes and ``` code
// blocks; the rest is paragraphs with a single line break kept. Only http(s) links are links, and nothing the session wrote runs.
use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{
    Align, Color32, CursorIcon, Frame, Grid, Margin, OpenUrl, Pos2, Role, Sense, Stroke, Ui, Vec2,
    WidgetInfo,
};
use prw_ui::theme::{self, Palette};

/// A stretch of one line: its words, and how they stand.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Span {
    pub text: String,
    pub bold: bool,
    pub code: bool,
    /// The address a link goes to.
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

/// One block of a message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    Heading(usize, Vec<Span>),
    Bullets(Vec<Vec<Span>>),
    Numbered(usize, Vec<Vec<Span>>),
    Quote(Vec<Vec<Span>>),
    Code(Vec<String>),
    /// The header row and the rows under it.
    Table(Vec<Vec<Span>>, Vec<Vec<Vec<Span>>>),
    Paragraph(Vec<Vec<Span>>),
}

/// What a run of lines is: a heading of a level (1 to 6), a bullet list, a numbered list, a quote, a table, code or a
/// paragraph.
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

/// Lines of one kind in a row, before they are read into a block: the kind, the lines without their markers, and the
/// number a numbered list starts at.
struct Run {
    kind: RunKind,
    lines: Vec<String>,
    start: usize,
}

/// A message's text, read into blocks.
pub struct ChatText;

impl ChatText {
    /// `**bold**`, `*bold*` or a link at the start of `rest`: how many bytes it takes and what it makes.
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
        let web = address.starts_with("http://") || address.starts_with("https://");
        (web && !label.is_empty() && !label.contains('[') && !address.contains(char::is_whitespace))
            .then(|| {
                (
                    close + end + 4,
                    Span {
                        link: Some(address.to_string()),
                        ..Span::plain(label)
                    },
                )
            })
    }

    /// A line cut into spans: what stands between two backticks is code, the rest is read for bold and links.
    pub fn spans(line: &str) -> Vec<Span> {
        let mut out = Vec::new();
        let mut rest = line;
        while let Some(open) = rest.find('`') {
            let after = &rest[open + 1..];
            match after.find('`').filter(|close| *close > 0) {
                Some(close) => {
                    Self::inline(&rest[..open], &mut out);
                    out.push(Span {
                        code: true,
                        ..Span::plain(&after[..close])
                    });
                    rest = &after[close + 1..];
                }
                // a mark with no mate stays plain text
                None => {
                    Self::inline(&rest[..=open], &mut out);
                    rest = after;
                }
            }
        }
        Self::inline(rest, &mut out);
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
            } else {
                plain.push(first);
                rest = &rest[first.len_utf8()..];
            }
        }
        if !plain.is_empty() {
            out.push(Span::plain(&plain));
        }
    }

    /// The text of the spans, as a screen reader reads it.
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

    /// The `|---|` line under a table's head.
    fn is_rule(line: &str) -> bool {
        let line = line.trim();
        line.len() > 1
            && line.starts_with('|')
            && line.ends_with('|')
            && line
                .chars()
                .all(|c| matches!(c, '|' | '-' | ':' | ' ' | '\t'))
    }

    /// The marker and the words of a line that starts a heading, bullet, numbered item or quote: its kind, its words and the
    /// number of an item.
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

    /// The text read into blocks: lines of one kind in a row become one list, quote, table or paragraph; a blank line ends
    /// the run, and a heading stands alone.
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
            if line.starts_with("```") {
                let mut code = Vec::new();
                while at < rows.len() && !rows[at].starts_with("```") {
                    code.push(rows[at].to_string());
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

/// How the words of one block are inked.
#[derive(Clone, Copy)]
struct Ink {
    text: Color32,
    size: f32,
    /// The whole block is bold: a heading, a table's head.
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

/// A message's blocks drawn over the free width.
pub struct ChatView<'a> {
    pub blocks: &'a [Block],
}

impl ChatView<'_> {
    pub fn show(&self, ui: &mut Ui) {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        ui.spacing_mut().item_spacing.y = theme::ROW_GAP;
        for block in self.blocks {
            match block {
                Block::Heading(level, line) => {
                    let ink = Ink {
                        size: if *level <= 2 {
                            theme::HEADING
                        } else {
                            theme::BODY
                        },
                        bold: true,
                        ..Ink::plain(t)
                    };
                    Self::lines(ui, std::slice::from_ref(line), ink);
                }
                Block::Paragraph(lines) => Self::lines(ui, lines, Ink::plain(t)),
                Block::Bullets(items) => Self::items(ui, items, |_| "\u{2022}".to_string()),
                Block::Numbered(start, items) => {
                    let first = (*start).max(1);
                    Self::items(ui, items, |at| format!("{}.", first + at));
                }
                Block::Quote(lines) => Self::quote(ui, lines),
                Block::Code(lines) => Self::code(ui, lines),
                Block::Table(head, rows) => Self::table(ui, head, rows),
            }
        }
    }

    /// Lines of spans as one run of text that wraps: a link in it opens in the browser.
    fn lines(ui: &mut Ui, lines: &[Vec<Span>], ink: Ink) {
        let t = theme::tokens(ui.ctx());
        let mut job = LayoutJob::default();
        job.wrap.max_width = ui.available_width();
        let breaks = lines.len().saturating_sub(1);
        job.sections
            .reserve(lines.iter().map(Vec::len).sum::<usize>() + breaks);
        job.text.reserve(
            lines
                .iter()
                .flatten()
                .map(|span| span.text.len())
                .sum::<usize>()
                + breaks,
        );
        // each link's range, in characters of the whole run
        let mut links: Vec<(usize, usize, &str)> = Vec::new();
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
                    format.background = t.raised;
                }
                if span.link.is_some() {
                    format.color = t.blue;
                    format.underline = Stroke::new(1.0, t.blue);
                }
                job.append(&span.text, 0.0, format);
                let length = span.text.chars().count();
                if let Some(address) = &span.link {
                    links.push((chars, chars + length, address.as_str()));
                }
                chars += length;
            }
        }
        let galley = ui.painter().layout_job(job);
        let sense = if links.is_empty() {
            Sense::hover()
        } else {
            Sense::click()
        };
        let (rect, response) = ui.allocate_exact_size(galley.size(), sense);
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, galley.text()));
        let at_link = |pos: Pos2| {
            let index = galley.cursor_from_pos(pos - rect.min).index.0;
            links
                .iter()
                .find(|(from, to, _)| (*from..*to).contains(&index))
                .map(|(_, _, address)| *address)
        };
        ui.painter().galley(rect.min, galley.clone(), ink.text);
        if let Some(pos) = response.hover_pos() {
            if at_link(pos).is_some() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
        }
        if response.clicked() {
            if let Some(address) = response.interact_pointer_pos().and_then(at_link) {
                ui.ctx().open_url(OpenUrl::new_tab(address));
            }
        }
    }

    /// A list: each item in a column beside its marker.
    fn items(ui: &mut Ui, items: &[Vec<Span>], marker: impl Fn(usize) -> String) {
        let t = theme::tokens(ui.ctx());
        for (at, item) in items.iter().enumerate() {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = theme::TIGHT_GAP;
                let marker = marker(at);
                let column = theme::PAD + theme::SMALL_GAP;
                ui.allocate_ui_with_layout(
                    Vec2::new(column, theme::ROW),
                    eframe::egui::Layout::top_down(Align::RIGHT),
                    |ui| {
                        ui.colored_label(t.muted, marker);
                    },
                );
                ui.vertical(|ui| Self::lines(ui, std::slice::from_ref(item), Ink::plain(t)));
            });
        }
    }

    fn quote(ui: &mut Ui, lines: &[Vec<Span>]) {
        let t = theme::tokens(ui.ctx());
        Frame::new()
            .inner_margin(Margin {
                left: theme::SMALL_GAP as i8,
                ..Margin::ZERO
            })
            .show(ui, |ui| {
                let ink = Ink {
                    text: t.muted,
                    ..Ink::plain(t)
                };
                Self::lines(ui, lines, ink);
            });
        let rect = ui.min_rect();
        ui.painter()
            .vline(rect.left() + 1.0, rect.y_range(), Stroke::new(2.0, t.edge));
    }

    fn code(ui: &mut Ui, lines: &[String]) {
        let t = theme::tokens(ui.ctx());
        Frame::new()
            .fill(t.raised)
            .corner_radius(theme::CODE_CORNER)
            .inner_margin(Margin::symmetric(
                theme::SMALL_GAP as i8,
                theme::TIGHT_GAP as i8,
            ))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.add(
                    eframe::egui::Label::new(
                        eframe::egui::RichText::new(lines.join("\n"))
                            .monospace()
                            .size(theme::CODE_SIZE)
                            .color(t.text),
                    )
                    .wrap(),
                );
            });
    }

    fn table(ui: &mut Ui, head: &[Vec<Span>], rows: &[Vec<Vec<Span>>]) {
        let t = theme::tokens(ui.ctx());
        Grid::new(ui.next_auto_id())
            .spacing(Vec2::new(theme::WIDE_GAP, theme::TIGHT_GAP))
            .show(ui, |ui| {
                let heading = Ink {
                    bold: true,
                    ..Ink::plain(t)
                };
                for cell in head {
                    Self::lines(ui, std::slice::from_ref(cell), heading);
                }
                ui.end_row();
                for row in rows {
                    for cell in row {
                        Self::lines(ui, std::slice::from_ref(cell), Ink::plain(t));
                    }
                    ui.end_row();
                }
            });
    }
}
