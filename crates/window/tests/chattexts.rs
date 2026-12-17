use std::fmt::Write;

use eframe::egui::Rect;
use proptest::prelude::*;
use prw_core::jira::adf::to_adf;
use prw_window::adfmark::AdfMark;
use prw_window::chatcopy::{ChatCopy, GalleyKind, RecordedGalley, RecordedSpan, TableCell};
use prw_window::chatlinks::ChatLinks;
use prw_window::chattext::{Block, ChatText, Span};
use prw_window::heard::Heard;
use serde_json::json;
use testkit::Texts;

const INLINE_CODE_PAD: &str = "\u{2009}";

fn chat_texts() -> BoxedStrategy<String> {
    Texts::new()
        .pieces(&["PRJ-12", "acme/orders#7", "https://x.test/a.", "~/notes", "&lt;", "&#", "&#233;", "**bold**", "`code`"])
        .samples(&[
            "# Plan\n- one with `code` and **bold**\n- two [link](https://x.test/p) PRJ-12\n\n1. first\n2. second acme/orders#7\n> quoted &amp; text\n",
            "[`code`](https://x.test/a) and [\u{e9}](https://x.test/\u{e9})",
            "| a | b |\n|---|---|\n| **1** | [x](https://u.test) |\n\n```\nlet a = 1;\n```\nplain \u{e9}\u{2014} line\n",
        ])
        .strategy()
}

fn links() -> ChatLinks {
    ChatLinks {
        jira: "https://jira.test".into(),
        repos: [(
            "acme/orders".to_string(),
            "https://github.test/acme/orders".to_string(),
        )]
        .into(),
        projects: vec!["PRJ".into(), "ORD".into()],
    }
}

fn joined(spans: &[Span]) -> String {
    spans.iter().map(|span| span.text.as_str()).collect()
}

fn galley(lines: &[Vec<Span>], kind: GalleyKind) -> RecordedGalley {
    let mut text = String::new();
    let mut spans = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        if at > 0 {
            text.push('\n');
        }
        for span in line {
            let start = text.len();
            if span.code {
                let _ = write!(text, "{INLINE_CODE_PAD}{}{INLINE_CODE_PAD}", span.text);
            } else {
                text.push_str(&span.text);
            }
            spans.push(RecordedSpan {
                start,
                end: text.len(),
                bold: span.bold,
                code: span.code,
                link: span.link.clone(),
            });
        }
    }
    RecordedGalley {
        text,
        spans,
        kind,
        rect: Rect::ZERO,
    }
}

fn galleys(blocks: &[Block]) -> Vec<RecordedGalley> {
    let cell = |row, col| {
        GalleyKind::TableCell(TableCell {
            table: 0,
            row,
            col,
            cols: 2,
            header: row == 0,
        })
    };
    let mut out = Vec::new();
    for block in blocks {
        match block {
            Block::Heading(level, line) => {
                out.push(galley(
                    std::slice::from_ref(line),
                    GalleyKind::Heading(*level),
                ));
            }
            Block::Bullets(items) => out.extend(
                items
                    .iter()
                    .map(|item| galley(std::slice::from_ref(item), GalleyKind::Bullet)),
            ),
            Block::Numbered(first, items) => {
                out.extend(items.iter().enumerate().map(|(at, item)| {
                    galley(std::slice::from_ref(item), GalleyKind::Numbered(first + at))
                }));
            }
            Block::Quote(lines) => out.push(galley(lines, GalleyKind::Quote)),
            Block::Paragraph(lines) => out.push(galley(lines, GalleyKind::Plain)),
            Block::Code(lines) => out.push(RecordedGalley {
                text: lines.join("\n"),
                spans: Vec::new(),
                kind: GalleyKind::CodeBlock,
                rect: Rect::ZERO,
            }),
            Block::Table(head, rows) => {
                for (col, spans) in head.iter().enumerate() {
                    out.push(galley(std::slice::from_ref(spans), cell(0, col)));
                }
                for (row, cells) in rows.iter().enumerate() {
                    for (col, spans) in cells.iter().enumerate() {
                        out.push(galley(std::slice::from_ref(spans), cell(row + 1, col)));
                    }
                }
            }
        }
    }
    out
}

fn letters(text: &str, from: usize, to: usize) -> String {
    text.chars()
        .skip(from)
        .take(to.saturating_sub(from))
        .collect()
}

proptest! {
    #[test]
    fn a_chat_text_is_read_into_blocks_without_stopping(text in chat_texts()) {
        let blocks = ChatText::blocks(&text);
        prop_assert_eq!(ChatText::blocks(&text), blocks.clone());
        for line in text.lines() {
            let spans = ChatText::spans(line);
            let _ = ChatText::plain(&spans);
        }
    }

    #[test]
    fn linking_a_chat_text_keeps_every_letter_of_it(text in chat_texts()) {
        let mut blocks = ChatText::blocks(&text);
        let before = blocks.clone();
        links().blocks(&mut blocks);
        let all = |blocks: &[Block]| -> String {
            blocks.iter().map(|block| match block {
                Block::Heading(_, line) => joined(line),
                Block::Bullets(lines) | Block::Numbered(_, lines) | Block::Quote(lines) | Block::Paragraph(lines) =>
                    lines.iter().map(|line| joined(line)).collect(),
                Block::Table(head, rows) => head.iter().map(|cell| joined(cell)).chain(rows.iter().flatten().map(|cell| joined(cell))).collect(),
                Block::Code(lines) => lines.concat(),
            }).collect()
        };
        prop_assert_eq!(all(&blocks), all(&before));
    }

    #[test]
    fn a_selection_in_a_chat_text_is_rewritten_or_left_without_stopping(
        text in chat_texts(),
        first in any::<prop::sample::Index>(),
        last in any::<prop::sample::Index>(),
        from in any::<prop::sample::Index>(),
        to in any::<prop::sample::Index>(),
        other in chat_texts()
    ) {
        let all = galleys(&ChatText::blocks(&text));
        if all.is_empty() {
            prop_assert!(ChatCopy::rewrite(&all, &other, None).is_none());
            return Ok(());
        }
        let (a, b) = (first.index(all.len()), last.index(all.len()));
        let (a, b) = (a.min(b), a.max(b));
        let from = from.index(all[a].text.chars().count() + 1);
        let to = to.index(all[b].text.chars().count() + 1);
        let selected = if a == b {
            letters(&all[a].text, from.min(to), from.max(to))
        } else {
            let mut parts = vec![letters(&all[a].text, from, usize::MAX)];
            parts.extend(all[a + 1..b].iter().map(|one| one.text.clone()));
            parts.push(letters(&all[b].text, 0, to));
            parts.join("\n")
        };
        let _ = ChatCopy::rewrite(&all, &selected, None);
        let _ = ChatCopy::rewrite(&all, &selected.replace('\n', " "), None);
        let _ = ChatCopy::rewrite(&all, &other, None);
    }

    #[test]
    fn a_ticket_text_is_written_back_as_markdown_without_stopping(text in chat_texts()) {
        let doc = to_adf(&text);
        let _ = AdfMark::markdown(&doc);
        let _ = AdfMark::markdown(&json!(text));
        let wrapped = json!({"type": "doc", "content": [{"type": "paragraph", "content": [
            {"type": "text", "text": text.clone()},
            {"type": "text", "text": text, "marks": [{"type": "link", "attrs": {"href": "https://x.test/a b"}}]}
        ]}]});
        let _ = AdfMark::markdown(&wrapped);
    }

    #[test]
    fn what_was_clicked_is_read_from_any_text(
        text in Texts::new().pieces(&["card:", "url:", "/"]).samples(&["card:acme/orders/7", "url:https://x.test/\u{e9}"]).strategy()
    ) {
        let _ = Heard::of(Some(&text));
    }
}
