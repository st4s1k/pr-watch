use crate::expand::{Comment, Comments, ExpandView};
use crate::ticketrow::status_ink;
use crate::tickets::{Decision, Side, TicketRow};
use eframe::egui::{
    self, pos2, vec2, CornerRadius, Frame, Label, Margin, Rect, RichText, Sense, Stroke, TextStyle,
    TextWrapMode, Ui,
};
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};
use prw_ui::controls;
use prw_ui::theme::{self, Palette};
use prw_ui::widgets::{self, selectable};

const BOX_RADIUS: u8 = 6;
const BOX_PAD_X: i8 = 10;
const HEAD_PAD_Y: i8 = 5;
const BODY_PAD_Y: i8 = 8;
const MARKDOWN_HEAD: f32 = 14.0;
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
                ui.add_space(theme::SMALL_GAP);
                let (markdown, cache) = view.description(&side.doc);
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
                    |ui| Self::markdown(ui, "description", cache, markdown),
                );
            }
        }
        Self::comments(ui, t, view);
    }

    pub(crate) fn body_padding() -> Margin {
        Margin::symmetric(BOX_PAD_X, BODY_PAD_Y)
    }

    pub(crate) fn markdown(ui: &mut Ui, salt: &str, cache: &mut CommonMarkCache, markdown: &str) {
        ui.scope(|ui| {
            ui.style_mut()
                .text_styles
                .insert(TextStyle::Heading, theme::semibold(MARKDOWN_HEAD));
            ui.spacing_mut().interact_size.y = ui.text_style_height(&TextStyle::Body);
            ui.push_id(salt, |ui| {
                CommonMarkViewer::new().show(ui, cache, markdown);
            });
        });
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
            let parent = Self::comment(ui, t, first, cache);
            ui.add_space(theme::SECTION_GAP);
            let mut stem_top = parent.bottom();
            for reply in replies {
                let rect = Frame::new()
                    .inner_margin(Margin {
                        left: REPLY_INDENT,
                        ..Default::default()
                    })
                    .show(ui, |ui| Self::comment(ui, t, reply, cache))
                    .inner;
                Self::reply_line(ui, t, parent.left(), stem_top, rect);
                stem_top = rect.top() + REPLY_JOIN_Y - REPLY_CORNER;
                ui.add_space(theme::SECTION_GAP);
            }
        }
    }

    fn comment(ui: &mut Ui, t: &Palette, one: &Comment, cache: &mut CommonMarkCache) -> Rect {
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
            |ui| Self::markdown(ui, &one.id, cache, &one.markdown),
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
