use crate::chattext::{ChatText, ChatView};
use crate::detail::Detail;
use crate::expand::{Comment, ExpandView};
use crate::folds::Folds;
use crate::ticketparts::{ShownPart, TicketParts};
use crate::ticketpictures::TicketPictures;
use crate::ticketrow::status_ink;
use crate::tickets::{Decision, Side, TicketRow};
use eframe::egui::{
    self, pos2, text::LayoutJob, vec2, Align, CornerRadius, Frame, Label, Margin, Rect, RichText,
    Sense, Stroke, TextFormat, TextWrapMode, Ui,
};
use prw_ui::controls;
use prw_ui::parts::text_width;
use prw_ui::summaryfold::SummaryFold;
use prw_ui::theme::{self, Palette};
use prw_ui::widgets::{self, selectable};
use std::path::PathBuf;

const BOX_RADIUS: u8 = 6;
const BOX_PAD_X: i8 = 10;
const HEAD_PAD_Y: i8 = 5;
const BODY_PAD_Y: i8 = 8;
const REPLY_INDENT: i8 = 22;
const REPLY_STEM_X: f32 = 11.0;
const REPLY_JOIN_Y: f32 = 14.0;
const REPLY_CORNER: f32 = 5.0;
const REPLY_ARC_STEPS: u8 = 8;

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

    pub fn status(ui: &mut Ui, row: &TicketRow, more: &[&str]) {
        let t = theme::tokens(ui.ctx());
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = theme::NO_GAP;
            widgets::status(
                ui,
                &row.status,
                status_ink(&row.tone, t),
                row.tone == "done",
            );
            let more = more.iter().map(|value| ((*value).to_owned(), t.muted));
            let mut facts = LayoutJob::default();
            for (value, ink) in
                std::iter::once((row.priority.replace(' ', "\u{a0}"), t.text)).chain(more)
            {
                if !value.is_empty() {
                    let format = |ink| TextFormat {
                        valign: Align::Center,
                        ..TextFormat::simple(theme::regular(theme::BODY), ink)
                    };
                    facts.append(" \u{b7} ", 0.0, format(t.faint));
                    facts.append(&value, 0.0, format(ink));
                }
            }
            if !facts.is_empty() {
                ui.add(selectable(facts).wrap());
            }
        });
    }

    pub fn separator(ui: &mut Ui) {
        let faint = theme::tokens(ui.ctx()).faint;
        ui.label(RichText::new("\u{b7}").color(faint));
    }

    pub fn show(self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        let row = self.row;
        let view = self.view;
        if let Some(side) = &row.side {
            Self::facts(ui, t, side);
            Self::decisions(ui, t, &side.decisions);
            if !side.doc.is_null() {
                ui.add_space(theme::KIT_SECTION_GAP);
                let parts = view.parts.description(&side.doc);
                let pictures = &mut view.pictures;
                Self::boxed(
                    ui,
                    t,
                    |ui| {
                        ui.label(
                            RichText::new("Description")
                                .font(theme::semibold(theme::TITLE))
                                .color(t.text),
                        );
                    },
                    |ui| Self::parts(ui, parts, pictures, &row.key),
                );
            }
        }
        Self::comments(ui, t, view);
    }

    pub fn description_fold(&mut self, ui: &mut Ui, folds: &mut Folds) {
        let Some(side) = &self.row.side else {
            return;
        };
        if side.doc.is_null() {
            if let Some(parent) = &side.parent {
                let t = theme::tokens(ui.ctx());
                Self::parent_row(ui, t, parent);
            }
            return;
        }
        let fold_key = Folds::ticket_part(&self.row.key, "description");
        let hint = if side.doc.to_string().contains("\"table\"") {
            "with a table"
        } else {
            ""
        };
        let open = Detail::summary_fold(ui, folds, &fold_key, false, "Description", "", hint);
        if !open {
            return;
        }
        let t = theme::tokens(ui.ctx());
        SummaryFold::body(ui, |ui| {
            if let Some(parent) = &side.parent {
                Self::parent_row(ui, t, parent);
            }
            let parts = self.view.parts.description(&side.doc);
            Self::parts(ui, parts, &mut self.view.pictures, &self.row.key);
        });
    }

    fn parent_row(ui: &mut Ui, t: &Palette, parent: &crate::tickets::Parent) {
        ui.horizontal_top(|ui| {
            ui.label(RichText::new("Parent").color(t.muted));
            controls::web_link(ui, &format!("{} \u{2197}", parent.key), &parent.url);
            ui.add(Label::new(RichText::new(parent.title.as_str()).color(t.text)).wrap());
        });
    }

    pub fn decisions_fold(&self, ui: &mut Ui, folds: &mut Folds) {
        let Some(side) = &self.row.side else {
            return;
        };
        if side.decisions.is_empty() {
            return;
        }
        let fold_key = Folds::ticket_part(&self.row.key, "decisions");
        let count = side.decisions.len().to_string();
        let hint = side
            .decisions
            .first()
            .and_then(|one| one.at.get(..10))
            .unwrap_or("");
        let open = Detail::summary_fold(ui, folds, &fold_key, false, "Decisions", &count, hint);
        if !open {
            return;
        }
        let t = theme::tokens(ui.ctx());
        SummaryFold::body(ui, |ui| Self::decision_rows(ui, t, &side.decisions));
    }

    pub fn comments_fold(&mut self, ui: &mut Ui, folds: &mut Folds) {
        let fold_key = Folds::ticket_part(&self.row.key, "comments");
        let (count, hint) = Self::comments_meta(self.view);
        let open = Detail::summary_fold(ui, folds, &fold_key, false, "Comments", &count, &hint);
        if !open {
            return;
        }
        let t = theme::tokens(ui.ctx());
        SummaryFold::body(ui, |ui| Self::comments_body(ui, t, self.view));
    }

    fn comments_meta(view: &ExpandView) -> (String, String) {
        match &view.comments {
            None => (String::new(), "Reading Jira\u{2026}".to_string()),
            Some(Err(_)) => (String::new(), "error".to_string()),
            Some(Ok(all)) if all.failure().is_some() => (String::new(), "error".to_string()),
            Some(Ok(all)) => {
                let count = all.count_of(&view.key);
                let mut authors: Vec<&str> = Vec::new();
                for (first, replies) in all.threads_of(&view.key) {
                    for who in std::iter::once(first.who.as_str())
                        .chain(replies.iter().map(|r| r.who.as_str()))
                    {
                        if !who.is_empty() && !authors.contains(&who) {
                            authors.push(who);
                        }
                    }
                }
                let hint = authors.into_iter().take(2).collect::<Vec<_>>().join(", ");
                (count.to_string(), hint)
            }
        }
    }

    pub(crate) fn body_padding() -> Margin {
        Margin::symmetric(BOX_PAD_X, BODY_PAD_Y)
    }

    pub(crate) fn markdown(ui: &mut Ui, markdown: &str) -> Option<PathBuf> {
        let blocks = ChatText::blocks(markdown);
        ChatView { blocks: &blocks }.show(ui).file
    }

    fn parts(ui: &mut Ui, parts: &[ShownPart], pictures: &mut TicketPictures, key: &str) {
        for part in parts {
            if !part.blocks.is_empty() || part.pictures.is_empty() {
                let _ = ChatView {
                    blocks: &part.blocks,
                }
                .show(ui);
            }
            for picture in &part.pictures {
                pictures.show(ui, key, picture);
            }
        }
    }

    fn boxed(
        ui: &mut Ui,
        t: &Palette,
        head: impl FnOnce(&mut Ui),
        body: impl FnOnce(&mut Ui),
    ) -> Rect {
        let gap = ui.spacing().item_spacing.y;
        let out = Frame::new()
            .fill(t.panel)
            .stroke(Stroke::new(1.0, t.hair))
            .corner_radius(BOX_RADIUS)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = theme::NO_GAP;
                Frame::new()
                    .fill(t.head)
                    .corner_radius(CornerRadius {
                        nw: BOX_RADIUS,
                        ne: BOX_RADIUS,
                        sw: 0,
                        se: 0,
                    })
                    .inner_margin(Margin::symmetric(BOX_PAD_X, HEAD_PAD_Y))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = gap;
                        ui.horizontal(head);
                    });
                let (line, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
                ui.painter().rect_filled(line, 0.0, t.hair);
                Frame::new()
                    .inner_margin(Self::body_padding())
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = gap;
                        body(ui);
                    });
            });
        out.response.rect
    }

    fn heading(ui: &mut Ui, t: &Palette, words: &str) {
        ui.add_space(theme::KIT_SECTION_GAP);
        ui.label(
            RichText::new(words)
                .font(theme::semibold(theme::TITLE))
                .color(t.text),
        );
        ui.add_space(theme::SMALL_GAP);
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
        Self::decision_rows(ui, t, list);
    }

    fn decision_rows(ui: &mut Ui, t: &Palette, list: &[Decision]) {
        let day = |one: &Decision| one.at.get(..10).unwrap_or(&one.at).to_string();
        let wide = |words: String| text_width(ui.ctx(), &words, theme::regular(theme::BODY));
        let days = list.iter().map(day).map(wide).fold(0.0, f32::max);
        for (n, one) in list.iter().enumerate() {
            if n > 0 {
                ui.add_space(theme::SECTION_GAP);
            }
            ui.horizontal_top(|ui| {
                let date = ui.add(
                    Label::new(RichText::new(day(one)).color(t.muted))
                        .wrap_mode(TextWrapMode::Extend),
                );
                ui.add_space((days - date.rect.width()).max(0.0));
                ui.vertical(|ui| {
                    if !one.says.is_empty() {
                        ui.add(Label::new(RichText::new(one.says.as_str()).color(t.text)).wrap());
                    }
                    if !one.link.is_empty() {
                        controls::web_link(ui, "Source \u{2197}", &one.link);
                    }
                });
            });
        }
    }

    fn comments(ui: &mut Ui, t: &Palette, view: &mut ExpandView) {
        let ExpandView { key, comments, .. } = view;
        let count = match comments {
            Some(Ok(all)) if all.failure().is_none() => {
                format!(" \u{b7} {}", all.count_of(key))
            }
            _ => String::new(),
        };
        Self::heading(ui, t, &format!("Comments{count}"));
        Self::comments_body(ui, t, view);
    }

    fn comments_body(ui: &mut Ui, t: &Palette, view: &mut ExpandView) {
        match &view.comments {
            None => {
                ui.label(RichText::new("Reading Jira\u{2026}").color(t.muted));
            }
            Some(Err(why)) => {
                ui.label(RichText::new(format!("Can't read Jira comments: {why}")).color(t.red));
            }
            Some(Ok(_)) => Self::thread(ui, t, view),
        }
    }

    fn thread(ui: &mut Ui, t: &Palette, view: &mut ExpandView) {
        let ExpandView {
            key,
            comments: Some(Ok(all)),
            parts,
            pictures,
            ..
        } = view
        else {
            return;
        };
        if let Some(why) = all.failure() {
            ui.label(RichText::new(why).color(t.red));
            return;
        }
        let threads = all.threads_of(key);
        if threads.is_empty() {
            ui.label(RichText::new("No comments yet.").color(t.muted));
        }
        for (first, replies) in threads {
            let parent = Self::comment(ui, t, first, parts, pictures);
            ui.add_space(theme::SECTION_GAP);
            let mut stem_top = parent.bottom();
            for reply in replies {
                let rect = Frame::new()
                    .inner_margin(Margin {
                        left: REPLY_INDENT,
                        ..Default::default()
                    })
                    .show(ui, |ui| Self::comment(ui, t, reply, parts, pictures))
                    .inner;
                Self::reply_line(ui, t, parent.left(), stem_top, rect);
                stem_top = rect.top() + REPLY_JOIN_Y - REPLY_CORNER;
                ui.add_space(theme::SECTION_GAP);
            }
        }
    }

    fn comment(
        ui: &mut Ui,
        t: &Palette,
        one: &Comment,
        parts: &mut TicketParts,
        pictures: &mut TicketPictures,
    ) -> Rect {
        Self::boxed(
            ui,
            t,
            |ui| {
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
            },
            |ui| Self::parts(ui, parts.comment(one), pictures, &one.key),
        )
    }

    fn reply_line(ui: &Ui, t: &Palette, parent_left: f32, stem_top: f32, reply: Rect) {
        let x = parent_left + REPLY_STEM_X;
        let y = reply.top() + REPLY_JOIN_Y;
        let stroke = Stroke::new(1.0, t.faint);
        let painter = ui.painter();
        painter.line_segment([pos2(x, stem_top), pos2(x, y - REPLY_CORNER)], stroke);
        let center = pos2(x + REPLY_CORNER, y - REPLY_CORNER);
        let mut last = pos2(x, y - REPLY_CORNER);
        for step in 1..=REPLY_ARC_STEPS {
            let angle = std::f32::consts::FRAC_PI_2 * f32::from(step) / f32::from(REPLY_ARC_STEPS);
            let next = pos2(
                center.x - REPLY_CORNER * angle.cos(),
                center.y + REPLY_CORNER * angle.sin(),
            );
            painter.line_segment([last, next], stroke);
            last = next;
        }
        painter.line_segment([pos2(x + REPLY_CORNER, y), pos2(reply.left(), y)], stroke);
    }
}
