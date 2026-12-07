use crate::folds::Folds;
use crate::history::{HistoryAnswer, HistoryPr, HistorySprint, HistoryStory, HistoryTicket};
use crate::ticketbranch::{Branch, Kid};
use eframe::egui::{self, Pos2, Rect, Stroke, Ui, UiBuilder};
use prw_ui::controls;
use prw_ui::theme;
use prw_ui::widgets::{self, FoldNote, HeadRects};

pub struct HistoryView<'a> {
    pub answer: Option<&'a HistoryAnswer>,
    pub failed: Option<&'a str>,
    pub reading: bool,
    pub folds: &'a mut Folds,
}

impl HistoryView<'_> {
    pub fn ui(&mut self, ui: &mut Ui) -> bool {
        crate::profile_fn!();
        ui.add_space(theme::TIGHT_GAP);
        let root_key = Folds::history("all");
        let kept = self.folds.open(&root_key, false);
        let mut open = kept;
        let count = match self.answer {
            Some(answer) if answer.searched => format!("\u{b7} {}", answer.count),
            _ => String::new(),
        };
        let head =
            widgets::story_header(ui, "History", &count, FoldNote::default(), None, &mut open);
        let root_left = head.row.left();
        if open != kept {
            self.folds.keep(&root_key, open);
        }
        let just_opened = open && !kept;
        if open {
            if let Some(why) = self.failed {
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(theme::PAD + theme::TREE_STEP);
                    widgets::refused(ui, why);
                });
            } else if self.answer.is_none_or(|answer| !answer.searched) && self.reading {
                Self::note_row(ui, root_left, "Reading History\u{2026}");
            } else if let Some(answer) = self.answer {
                if answer.sprints.is_empty() && answer.searched {
                    Self::note_row(ui, root_left, "No ended PRs");
                } else {
                    let mut sprint_kids = Vec::new();
                    for sprint in &answer.sprints {
                        let rect = self.sprint(ui, root_left, sprint);
                        sprint_kids.push(Kid {
                            cy: rect.center().y,
                            end: root_left + theme::PAD + theme::TREE_STEP,
                        });
                    }
                    Branch::from_head(root_left, head.row.center().y, 0, &sprint_kids).paint(ui);
                }
            }
        }
        just_opened
    }

    fn note_row(ui: &mut Ui, root_left: f32, words: &str) {
        let t = theme::tokens(ui.ctx());
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), theme::ROW + 2.0 * theme::ROW_PAD),
            egui::Sense::hover(),
        );
        ui.painter().text(
            Pos2::new(root_left + theme::PAD + theme::TREE_STEP, rect.center().y),
            egui::Align2::LEFT_CENTER,
            words,
            theme::regular(theme::BODY),
            t.muted,
        );
    }

    fn indented_header(
        ui: &mut Ui,
        root_left: f32,
        level: u8,
        title: &str,
        count: &str,
        link: Option<(&str, &str)>,
        open: &mut bool,
    ) -> HeadRects {
        let mut rect = ui.available_rect_before_wrap();
        rect.min.x = root_left + f32::from(level) * theme::TREE_STEP;
        ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
            widgets::story_header(ui, title, count, FoldNote::default(), link, open)
        })
        .inner
    }

    fn sprint(&mut self, ui: &mut Ui, root_left: f32, sprint: &HistorySprint) -> Rect {
        let sprint_key = format!("sprint:{}", sprint.id);
        let key = Folds::history(&sprint_key);
        let kept = self.folds.open(&key, sprint.active);
        let mut open = kept;
        let count = if sprint.when.is_empty() {
            format!("\u{b7} {}", sprint.count)
        } else {
            format!("\u{b7} {} \u{b7} {}", sprint.when, sprint.count)
        };
        let head = Self::indented_header(ui, root_left, 1, &sprint.name, &count, None, &mut open);
        if open != kept {
            self.folds.keep(&key, open);
        }
        if open {
            let mut kids = Vec::new();
            for story in &sprint.stories {
                let rect = self.story(ui, root_left, &sprint.id, story);
                kids.push(Kid {
                    cy: rect.center().y,
                    end: root_left + theme::PAD + 2.0 * theme::TREE_STEP,
                });
            }
            for ticket in &sprint.tickets {
                let rect = Self::ticket_with_prs(ui, root_left, 2, ticket);
                kids.push(Kid {
                    cy: rect.center().y,
                    end: root_left + theme::PAD + 2.0 * theme::TREE_STEP - theme::TIGHT_GAP,
                });
            }
            for pr in &sprint.prs {
                let rect = Self::pr_row(ui, root_left, 2, pr);
                kids.push(Kid {
                    cy: rect.center().y,
                    end: root_left + theme::PAD + 2.0 * theme::TREE_STEP - theme::TIGHT_GAP,
                });
            }
            Branch::from_head(root_left, head.row.center().y, 1, &kids).paint(ui);
        }
        head.row
    }

    fn story(
        &mut self,
        ui: &mut Ui,
        root_left: f32,
        sprint_id: &str,
        story: &HistoryStory,
    ) -> Rect {
        let story_key = format!("story:{sprint_id}:{}", story.key);
        let key = Folds::history(&story_key);
        let kept = self.folds.open(&key, false);
        let mut open = kept;
        let title = if story.title.is_empty() {
            story.key.clone()
        } else {
            format!("{} {}", story.key, story.title)
        };
        let count = format!("\u{b7} {}", story.count);
        let link_words = format!("{} \u{2197}", story.key);
        let link = (!story.url.is_empty()).then_some((link_words.as_str(), story.url.as_str()));
        let head = Self::indented_header(ui, root_left, 2, &title, &count, link, &mut open);
        if open != kept {
            self.folds.keep(&key, open);
        }
        if open {
            let mut kids = Vec::new();
            for ticket in &story.tickets {
                let rect = Self::ticket_with_prs(ui, root_left, 3, ticket);
                kids.push(Kid {
                    cy: rect.center().y,
                    end: root_left + theme::PAD + 3.0 * theme::TREE_STEP - theme::TIGHT_GAP,
                });
            }
            Branch::from_head(root_left, head.row.center().y, 2, &kids).paint(ui);
        }
        head.row
    }

    fn ticket_with_prs(ui: &mut Ui, root_left: f32, level: u8, ticket: &HistoryTicket) -> Rect {
        let rect = Self::ticket_row(ui, root_left, level, ticket);
        for pr in &ticket.prs {
            Self::pr_row(ui, root_left, level + 1, pr);
        }
        rect
    }

    fn ticket_row(ui: &mut Ui, root_left: f32, level: u8, ticket: &HistoryTicket) -> Rect {
        let t = theme::tokens(ui.ctx());
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), theme::ROW + 2.0 * theme::ROW_PAD),
            egui::Sense::hover(),
        );
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(theme::KIT_STROKE, t.hair),
        );
        let left = root_left + theme::PAD + f32::from(level) * theme::TREE_STEP;
        let max_right = (rect.right() - theme::PAD).max(left);
        let link = format!("{} \u{2197}", ticket.key);
        let link_size = ui
            .painter()
            .layout_no_wrap(link.clone(), theme::regular(theme::BODY), t.blue)
            .size();
        let link_rect = Rect::from_min_size(
            Pos2::new(left, rect.center().y - link_size.y / 2.0),
            link_size,
        );
        if ticket.url.is_empty() {
            ui.painter().text(
                link_rect.min,
                egui::Align2::LEFT_TOP,
                &link,
                theme::regular(theme::BODY),
                t.blue,
            );
        } else {
            let mut child = ui.new_child(UiBuilder::new().max_rect(link_rect).id_salt((
                "history-ticket",
                &ticket.key,
                level,
            )));
            child.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            controls::web_link(&mut child, &link, &ticket.url);
        }
        if !ticket.title.is_empty() {
            let title_x = left + link_size.x + theme::SMALL_GAP;
            let room = (max_right - title_x).max(0.0);
            let galley = widgets::truncated(
                ui,
                &ticket.title,
                theme::semibold(theme::BODY),
                t.text,
                room,
            );
            let cut = galley.elided;
            let title_rect = Rect::from_min_size(
                Pos2::new(title_x, rect.center().y - galley.size().y / 2.0),
                galley.size(),
            );
            ui.painter().galley(title_rect.min, galley, t.text);
            if cut {
                ui.interact(
                    title_rect,
                    ui.make_persistent_id(("history-ticket-title", &ticket.key, level)),
                    egui::Sense::hover(),
                )
                .on_hover_text(&ticket.title);
            }
        }
        rect
    }

    fn pr_row(ui: &mut Ui, root_left: f32, level: u8, pr: &HistoryPr) -> Rect {
        let t = theme::tokens(ui.ctx());
        let left = root_left + theme::PAD + f32::from(level) * theme::TREE_STEP;
        let state_col = ui
            .painter()
            .layout_no_wrap("merged".into(), theme::regular(theme::BODY), t.violet)
            .size()
            .x
            + theme::SMALL_GAP;
        let title_x = left + state_col;
        let day_words = if pr.day.is_empty() {
            String::new()
        } else {
            format!("{} \u{b7} ", pr.day)
        };
        let link_words = format!("{} \u{2197}", pr.place);
        let day_size = ui
            .painter()
            .layout_no_wrap(day_words.clone(), theme::regular(theme::BODY), t.muted)
            .size();
        let link_size = ui
            .painter()
            .layout_no_wrap(link_words.clone(), theme::regular(theme::BODY), t.blue)
            .size();
        let meta_w = day_size.x + link_size.x;
        let avail_right = root_left + ui.available_width() - theme::PAD;
        let single_room = avail_right - title_x - meta_w - theme::WIDE_GAP;
        let narrow = single_room < theme::HISTORY_TITLE_MIN;
        let high = if narrow {
            theme::ROW * 2.0 + theme::ROW_PAD
        } else {
            theme::ROW + 2.0 * theme::ROW_PAD
        };
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), high), egui::Sense::hover());
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(theme::KIT_STROKE, t.hair),
        );
        let right = rect.right() - theme::PAD;
        let line1_cy = if narrow {
            rect.top() + theme::ROW / 2.0 + theme::TIGHT_GAP
        } else {
            rect.center().y
        };
        let state_colour = if pr.state == "merged" {
            t.violet
        } else {
            t.muted
        };
        let state_galley = ui.painter().layout_no_wrap(
            pr.state.clone(),
            theme::regular(theme::BODY),
            state_colour,
        );
        ui.painter().galley(
            Pos2::new(left, line1_cy - state_galley.size().y / 2.0),
            state_galley,
            state_colour,
        );
        let title_room = if narrow {
            (right - title_x).max(0.0)
        } else {
            single_room.max(0.0)
        };
        let title_galley = widgets::truncated(
            ui,
            &pr.title,
            theme::regular(theme::BODY),
            t.text,
            title_room,
        );
        let title_cut = title_galley.elided;
        let title_rect = Rect::from_min_size(
            Pos2::new(title_x, line1_cy - title_galley.size().y / 2.0),
            title_galley.size(),
        );
        ui.painter().galley(title_rect.min, title_galley, t.text);
        if title_cut {
            ui.interact(
                title_rect,
                ui.make_persistent_id(("history-pr-title", &pr.key)),
                egui::Sense::hover(),
            )
            .on_hover_text(&pr.title);
        }
        let (meta_x, meta_cy) = if narrow {
            (title_x, rect.top() + theme::ROW * 1.5 + theme::TIGHT_GAP)
        } else {
            (right - meta_w, line1_cy)
        };
        if !day_words.is_empty() {
            ui.painter().text(
                Pos2::new(meta_x, meta_cy - day_size.y / 2.0),
                egui::Align2::LEFT_TOP,
                &day_words,
                theme::regular(theme::BODY),
                t.muted,
            );
        }
        let link_rect = Rect::from_min_size(
            Pos2::new(meta_x + day_size.x, meta_cy - link_size.y / 2.0),
            link_size,
        );
        if pr.url.is_empty() {
            ui.painter().text(
                link_rect.min,
                egui::Align2::LEFT_TOP,
                &link_words,
                theme::regular(theme::BODY),
                t.blue,
            );
        } else {
            let mut child = ui.new_child(
                UiBuilder::new()
                    .max_rect(link_rect)
                    .id_salt(("history-pr", &pr.key)),
            );
            child.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            controls::web_link(&mut child, &link_words, &pr.url);
        }
        rect
    }
}
