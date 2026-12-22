use crate::fold::Fold;
use crate::folds::Folds;
use crate::history::{HistoryAnswer, HistoryPr, HistorySprint, HistoryStory, HistoryTicket};
use crate::rowtext::{RowLink, RowSpot};
use crate::ticketbranch::{Branch, Kid};
use eframe::egui::{self, Galley, Pos2, Rect, Stroke, Ui, UiBuilder};
use prw_ui::splitrow::SplitRow;
use prw_ui::theme;
use prw_ui::widgets::{self, FoldNote, HeadRects};
use std::sync::Arc;

struct HistoryFold<'a> {
    key: Fold<'a>,
    start: bool,
}

impl<'a> HistoryFold<'a> {
    fn sprint(sprint: &'a HistorySprint) -> Self {
        Self {
            key: Folds::history_sprint(&sprint.id),
            start: sprint.active,
        }
    }

    fn story(sprint: &'a HistorySprint, story: &'a HistoryStory) -> Self {
        Self {
            key: Folds::history_story(&sprint.id, &story.key),
            start: false,
        }
    }

    fn open(&self, folds: &Folds) -> bool {
        folds.open(&self.key, self.start)
    }
}

#[derive(Clone, Copy)]
struct HistoryCols {
    left: f32,
    day: f32,
    link: f32,
}

impl HistoryCols {
    fn of(ui: &Ui, left: f32, answer: &HistoryAnswer, folds: &Folds) -> Self {
        let mut cols = Self {
            left,
            day: theme::NO_GAP,
            link: theme::NO_GAP,
        };
        let open = |sprint: &&HistorySprint| HistoryFold::sprint(sprint).open(folds);
        let shown = answer.sprints.iter().filter(open);
        for pr in shown.flat_map(|sprint| Self::shown_prs(sprint, folds)) {
            if let Some(day) = Self::day(ui, pr) {
                cols.day = cols.day.max(day.size().x);
            }
            cols.link = cols.link.max(Self::link(pr).width(ui));
        }
        cols
    }

    fn shown_prs<'a>(
        sprint: &'a HistorySprint,
        folds: &'a Folds,
    ) -> impl Iterator<Item = &'a HistoryPr> {
        let open = |story: &&HistoryStory| HistoryFold::story(sprint, story).open(folds);
        let stories = sprint.stories.iter().filter(open);
        stories
            .flat_map(|story| &story.tickets)
            .chain(&sprint.tickets)
            .flat_map(|ticket| &ticket.prs)
            .chain(&sprint.prs)
    }

    fn day(ui: &Ui, pr: &HistoryPr) -> Option<Arc<Galley>> {
        let words = (!pr.day.is_empty()).then(|| format!("{} \u{b7} ", pr.day))?;
        let font = theme::regular(theme::BODY);
        let ink = theme::tokens(ui.ctx()).muted;
        Some(ui.painter().layout_no_wrap(words, font, ink))
    }

    fn link(pr: &HistoryPr) -> RowLink<'_> {
        RowLink {
            name: &pr.place,
            url: &pr.url,
        }
    }

    fn at(self, level: u8) -> f32 {
        self.left + theme::PAD + f32::from(level) * theme::TREE_STEP
    }
}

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
                    Self::note_row(ui, root_left, "No merged or closed PRs yet.");
                } else {
                    let cols = HistoryCols::of(ui, root_left, answer, self.folds);
                    let mut sprint_kids = Vec::new();
                    for sprint in &answer.sprints {
                        let rect = self.sprint(ui, cols, sprint);
                        sprint_kids.push(Kid {
                            cy: rect.center().y,
                            end: cols.at(1),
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

    fn sprint(&mut self, ui: &mut Ui, cols: HistoryCols, sprint: &HistorySprint) -> Rect {
        let fold = HistoryFold::sprint(sprint);
        let kept = fold.open(self.folds);
        let mut open = kept;
        let count = if sprint.when.is_empty() {
            format!("\u{b7} {}", sprint.count)
        } else {
            format!("\u{b7} {} \u{b7} {}", sprint.when, sprint.count)
        };
        let head = Self::indented_header(ui, cols.left, 1, &sprint.name, &count, None, &mut open);
        if open != kept {
            self.folds.keep(&fold.key, open);
        }
        if open {
            let mut kids = Vec::new();
            for story in &sprint.stories {
                let rect = self.story(ui, cols, sprint, story);
                kids.push(Kid {
                    cy: rect.center().y,
                    end: cols.at(2),
                });
            }
            for ticket in &sprint.tickets {
                let cy = Self::ticket_with_prs(ui, cols, 2, ticket);
                kids.push(Kid {
                    cy,
                    end: cols.at(2) - theme::TIGHT_GAP,
                });
            }
            for pr in &sprint.prs {
                let cy = Self::pr_row(ui, cols, 2, pr);
                kids.push(Kid {
                    cy,
                    end: cols.at(2) - theme::TIGHT_GAP,
                });
            }
            Branch::from_head(cols.left, head.row.center().y, 1, &kids).paint(ui);
        }
        head.row
    }

    fn story(
        &mut self,
        ui: &mut Ui,
        cols: HistoryCols,
        sprint: &HistorySprint,
        story: &HistoryStory,
    ) -> Rect {
        let fold = HistoryFold::story(sprint, story);
        let kept = fold.open(self.folds);
        let mut open = kept;
        let title = if story.title.is_empty() {
            &story.key
        } else {
            &story.title
        };
        let count = format!("\u{b7} {}", story.count);
        let link_words = RowLink {
            name: &story.key,
            url: &story.url,
        }
        .words();
        let link = (!story.url.is_empty()).then_some((link_words.as_str(), story.url.as_str()));
        let head = Self::indented_header(ui, cols.left, 2, title, &count, link, &mut open);
        if open != kept {
            self.folds.keep(&fold.key, open);
        }
        if open {
            let mut kids = Vec::new();
            for ticket in &story.tickets {
                let cy = Self::ticket_with_prs(ui, cols, 3, ticket);
                kids.push(Kid {
                    cy,
                    end: cols.at(3) - theme::TIGHT_GAP,
                });
            }
            Branch::from_head(cols.left, head.row.center().y, 2, &kids).paint(ui);
        }
        head.row
    }

    fn ticket_with_prs(ui: &mut Ui, cols: HistoryCols, level: u8, ticket: &HistoryTicket) -> f32 {
        let cy = Self::ticket_row(ui, cols, level, ticket);
        for pr in &ticket.prs {
            Self::pr_row(ui, cols, level + 1, pr);
        }
        cy
    }

    fn lined_row(ui: &mut Ui, high: f32) -> Rect {
        let t = theme::tokens(ui.ctx());
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), high), egui::Sense::hover());
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(theme::KIT_STROKE, t.hair),
        );
        rect
    }

    fn ticket_row(ui: &mut Ui, cols: HistoryCols, level: u8, ticket: &HistoryTicket) -> f32 {
        let t = theme::tokens(ui.ctx());
        let rect = Self::lined_row(ui, theme::ROW + 2.0 * theme::ROW_PAD);
        let cy = rect.center().y;
        let salt = (&ticket.key, level);
        let spot = RowSpot {
            left: cols.at(level),
            cy,
        };
        let link = RowLink {
            name: &ticket.key,
            url: &ticket.url,
        }
        .show(ui, spot, salt);
        if !ticket.title.is_empty() {
            let left = link.right() + theme::SMALL_GAP;
            let room = (rect.right() - theme::PAD - left).max(theme::NO_GAP);
            let font = theme::semibold(theme::BODY);
            let galley = widgets::truncated(ui, &ticket.title, font, t.text, room);
            RowSpot { left, cy }.words(ui, galley, &ticket.title, salt);
        }
        cy
    }

    fn pr_row(ui: &mut Ui, cols: HistoryCols, level: u8, pr: &HistoryPr) -> f32 {
        let t = theme::tokens(ui.ctx());
        let font = theme::regular(theme::BODY);
        let left = cols.at(level);
        let title_x = left + SplitRow::label_w(ui, "merged") + theme::SMALL_GAP;
        let right = cols.left + ui.available_width() - theme::PAD;
        let link_x = right - cols.link;
        let single_room = link_x - cols.day - theme::WIDE_GAP - title_x;
        let narrow = single_room < theme::PR_TITLE_MIN;
        let rect = Self::lined_row(
            ui,
            if narrow {
                theme::ROW * 2.0 + theme::ROW_PAD
            } else {
                theme::ROW + 2.0 * theme::ROW_PAD
            },
        );
        let cy = if narrow {
            rect.top() + theme::ROW / 2.0 + theme::TIGHT_GAP
        } else {
            rect.center().y
        };
        let state_colour = if pr.state == "merged" {
            t.violet
        } else {
            t.muted
        };
        ui.painter().text(
            Pos2::new(left, cy),
            egui::Align2::LEFT_CENTER,
            &pr.state,
            font.clone(),
            state_colour,
        );
        let room = if narrow {
            (right - title_x).max(theme::NO_GAP)
        } else {
            single_room
        };
        let title = widgets::truncated(ui, &pr.title, font, t.text, room);
        RowSpot { left: title_x, cy }.words(ui, title, &pr.title, &pr.key);

        let day = HistoryCols::day(ui, pr);
        let day_w = day.as_ref().map_or(theme::NO_GAP, |day| day.size().x);
        let spot = if narrow {
            RowSpot {
                left: title_x + day_w,
                cy: cy + theme::ROW,
            }
        } else {
            RowSpot { left: link_x, cy }
        };
        if let Some(day) = day {
            let at = Pos2::new(spot.left - day_w, spot.cy - day.size().y / 2.0);
            ui.painter().galley(at, day, t.muted);
        }
        HistoryCols::link(pr).show(ui, spot, &pr.key);
        cy
    }
}
