use crate::expand::{Comment, Comments, ExpandView};
use crate::ticketrow::status_ink;
use crate::tickets::{Decision, Side, TicketRow};
use eframe::egui::{self, Label, RichText, TextWrapMode, Ui};
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};
use prw_ui::controls;
use prw_ui::theme::{self, Palette};
use prw_ui::widgets::{self, selectable};

const INDENT: f32 = 18.0;

pub struct TicketBody<'a> {
    pub row: &'a TicketRow,
    pub view: &'a mut ExpandView,
}

impl TicketBody<'_> {
    pub fn key_link(ui: &mut Ui, row: &TicketRow) {
        let key = format!("{} \u{2197}", row.key);
        if row.url.is_empty() {
            let t = theme::tokens(ui.ctx());
            ui.label(RichText::new(key).color(t.blue));
        } else {
            controls::web_link(ui, &key, &row.url);
        }
    }

    pub fn status(ui: &mut Ui, row: &TicketRow) {
        let t = theme::tokens(ui.ctx());
        ui.horizontal_wrapped(|ui| {
            widgets::status(
                ui,
                &row.status,
                status_ink(&row.tone, t),
                row.tone == "done",
            );
            if !row.priority.is_empty() {
                ui.label(RichText::new("\u{b7}").color(t.faint));
                ui.add(selectable(
                    RichText::new(row.priority.as_str()).color(t.text),
                ));
            }
        });
    }

    pub fn show(self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        let row = self.row;
        let view = self.view;
        if let Some(side) = &row.side {
            Self::facts(ui, t, side);
            Self::decisions(ui, t, &side.decisions);
            if !side.doc.is_null() {
                Self::heading(ui, t, "Description");
                let (markdown, cache) = view.description(&side.doc);
                Self::markdown(ui, "description", cache, markdown);
            }
        }
        Self::comments(ui, t, view);
    }

    fn markdown(ui: &mut Ui, salt: &str, cache: &mut CommonMarkCache, markdown: &str) {
        ui.push_id(salt, |ui| {
            ui.spacing_mut().interact_size.y = ui.text_style_height(&egui::TextStyle::Body);
            CommonMarkViewer::new().show(ui, cache, markdown);
        });
    }

    fn heading(ui: &mut Ui, t: &Palette, words: &str) {
        ui.add_space(theme::WIDE_GAP);
        ui.label(
            RichText::new(words)
                .font(theme::semibold(theme::BODY))
                .color(t.text),
        );
        ui.add_space(theme::TIGHT_GAP);
    }

    fn facts(ui: &mut Ui, t: &Palette, side: &Side) {
        egui::Grid::new("ticket-facts")
            .num_columns(2)
            .spacing(egui::vec2(theme::WIDE_GAP, theme::ROW_GAP))
            .show(ui, |ui| {
                Self::fact(ui, t, "Assignee", &side.assignee);
                Self::fact(ui, t, "Type", &side.kind);
                Self::fact(ui, t, "Sprint", &side.sprint);
                Self::fact(ui, t, "Points", &side.points);
                Self::parent(ui, t, side);
            });
    }

    fn fact(ui: &mut Ui, t: &Palette, name: &str, value: &str) {
        if value.is_empty() {
            return;
        }
        ui.label(RichText::new(name).color(t.muted));
        ui.add(Label::new(RichText::new(value).color(t.text)).wrap());
        ui.end_row();
    }

    fn parent(ui: &mut Ui, t: &Palette, side: &Side) {
        let Some(parent) = &side.parent else {
            return;
        };
        ui.label(RichText::new("Parent").color(t.muted));
        ui.horizontal_top(|ui| {
            controls::web_link(ui, &format!("{} \u{2197}", parent.key), &parent.url);
            ui.add(Label::new(RichText::new(parent.title.as_str()).color(t.text)).wrap());
        });
        ui.end_row();
    }

    fn decisions(ui: &mut Ui, t: &Palette, list: &[Decision]) {
        if list.is_empty() {
            return;
        }
        Self::heading(ui, t, &format!("Decisions \u{b7} {}", list.len()));
        for one in list {
            ui.horizontal_top(|ui| {
                ui.add(
                    Label::new(RichText::new(one.at.get(..10).unwrap_or(&one.at)).color(t.muted))
                        .wrap_mode(TextWrapMode::Extend),
                );
                ui.vertical(|ui| {
                    if !one.says.is_empty() {
                        ui.add(Label::new(RichText::new(one.says.as_str()).color(t.text)).wrap());
                    }
                    if !one.link.is_empty() {
                        controls::web_link(ui, "link \u{2197}", &one.link);
                    }
                });
            });
        }
    }

    fn comments(ui: &mut Ui, t: &Palette, view: &mut ExpandView) {
        let ExpandView {
            key,
            comments,
            cache,
            ..
        } = view;
        let count = match comments {
            Some(Ok(all)) if all.failure().is_none() => {
                format!(" \u{b7} {}", all.count_of(key))
            }
            _ => String::new(),
        };
        Self::heading(ui, t, &format!("Comments{count}"));
        match comments {
            None => {
                ui.label(RichText::new("Reading Jira\u{2026}").color(t.muted));
            }
            Some(Err(why)) => {
                ui.label(RichText::new(format!("Can't read Jira comments: {why}")).color(t.red));
            }
            Some(Ok(all)) => Self::thread(ui, t, all, key, cache),
        }
    }

    fn thread(ui: &mut Ui, t: &Palette, all: &Comments, key: &str, cache: &mut CommonMarkCache) {
        if let Some(why) = all.failure() {
            ui.label(RichText::new(why).color(t.red));
            return;
        }
        let threads = all.threads_of(key);
        if threads.is_empty() {
            ui.label(RichText::new("No comments yet.").color(t.muted));
        }
        for (first, replies) in threads {
            Self::comment(ui, t, first, cache);
            for reply in replies {
                ui.horizontal(|ui| {
                    ui.add_space(INDENT);
                    ui.vertical(|ui| Self::comment(ui, t, reply, cache));
                });
            }
        }
    }

    fn comment(ui: &mut Ui, t: &Palette, one: &Comment, cache: &mut CommonMarkCache) {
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
        Self::markdown(ui, &one.id, cache, &one.markdown);
    }
}
