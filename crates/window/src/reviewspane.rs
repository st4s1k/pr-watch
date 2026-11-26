use crate::ask::Ask;
use crate::did::DidPanel;
use crate::folds::Folds;
use crate::list::List;
use crate::merged::Which;
use crate::mergedstate::MergedState;
use crate::mergedview::{MergedGo, MergedView};
use crate::panehead::PaneHead;
use crate::pending::Pending;
use crate::prw::CardAction;
use crate::reviewcard::ReviewCardView;
use crate::reviewrow::ReviewRowView;
use crate::reviews::{ReviewBand, ReviewRow, Reviews, ReviewsState};
use crate::sessions::Watch;
use eframe::egui::{text::LayoutJob, Align, ScrollArea, TextFormat, Ui};
use prw_core::clock;
use prw_ui::theme;
use prw_ui::widgets::{self, FoldNote};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReviewsGo {
    Refresh,
    CheckNow,
    Open {
        key: String,
    },
    Checks {
        key: String,
    },
    Card(CardAction),
    ReviewNow {
        key: String,
        repo: String,
        number: u32,
    },
    Copy(String),
    Ask(Ask),
    Watch(Watch),
    Stages {
        key: String,
    },
    Did {
        repo: String,
        number: u32,
        panel: Box<DidPanel>,
    },
    Merged(MergedGo),
}

pub struct ReviewsPane<'a> {
    pub state: &'a ReviewsState,
    pub folds: &'a mut Folds,
    pub merged: &'a MergedState,
    pub pending: &'a Pending,
}

impl ReviewsPane<'_> {
    pub fn ui(&mut self, ui: &mut Ui) -> Option<ReviewsGo> {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        ui.spacing_mut().item_spacing.y = theme::NO_GAP;
        let head = PaneHead {
            title: Self::title(t, self.state.answer.as_ref()),
            refresh: "Refresh PR reviews",
            reading: self.state.is_reading(),
        };
        if head.show(ui) {
            go = Some(ReviewsGo::Refresh);
        }
        if let Some(why) = &self.state.failed {
            PaneHead::line(ui, &format!("PR reviews did not answer: {why}"), t.amber);
        }
        let cover = self.state.answer.as_ref().and_then(|a| a.cover.as_ref());
        if let Some(cover) = cover {
            if List::cover_bar(ui, &cover.line, &cover.sub, cover.retry, cover.spin) {
                go = Some(ReviewsGo::CheckNow);
            }
        }
        ScrollArea::vertical()
            .id_salt("reviews_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = theme::NO_GAP;
                self.body(ui, &mut go);
            });
        go
    }

    fn title(t: &theme::Palette, answer: Option<&Reviews>) -> LayoutJob {
        let mut job = LayoutJob::default();
        let name = TextFormat::simple(theme::semibold(theme::BODY), t.text);
        job.append("PR reviews", 0.0, name);
        if let Some(count) = answer.map(Reviews::count).filter(|count| *count > 0) {
            let number = TextFormat::simple(theme::regular(theme::BODY), t.muted);
            job.append(&format!(" {count}"), 0.0, number);
        }
        job.wrap.max_rows = 1;
        job
    }

    fn body(&mut self, ui: &mut Ui, go: &mut Option<ReviewsGo>) {
        let t = theme::tokens(ui.ctx());
        let Some(answer) = &self.state.answer else {
            if self.state.failed.is_none() {
                PaneHead::line(ui, "Reading PR reviews…", t.muted);
            }
            return;
        };
        if let Some(none) = &answer.band.none {
            PaneHead::line(ui, none, t.muted);
            return;
        }
        if let Some(loading) = &answer.band.loading {
            PaneHead::line(ui, loading, t.muted);
            return;
        }
        let now = clock::now();
        for band in &answer.band.bands {
            if let Some(press) = self.band(ui, band, now) {
                *go = Some(press);
            }
        }
        let theirs = self.merged.answer.as_ref().and_then(|a| a.list(Which::Prs));
        if let Some(list) = theirs {
            let mut view = MergedView {
                which: Which::Prs,
                list,
                state: self.merged,
                folds: &mut *self.folds,
            };
            if let Some(press) = view.ui(ui) {
                *go = Some(ReviewsGo::Merged(press));
            }
        }
    }

    fn band(&mut self, ui: &mut Ui, band: &ReviewBand, now: i64) -> Option<ReviewsGo> {
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        let key = Folds::band(&band.name);
        if self.state.take_shown_band(&band.name) {
            self.folds.keep(&key, true);
        }
        let before = self.folds.open(&key, !band.folded);
        let mut open = before;
        let said = format!("· {}", band.said);
        let note = FoldNote {
            lead: "",
            warm: false,
            rest: if !before && !band.said.is_empty() {
                &said
            } else {
                ""
            },
        };
        widgets::fold_header(ui, &band.title, &band.count_words(), note, None, &mut open);
        if open != before {
            self.folds.keep(&key, open);
        }
        if open {
            if band.rows.is_empty() {
                PaneHead::line(ui, &band.empty, t.muted);
            }
            for row in &band.rows {
                if let Some(press) = self.row(ui, band, row, now) {
                    go = Some(press);
                }
            }
        }
        go
    }

    fn row(&self, ui: &mut Ui, band: &ReviewBand, row: &ReviewRow, now: i64) -> Option<ReviewsGo> {
        crate::profile_fn!();
        let state = self.state;
        let opens = row.opens();
        let card = row.card.as_ref().filter(|_| opens);
        let can_open = band.closed && opens;
        let open = state.is_open(&row.key);
        let shown = card.filter(|_| !band.closed || open);
        let view = ReviewRowView {
            row,
            now,
            caret: can_open.then_some(open),
            joined: shown.is_some(),
        };
        let mut go = None;
        let painted = view.show(ui);
        if state.takes_scroll(&row.key) {
            painted.response.scroll_to_me(Some(Align::TOP));
        }
        if painted.stages {
            go = Some(ReviewsGo::Stages {
                key: row.key.clone(),
            });
        } else if let Some(back) = row.back.as_ref().filter(|_| painted.back) {
            go = Some(ReviewsGo::Card(CardAction::Press {
                key: row.key.clone(),
                repo: row.repo.clone(),
                number: row.number,
                word: back.does.clone(),
            }));
        } else if painted.response.clicked() && can_open {
            go = Some(ReviewsGo::Open {
                key: row.key.clone(),
            });
        }
        if let Some(card) = shown {
            let view = ReviewCardView {
                row,
                card,
                all_checks: state.shows_all_checks(&row.key),
                caret: can_open,
                queuing: state.now.is_queuing(&row.key),
                refused: state.now.refused(&row.key, &card.stamp),
                pending: self.pending,
            };
            go = view.show(ui).or(go);
        }
        go
    }
}
