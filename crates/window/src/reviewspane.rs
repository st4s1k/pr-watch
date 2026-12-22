use crate::ask::Ask;
use crate::did::DidPanel;
use crate::folds::Folds;
use crate::list::List;
use crate::longlist::LongList;
use crate::merged::Which;
use crate::mergedstate::MergedState;
use crate::mergedview::{MergedGo, MergedView};
use crate::panehead::PaneHead;
use crate::prw::CardAction;
use crate::reviewask::ReviewAsk;
use crate::reviewrow::ReviewRowView;
use crate::reviews::{ReviewBand, ReviewRow, Reviews, ReviewsState};
use crate::sessions::Watch;
use eframe::egui::{text::LayoutJob, Align, IdSalt, TextFormat, Ui};
use prw_types::clock;
use prw_ui::theme;
use prw_ui::widgets::{self, FoldNote};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReviewsGo {
    Refresh,
    CheckNow,
    Pick {
        key: String,
    },
    OpenDetail {
        key: String,
    },
    Checks {
        key: String,
    },
    Card(CardAction),
    AskNow(ReviewAsk),
    Copy(String),
    Ask(Ask),
    Watch(Watch),
    Stages {
        key: String,
    },
    Did {
        repo: String,
        number: prw_types::PrNumber,
        panel: Box<DidPanel>,
    },
    Merged(MergedGo),
}

impl ReviewsGo {
    pub fn picks_a_pr(&self) -> bool {
        matches!(self, ReviewsGo::Pick { .. } | ReviewsGo::OpenDetail { .. })
    }
}

pub struct ReviewsPane<'a> {
    pub state: &'a ReviewsState,
    pub folds: &'a mut Folds,
    pub merged: &'a MergedState,
}

impl ReviewsPane<'_> {
    pub fn ui(&mut self, ui: &mut Ui) -> Option<ReviewsGo> {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        ui.spacing_mut().item_spacing.y = theme::NO_GAP;
        let head = PaneHead {
            title: Self::title(t, self.state.answer()),
            refresh: "Refresh PR reviews",
            reading: self.state.is_reading(),
        };
        if head.show(ui) {
            go = Some(ReviewsGo::Refresh);
        }
        if let Some(why) = self.state.failed() {
            PaneHead::line(ui, &format!("PR reviews did not answer: {why}"), t.amber);
        }
        let cover = self.state.answer().and_then(|a| a.cover.as_ref());
        if let Some(cover) = cover {
            if List::cover_bar(ui, &cover.line, &cover.sub, cover.retry, cover.spin) {
                go = Some(ReviewsGo::CheckNow);
            }
        }
        LongList::area()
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
        let Some(answer) = self.state.answer() else {
            if self.state.failed().is_none() {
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
        let theirs = self.merged.answer().and_then(|a| a.list(Which::Prs));
        if let Some(list) = theirs {
            let mut view = MergedView {
                which: Which::Prs,
                list,
                state: self.merged,
                folds: &mut *self.folds,
                indent: ReviewRowView::text_left(),
            };
            if let Some(press) = view.ui(ui) {
                *go = Some(ReviewsGo::Merged(press));
            }
        }
    }

    pub fn needs_words(needs: usize) -> Option<String> {
        match needs {
            0 => None,
            1 => Some("1 needs you".to_string()),
            n => Some(format!("{n} need you")),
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
        let needs = Self::needs_words(band.needs);
        let said = format!("· {}", band.said);
        let note = FoldNote {
            lead: needs.as_deref().unwrap_or(""),
            warm: needs.is_some(),
            rest: if !before && needs.is_none() && !band.said.is_empty() {
                &said
            } else {
                ""
            },
            ..FoldNote::default()
        };
        widgets::fold_header(ui, &band.title, &band.count_words(), note, None, &mut open);
        if open != before {
            self.folds.keep(&key, open);
        }
        if open {
            if band.rows.is_empty() {
                PaneHead::line_at(ui, ReviewRowView::text_left(), &band.empty, t.muted);
            }
            let wanted = band
                .rows
                .iter()
                .position(|row| self.state.takes_scroll(&row.key));
            LongList::new(("reviews", &band.name), &band.title, "review")
                .reveal(wanted)
                .show(
                    ui,
                    band.rows.len(),
                    |at| IdSalt::new(&band.rows[at].key),
                    |ui, at| {
                        let scroll = wanted == Some(at);
                        if let Some(press) = self.row(ui, &band.rows[at], now, scroll) {
                            go = Some(press);
                        }
                    },
                );
        }
        go
    }

    fn row(&self, ui: &mut Ui, row: &ReviewRow, now: i64, scroll: bool) -> Option<ReviewsGo> {
        crate::profile_fn!();
        let view = ReviewRowView {
            row,
            now,
            picked: self.state.picked() == Some(row.key.as_str()),
        };
        let drawn = view.show(ui);
        if scroll {
            drawn.response.scroll_to_me(Some(Align::TOP));
        }
        if drawn.detail || drawn.response.double_clicked() {
            Some(ReviewsGo::OpenDetail {
                key: row.key.clone(),
            })
        } else if drawn.response.clicked() {
            Some(ReviewsGo::Pick {
                key: row.key.clone(),
            })
        } else {
            None
        }
    }
}
