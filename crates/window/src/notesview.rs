use crate::chattext::{Block, ChatText, ChatView};
use eframe::egui::{RichText, ScrollArea, Ui};
use prw_answers::whatsnew::Note;
use prw_ui::dialog::Dialog;
use prw_ui::theme::{self, semibold};
use std::path::PathBuf;

enum NoteChunk {
    NoteTitle(String),
    PartTitle(String),
    Block(Block),
    Space(f32),
}

impl NoteChunk {
    fn rows(count: usize) -> f32 {
        f32::from(u16::try_from(count.max(1)).unwrap_or(u16::MAX)) * theme::ROW
    }

    fn estimate_height(&self) -> f32 {
        match self {
            NoteChunk::NoteTitle(_) | NoteChunk::PartTitle(_) => theme::ROW,
            NoteChunk::Space(gap) => *gap,
            NoteChunk::Block(block) => match block {
                Block::Heading(_, _) => theme::ROW,
                Block::Bullets(items)
                | Block::Numbered(_, items)
                | Block::Quote(items)
                | Block::Paragraph(items) => Self::rows(items.len()),
                Block::Code(lines) => Self::rows(lines.len()),
                Block::Table(_, rows) => Self::rows(rows.len() + 1),
            },
        }
    }

    fn show(&self, ui: &mut Ui) -> Option<PathBuf> {
        match self {
            NoteChunk::NoteTitle(title) => {
                ui.label(RichText::new(title).font(semibold(theme::BODY)));
                None
            }
            NoteChunk::PartTitle(title) => {
                let t = theme::tokens(ui.ctx());
                ui.label(
                    RichText::new(title)
                        .font(semibold(theme::BODY))
                        .color(t.muted),
                );
                None
            }
            NoteChunk::Space(gap) => {
                ui.add_space(*gap);
                None
            }
            NoteChunk::Block(block) => {
                ChatView {
                    blocks: std::slice::from_ref(block),
                }
                .show(ui)
                .file
            }
        }
    }
}

#[derive(Default)]
pub struct ParsedNotes {
    source: Vec<Note>,
    chunks: Vec<NoteChunk>,
    heights: Vec<Option<f32>>,
    width: f32,
    parses: usize,
}

impl ParsedNotes {
    pub fn parse_count(&self) -> usize {
        self.parses
    }

    pub fn sync(&mut self, notes: &[Note]) {
        if self.source == notes {
            return;
        }
        self.source = notes.to_vec();
        self.chunks.clear();
        for note in notes {
            self.chunks.push(NoteChunk::NoteTitle(note.title.clone()));
            Self::push_blocks(&mut self.chunks, &note.lines);
            for part in &note.parts {
                self.chunks.push(NoteChunk::Space(theme::SECTION_GAP));
                self.chunks.push(NoteChunk::PartTitle(part.title.clone()));
                Self::push_blocks(&mut self.chunks, &part.lines);
            }
            self.chunks.push(NoteChunk::Space(theme::SECTION_GAP));
        }
        self.heights = vec![None; self.chunks.len()];
        self.parses += 1;
    }

    fn push_blocks(chunks: &mut Vec<NoteChunk>, lines: &[String]) {
        if lines.is_empty() {
            return;
        }
        for block in ChatText::blocks(&lines.join("\n\n")) {
            chunks.push(NoteChunk::Block(block));
        }
    }

    pub fn show(&mut self, ui: &mut Ui, notes: &[Note]) -> Option<PathBuf> {
        self.sync(notes);
        let area = ScrollArea::vertical().auto_shrink([false, true]);
        Dialog::list_viewport(ui, area, theme::DIALOG_LIST, |ui, viewport| {
            ui.spacing_mut().item_spacing.y = theme::SMALL_GAP;
            let width = ui.available_width();
            if (width - self.width).abs() > 1.0 {
                self.width = width;
                self.heights.fill(None);
            }
            let margin = theme::DIALOG_LIST * 0.5;
            let top = viewport.min.y - margin;
            let bottom = viewport.max.y + margin;
            let mut y = 0.0_f32;
            let mut pending_space = 0.0_f32;
            let mut file = None;
            for (at, chunk) in self.chunks.iter().enumerate() {
                let est = self.heights[at].unwrap_or_else(|| chunk.estimate_height());
                if y + est >= top && y <= bottom {
                    if pending_space > 0.0 {
                        ui.add_space(pending_space);
                        pending_space = 0.0;
                    }
                    let before = ui.cursor().top();
                    file = chunk.show(ui).or(file);
                    let actual = (ui.cursor().top() - before).max(0.0);
                    self.heights[at] = Some(actual);
                    y += actual;
                } else {
                    pending_space += est;
                    y += est;
                }
            }
            if pending_space > 0.0 {
                ui.add_space(pending_space);
            }
            file
        })
    }
}
