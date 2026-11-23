// Expand: the whole ticket in a dialog over the window, read only, as the page's side column shows it: the key as a link to
// Jira and the title, the facts (status, priority, assignee, type, sprint, points, parent), the decisions of the story, the
// description and the comments, newest last. The dialog is about 80 % of the window's width and height, the window dimmed
// behind it; Close, Escape and a press on the dim close it. The facts come with the ticket's row; the comments are read from
// Jira through `prw` when it opens. A ticket that leaves the list closes it.
use crate::decisionbox::DecisionBox;
use crate::expand::{Adf, Block, BlockKind, Comment, Comments, ExpandView, Run};
use crate::ticketasks::TicketAsks;
use crate::ticketrow::status_ink;
use crate::tickets::{Decision, Side, TicketRow, Tickets};
use eframe::egui::{
    self, containers::Sides, Context, Frame, Id, Margin, Modal, RichText, ScrollArea, Ui, Vec2,
};
use prw_ui::controls;
use prw_ui::icons::Icon;
use prw_ui::theme::{self, Palette};
use prw_ui::widgets;
use std::time::Duration;

/// How soon comments still being read are looked at again.
const READING_AGAIN: Duration = Duration::from_millis(100);

/// How far a reply, a list's inner list or a quote stands in, in points.
const INDENT: f32 = 18.0;

/// The ticket open in Expand.
pub struct ExpandDialog;

impl ExpandDialog {
    /// Draws the dialog while a ticket is open, over its row in the list `tickets` holds now (none once it left the list: the
    /// dialog closes). Close, Escape and a press outside close it.
    pub fn show(
        ctx: &Context,
        slot: &mut Option<ExpandView>,
        tickets: Option<&Tickets>,
        asks: &mut TicketAsks,
    ) {
        let Some(view) = slot.as_mut() else {
            return;
        };
        let Some(tickets) = tickets else {
            return; // no answer yet: the dialog waits for the list that holds the ticket
        };
        let Some(row) = tickets.row(&view.key) else {
            *slot = None;
            return;
        };
        view.poll();
        if view.is_reading() {
            ctx.request_repaint_after(READING_AGAIN);
        }
        let size = ctx.content_rect().size() * theme::SCREEN_SHARE;
        let modal = Modal::new(Id::unique("prw-expand"))
            .show(ctx, |ui| Self::body(ui, view, row, size, asks));
        if modal.inner || modal.should_close() {
            *slot = None;
        }
    }

    fn body(
        ui: &mut Ui,
        view: &mut ExpandView,
        row: &TicketRow,
        size: Vec2,
        asks: &mut TicketAsks,
    ) -> bool {
        let margin = f32::from(theme::KIT_CARD_PAD);
        Frame::new()
            .inner_margin(Margin::same(theme::KIT_CARD_PAD))
            .show(ui, |ui| {
                ui.set_width(size.x - 2.0 * margin);
                ui.set_height(size.y - 2.0 * margin);
                Self::content(ui, view, row, asks)
            })
            .inner
    }

    /// The head, then the ticket in a scroll of its own. True when Close was pressed.
    fn content(ui: &mut Ui, view: &mut ExpandView, row: &TicketRow, asks: &mut TicketAsks) -> bool {
        let t = theme::tokens(ui.ctx());
        let mut closed = false;
        Sides::new().shrink_left().truncate().show(
            ui,
            |ui| {
                let key = format!("{} \u{2197}", row.key);
                if row.url.is_empty() {
                    ui.label(RichText::new(key).color(t.blue));
                } else {
                    controls::web_link(ui, &key, &row.url);
                }
            },
            |ui| {
                closed = widgets::icon_button(ui, Icon::Cross, "Close the ticket", false).clicked()
            },
        );
        ui.separator();
        ScrollArea::vertical()
            .id_salt("expand-scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_max_width(ui.available_width());
                ui.label(
                    RichText::new(row.title.as_str())
                        .font(theme::semibold(theme::HEADING))
                        .color(t.text),
                );
                ui.add_space(theme::SECTION_GAP);
                Self::facts(ui, t, row);
                if let Some(side) = &row.side {
                    Self::decisions(ui, t, &side.decisions);
                    DecisionBox {
                        key: &row.key,
                        adding: &mut view.adding,
                    }
                    .show(ui, asks);
                    if !side.doc.is_null() {
                        Self::heading(ui, t, "Description");
                        Self::blocks(ui, t, &Adf::blocks(&side.doc));
                    }
                }
                Self::comments(ui, t, view);
            });
        closed
    }

    /// A small heading over a part of the ticket.
    fn heading(ui: &mut Ui, t: &Palette, words: &str) {
        ui.add_space(theme::WIDE_GAP);
        ui.label(
            RichText::new(words)
                .font(theme::semibold(theme::BODY))
                .color(t.text),
        );
        ui.add_space(theme::TIGHT_GAP);
    }

    /// The facts, a name and its value a line each: the ones the ticket has.
    fn facts(ui: &mut Ui, t: &Palette, row: &TicketRow) {
        let side = row.side.clone().unwrap_or_default();
        egui::Grid::new("expand-facts")
            .num_columns(2)
            .spacing(egui::vec2(theme::WIDE_GAP, theme::ROW_GAP))
            .show(ui, |ui| {
                let status = status_ink(&row.tone, t);
                Self::fact(ui, t, "Status", &row.status, status);
                Self::fact(ui, t, "Priority", &row.priority, t.text);
                Self::fact(ui, t, "Assignee", &side.assignee, t.text);
                Self::fact(ui, t, "Type", &side.kind, t.text);
                Self::fact(ui, t, "Sprint", &side.sprint, t.text);
                Self::fact(ui, t, "Points", &side.points, t.text);
                Self::parent(ui, t, &side);
            });
    }

    /// One fact; nothing for an empty value.
    fn fact(ui: &mut Ui, t: &Palette, name: &str, value: &str, ink: egui::Color32) {
        if value.is_empty() {
            return;
        }
        ui.label(RichText::new(name).color(t.muted));
        ui.label(RichText::new(value).color(ink));
        ui.end_row();
    }

    /// The story a subtask is under: its key as a link, and its title.
    fn parent(ui: &mut Ui, t: &Palette, side: &Side) {
        let Some(parent) = &side.parent else {
            return;
        };
        ui.label(RichText::new("Parent").color(t.muted));
        ui.horizontal(|ui| {
            controls::web_link(ui, &format!("{} \u{2197}", parent.key), &parent.url);
            ui.label(RichText::new(parent.title.as_str()).color(t.text));
        });
        ui.end_row();
    }

    /// The story's decisions, newest first: the day, what it says and the link to where it was decided.
    fn decisions(ui: &mut Ui, t: &Palette, list: &[Decision]) {
        if list.is_empty() {
            return;
        }
        Self::heading(ui, t, &format!("Decisions \u{b7} {}", list.len()));
        for one in list {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(one.at.get(..10).unwrap_or(&one.at)).color(t.muted));
                ui.label(RichText::new(one.says.as_str()).color(t.text));
                if !one.link.is_empty() {
                    controls::web_link(ui, "link \u{2197}", &one.link);
                }
            });
        }
    }

    /// "Comments · N", then each thread oldest first, a reply under its first comment.
    fn comments(ui: &mut Ui, t: &Palette, view: &ExpandView) {
        let count = match &view.comments {
            Some(Ok(all)) if all.failure().is_none() => {
                format!(" \u{b7} {}", all.count_of(&view.key))
            }
            _ => String::new(),
        };
        Self::heading(ui, t, &format!("Comments{count}"));
        match &view.comments {
            None => {
                ui.label(RichText::new("Reading Jira\u{2026}").color(t.muted));
            }
            Some(Err(why)) => {
                ui.label(RichText::new(format!("Can't read Jira comments: {why}")).color(t.red));
            }
            Some(Ok(all)) => Self::thread(ui, t, all, &view.key),
        }
    }

    fn thread(ui: &mut Ui, t: &Palette, all: &Comments, key: &str) {
        if let Some(why) = all.failure() {
            ui.label(RichText::new(why).color(t.red));
            return;
        }
        let threads = all.threads_of(key);
        if threads.is_empty() {
            ui.label(RichText::new("No comments yet.").color(t.muted));
        }
        for (first, replies) in threads {
            Self::comment(ui, t, first);
            for reply in replies {
                ui.horizontal(|ui| {
                    ui.add_space(INDENT);
                    ui.vertical(|ui| Self::comment(ui, t, reply));
                });
            }
        }
    }

    /// One comment: who wrote it, when (a link to it in Jira), and its body.
    fn comment(ui: &mut Ui, t: &Palette, one: &Comment) {
        ui.add_space(theme::ROW_GAP);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(one.who.as_str())
                    .font(theme::semibold(theme::BODY))
                    .color(t.text),
            );
            if one.url.is_empty() {
                ui.label(RichText::new(one.when()).color(t.muted));
            } else {
                controls::web_link(ui, &one.when(), &one.url);
            }
        });
        Self::blocks(ui, t, &Adf::blocks(&one.body));
    }

    /// Jira's blocks as the page draws them: paragraphs, headings, list items with their markers, code and quotes.
    fn blocks(ui: &mut Ui, t: &Palette, blocks: &[Block]) {
        for block in blocks {
            match block.kind {
                BlockKind::Rule => {
                    ui.separator();
                }
                BlockKind::Code => {
                    Frame::new()
                        .fill(t.raised)
                        .corner_radius(theme::corner())
                        .inner_margin(Margin::same(theme::KIT_CARD_PAD))
                        .show(ui, |ui| {
                            let words: String =
                                block.runs.iter().map(|run| run.text.as_str()).collect();
                            ui.label(
                                RichText::new(words)
                                    .font(egui::FontId::monospace(theme::CODE_SIZE))
                                    .color(t.text),
                            );
                        });
                }
                kind => {
                    let depth = match kind {
                        BlockKind::Item(depth) => depth,
                        BlockKind::Quote => 1,
                        BlockKind::Paragraph
                        | BlockKind::Heading
                        | BlockKind::Code
                        | BlockKind::Rule => 0,
                    };
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = theme::NO_GAP;
                        ui.add_space(INDENT * depth as f32);
                        if !block.marker.is_empty() {
                            ui.label(RichText::new(format!("{} ", block.marker)).color(t.muted));
                        }
                        for run in &block.runs {
                            Self::run(ui, t, run, kind == BlockKind::Heading);
                        }
                    });
                }
            }
            ui.add_space(theme::TIGHT_GAP);
        }
    }

    /// A stretch of words in its style: bold, italic or code; a link opens in the browser.
    fn run(ui: &mut Ui, t: &Palette, run: &Run, heading: bool) {
        if run.text == "\n" {
            ui.end_row();
            return;
        }
        if let Some(url) = &run.link {
            controls::web_link(ui, &run.text, url);
            return;
        }
        let mut words = RichText::new(run.text.as_str()).color(t.text);
        if run.bold || heading {
            words = words.font(theme::semibold(theme::BODY));
        }
        if run.italic {
            words = words.italics();
        }
        if run.code {
            words = words
                .font(egui::FontId::monospace(theme::CODE_SIZE))
                .background_color(t.raised);
        }
        ui.label(words);
    }
}
