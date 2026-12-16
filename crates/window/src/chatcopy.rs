use eframe::egui::text_selection::LabelSelectionState;
use eframe::egui::{Context, Event, OutputCommand, Plugin, Pos2, Rect, Ui, ViewportId};
use std::collections::HashMap;

pub(crate) const INLINE_CODE_PAD: &str = "\u{2009}";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordedSpan {
    pub start: usize,
    pub end: usize,
    pub bold: bool,
    pub code: bool,
    pub link: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TableCell {
    pub table: usize,
    pub row: usize,
    pub col: usize,
    pub cols: usize,
    pub header: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GalleyKind {
    Plain,
    Heading(usize),
    Bullet,
    Numbered(usize),
    Quote,
    CodeBlock,
    TableCell(TableCell),
}

#[derive(Clone, Debug)]
pub struct RecordedGalley {
    pub text: String,
    pub spans: Vec<RecordedSpan>,
    pub kind: GalleyKind,
    pub rect: Rect,
}

#[derive(Clone, Debug)]
struct MatchedGalley {
    index: usize,
    start: usize,
    end: usize,
    sep_before: &'static str,
}

#[derive(Default)]
struct ViewportGalleys {
    galleys: Vec<RecordedGalley>,
    next_table: usize,
}

#[derive(Default)]
pub struct ChatCopy {
    viewports: HashMap<ViewportId, ViewportGalleys>,
}

impl Plugin for ChatCopy {
    fn debug_name(&self) -> &'static str {
        "ChatCopy"
    }

    fn on_begin_pass(&mut self, ui: &mut Ui) {
        let entry = self.viewports.entry(ui.ctx().viewport_id()).or_default();
        entry.galleys.clear();
        entry.next_table = 0;
    }

    fn on_end_pass(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx();
        let has_selection = ctx
            .plugin_or_default::<LabelSelectionState>()
            .lock()
            .has_selection();
        if !has_selection {
            return;
        }
        let Some(entry) = self.viewports.get(&ctx.viewport_id()) else {
            return;
        };
        if entry.galleys.is_empty() {
            return;
        }
        let pointer = ctx.input(|i| i.pointer.interact_pos());
        let got_copy = ctx.input(|i| i.events.iter().any(|e| matches!(e, Event::Copy)));
        ctx.output_mut(|out| {
            for cmd in &mut out.commands {
                match cmd {
                    OutputCommand::TextSelectionSettled(words) => {
                        if let Some(rewritten) = Self::rewrite(&entry.galleys, words, pointer) {
                            *words = rewritten;
                        }
                    }
                    OutputCommand::CopyText(words) if got_copy => {
                        if let Some(rewritten) = Self::rewrite(&entry.galleys, words, pointer) {
                            *words = rewritten;
                        }
                    }
                    _ => {}
                }
            }
        });
    }
}

impl ChatCopy {
    pub fn register(ctx: &Context) {
        let _ = ctx.plugin_or_default::<LabelSelectionState>();
        let _ = ctx.plugin_or_default::<Self>();
    }

    pub fn record(
        ctx: &Context,
        text: String,
        spans: Vec<RecordedSpan>,
        kind: GalleyKind,
        rect: Rect,
    ) {
        let plugin = ctx.plugin_or_default::<Self>();
        let mut lock = plugin.lock();
        let entry = lock.viewports.entry(ctx.viewport_id()).or_default();
        entry.galleys.push(RecordedGalley {
            text,
            spans,
            kind,
            rect,
        });
    }

    pub fn next_table(ctx: &Context) -> usize {
        let plugin = ctx.plugin_or_default::<Self>();
        let mut lock = plugin.lock();
        let entry = lock.viewports.entry(ctx.viewport_id()).or_default();
        let id = entry.next_table;
        entry.next_table += 1;
        id
    }

    pub fn rewrite(
        galleys: &[RecordedGalley],
        selected: &str,
        pointer: Option<Pos2>,
    ) -> Option<String> {
        if selected.is_empty() || galleys.is_empty() {
            return None;
        }
        let matched = Self::find_single(galleys, selected, pointer)
            .or_else(|| Self::find_multi(galleys, selected))?;
        Some(Self::render(galleys, &matched))
    }

    fn find_single(
        galleys: &[RecordedGalley],
        selected: &str,
        pointer: Option<Pos2>,
    ) -> Option<Vec<MatchedGalley>> {
        let mut candidates = Vec::new();
        for (index, galley) in galleys.iter().enumerate() {
            if let Some(start) = galley.text.find(selected) {
                candidates.push(MatchedGalley {
                    index,
                    start,
                    end: start + selected.len(),
                    sep_before: "",
                });
            }
        }
        if candidates.is_empty() {
            return None;
        }
        let best = if candidates.len() == 1 {
            candidates.remove(0)
        } else if let Some(pos) = pointer {
            candidates.into_iter().min_by(|a, b| {
                let da = galleys[a.index].rect.distance_sq_to_pos(pos);
                let db = galleys[b.index].rect.distance_sq_to_pos(pos);
                da.total_cmp(&db)
            })?
        } else {
            candidates.remove(0)
        };
        Some(vec![best])
    }

    fn find_multi(galleys: &[RecordedGalley], selected: &str) -> Option<Vec<MatchedGalley>> {
        let first_char = selected.chars().next()?;
        for start_idx in 0..galleys.len() {
            let text = &galleys[start_idx].text;
            if text.is_empty() {
                continue;
            }
            for (pos, _) in text.match_indices(first_char) {
                let suffix = &text[pos..];
                if suffix.len() >= selected.len() || !selected.starts_with(suffix) {
                    continue;
                }
                let mut acc = vec![MatchedGalley {
                    index: start_idx,
                    start: pos,
                    end: text.len(),
                    sep_before: "",
                }];
                if Self::match_rest(galleys, start_idx + 1, &selected[suffix.len()..], &mut acc) {
                    return Some(acc);
                }
            }
        }
        None
    }

    fn match_rest(
        galleys: &[RecordedGalley],
        mut idx: usize,
        rest: &str,
        acc: &mut Vec<MatchedGalley>,
    ) -> bool {
        while idx < galleys.len() && galleys[idx].text.is_empty() {
            idx += 1;
        }
        if idx >= galleys.len() {
            return false;
        }
        let text = &galleys[idx].text;
        for sep in ["\n\n", "\n", " ", ""] {
            let Some(after) = rest.strip_prefix(sep) else {
                continue;
            };
            if after.is_empty() {
                continue;
            }
            if text.starts_with(after) {
                acc.push(MatchedGalley {
                    index: idx,
                    start: 0,
                    end: after.len(),
                    sep_before: sep,
                });
                return true;
            }
            if let Some(next_rest) = after.strip_prefix(text.as_str()) {
                acc.push(MatchedGalley {
                    index: idx,
                    start: 0,
                    end: text.len(),
                    sep_before: sep,
                });
                if Self::match_rest(galleys, idx + 1, next_rest, acc) {
                    return true;
                }
                acc.pop();
            }
        }
        false
    }

    fn render(galleys: &[RecordedGalley], matched: &[MatchedGalley]) -> String {
        let mixed = matched.len() > 1;
        let mut out = String::new();
        let mut at = 0;
        while at < matched.len() {
            if let GalleyKind::TableCell(first_cell) = galleys[matched[at].index].kind {
                let mut end = at + 1;
                while end < matched.len() {
                    if let GalleyKind::TableCell(next_cell) = galleys[matched[end].index].kind {
                        if next_cell.table == first_cell.table {
                            end += 1;
                            continue;
                        }
                    }
                    break;
                }
                if at > 0 {
                    out.push_str(matched[at].sep_before);
                }
                if end - at == 1 {
                    let m = &matched[at];
                    out.push_str(&Self::format_spans(&galleys[m.index], m.start, m.end));
                } else {
                    out.push_str(&Self::render_table(galleys, &matched[at..end]));
                }
                at = end;
                continue;
            }
            let m = &matched[at];
            if at > 0 {
                out.push_str(m.sep_before);
            }
            out.push_str(&Self::render_one(&galleys[m.index], m.start, m.end, mixed));
            at += 1;
        }
        out
    }

    fn render_table(galleys: &[RecordedGalley], group: &[MatchedGalley]) -> String {
        let mut rows: Vec<(usize, bool, Vec<String>)> = Vec::new();
        for m in group {
            let GalleyKind::TableCell(cell) = galleys[m.index].kind else {
                continue;
            };
            let formatted = Self::format_spans(&galleys[m.index], m.start, m.end);
            if let Some(last) = rows.last_mut().filter(|(row, _, _)| *row == cell.row) {
                last.2.push(formatted);
            } else {
                rows.push((cell.row, cell.header, vec![formatted]));
            }
        }
        let mut lines = Vec::new();
        for (idx, (_, is_header, cells)) in rows.iter().enumerate() {
            lines.push(format!("| {} |", cells.join(" | ")));
            if *is_header && idx + 1 < rows.len() {
                let rule = vec!["---"; cells.len()].join(" | ");
                lines.push(format!("| {rule} |"));
            }
        }
        lines.join("\n")
    }

    fn render_one(galley: &RecordedGalley, start: usize, end: usize, mixed: bool) -> String {
        match galley.kind {
            GalleyKind::Plain | GalleyKind::TableCell(_) => Self::format_spans(galley, start, end),
            GalleyKind::Heading(level) => {
                let body = Self::format_spans(galley, start, end);
                if start == 0 {
                    format!("{} {body}", "#".repeat(level))
                } else {
                    body
                }
            }
            GalleyKind::Bullet => {
                let body = Self::format_spans(galley, start, end);
                if start == 0 {
                    format!("- {body}")
                } else {
                    body
                }
            }
            GalleyKind::Numbered(num) => {
                let body = Self::format_spans(galley, start, end);
                if start == 0 {
                    format!("{num}. {body}")
                } else {
                    body
                }
            }
            GalleyKind::Quote => Self::format_quote(galley, start, end),
            GalleyKind::CodeBlock => {
                let body = &galley.text[start..end];
                if mixed {
                    format!("```\n{body}\n```")
                } else {
                    body.to_string()
                }
            }
        }
    }

    fn format_quote(galley: &RecordedGalley, start: usize, end: usize) -> String {
        let mut out = Vec::new();
        let mut line_start = 0;
        for segment in galley.text.split('\n') {
            let line_end = line_start + segment.len();
            let ov_start = start.max(line_start);
            let ov_end = end.min(line_end);
            if ov_start < ov_end
                || (ov_start == ov_end
                    && ov_start == line_start
                    && start <= line_start
                    && line_end <= end)
            {
                let formatted = Self::format_spans(galley, ov_start, ov_end);
                if ov_start == line_start {
                    out.push(format!("> {formatted}"));
                } else {
                    out.push(formatted);
                }
            }
            line_start = line_end + 1;
        }
        out.join("\n")
    }

    fn format_spans(galley: &RecordedGalley, start: usize, end: usize) -> String {
        if galley.spans.is_empty() {
            return galley.text[start..end].replace(INLINE_CODE_PAD, "");
        }
        let mut out = String::new();
        let mut cursor = start;
        for span in &galley.spans {
            if span.end <= start {
                continue;
            }
            if span.start >= end {
                break;
            }
            if span.start > cursor {
                out.push_str(&galley.text[cursor..span.start]);
            }
            let ov_start = start.max(span.start);
            let ov_end = end.min(span.end);
            Self::push_span(&galley.text, span, ov_start, ov_end, &mut out);
            cursor = ov_end;
        }
        if cursor < end {
            out.push_str(&galley.text[cursor..end]);
        }
        out
    }

    fn push_span(
        text: &str,
        span: &RecordedSpan,
        ov_start: usize,
        ov_end: usize,
        out: &mut String,
    ) {
        let pad = INLINE_CODE_PAD.len();
        let (inner_start, inner_end) = if span.code && span.end >= span.start + pad * 2 {
            (span.start + pad, span.end - pad)
        } else {
            (span.start, span.end)
        };
        let full = ov_start <= inner_start && ov_end >= inner_end;
        let slice = &text[ov_start..ov_end];
        if let Some(url) = &span.link {
            if full {
                let inner = &text[inner_start..inner_end];
                if span.code {
                    out.push_str("[`");
                    out.push_str(inner);
                    out.push_str("`](");
                    out.push_str(url);
                    out.push(')');
                } else if inner == url {
                    out.push_str(inner);
                } else {
                    out.push('[');
                    out.push_str(inner);
                    out.push_str("](");
                    out.push_str(url);
                    out.push(')');
                }
            } else {
                out.push_str(&slice.replace(INLINE_CODE_PAD, ""));
            }
            return;
        }
        if span.code {
            if full {
                let inner = &text[inner_start..inner_end];
                out.push('`');
                out.push_str(inner);
                out.push('`');
            } else {
                out.push_str(&slice.replace(INLINE_CODE_PAD, ""));
            }
            return;
        }
        if span.bold {
            if !slice.is_empty() {
                out.push_str("**");
                out.push_str(slice);
                out.push_str("**");
            }
            return;
        }
        out.push_str(slice);
    }
}
