// The PR reviews pane: the open PRs of others, band by band as `prw` works them out (Your turn, Ready for your approval,
// Reviewing now, Queued, Author's turn, Quiet and Not reviewed), each PR a two-line row. A head line with the count and the
// refresh icon, the offline cover over the list only, then each band under a heading that folds. A click on a row opens its
// card under it (Your turn and Ready show theirs always). It draws what `prw` gave and returns what was pressed; the window
// does it. A Quiet row of a PR held by hand has Back to Your turn.
use crate::ask::Ask;
use crate::list::List;
use crate::panehead::PaneHead;
use crate::prw::CardAction;
use crate::reviewcard::ReviewCardView;
use crate::reviewrow::ReviewRowView;
use crate::reviews::{ReviewBand, ReviewRow, Reviews, ReviewsState};
use crate::sessions::Watch;
use eframe::egui::{text::LayoutJob, Color32, Frame, Margin, RichText, ScrollArea, TextFormat, Ui};
use prw_core::clock;
use prw_ui::theme;
use prw_ui::widgets::{self, FoldNote};

/// What the PR reviews pane asks of the window in a frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReviewsGo {
    /// The refresh icon: read again.
    Refresh,
    /// Retry on the offline cover: a check of everything.
    CheckNow,
    /// A press on a band's heading: `prw` keeps it open or closed. `open` is the state the press gives it.
    Band { band: String, open: bool },
    /// A click on a row of a band whose cards stay closed: opens its card, or folds it again. The window keeps it.
    Open { key: String },
    /// "+2 more" or "Show less" on a card: shows every failing check, or the first three. The window keeps it.
    Checks { key: String },
    /// A press of a card `prw` does: Approve, Move to Quiet, Back to Your turn, Open in my session, or Pause and Stop of a
    /// running review.
    Card(CardAction),
    /// Review now or Go first on the card of `key`, the PR `repo` #`number`: `prw` queues a full review at the front.
    ReviewNow {
        key: String,
        repo: String,
        number: u32,
    },
    /// Copy as prompt: the line a session of yours runs, to the clipboard.
    Copy(String),
    /// A press that asks first (Stop): the question to show.
    Ask(Ask),
    /// Open terminal: the session whose screen the Sessions pane shows.
    Watch(Watch),
}

/// The PR reviews pane over the window's state.
pub struct ReviewsPane<'a> {
    pub state: &'a ReviewsState,
}

impl ReviewsPane<'_> {
    /// The pane; what a press asked for, when there was one this frame.
    pub fn ui(&mut self, ui: &mut Ui) -> Option<ReviewsGo> {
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
            Self::line(ui, &format!("PR reviews did not answer: {why}"), t.amber);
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

    /// "PR reviews N": the name and how many PRs of others are open.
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

    /// The bands, or why there are none: nothing until the first answer, no repo watched, no card read yet.
    fn body(&self, ui: &mut Ui, go: &mut Option<ReviewsGo>) {
        let t = theme::tokens(ui.ctx());
        let Some(answer) = &self.state.answer else {
            if self.state.failed.is_none() {
                Self::line(ui, "Reading PR reviews…", t.muted);
            }
            return;
        };
        if let Some(none) = &answer.band.none {
            Self::line(ui, none, t.muted);
            return;
        }
        if let Some(loading) = &answer.band.loading {
            Self::line(ui, loading, t.muted);
            return;
        }
        let now = clock::now();
        for band in &answer.band.bands {
            if let Some(press) = self.band(ui, band, now) {
                *go = Some(press);
            }
        }
    }

    /// One band: its heading, and under it its rows (or its empty words) while it is open. A row of a band whose cards
    /// stay closed opens its card on a click; Your turn and Ready draw theirs under every row.
    fn band(&self, ui: &mut Ui, band: &ReviewBand, now: i64) -> Option<ReviewsGo> {
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        let before = !band.folded;
        let mut open = before;
        let said = format!("· {}", band.said);
        let note = FoldNote {
            lead: "",
            warm: false,
            rest: if band.folded && !band.said.is_empty() {
                &said
            } else {
                ""
            },
        };
        widgets::fold_header(ui, &band.title, &band.count_words(), note, None, &mut open);
        if open {
            if band.rows.is_empty() {
                Self::line(ui, &band.empty, t.muted);
            }
            for row in &band.rows {
                if let Some(press) = self.row(ui, band, row, now) {
                    go = Some(press);
                }
            }
        }
        let folded = (open != before).then(|| ReviewsGo::Band {
            band: band.name.clone(),
            open,
        });
        folded.or(go)
    }

    /// One row, and its card under it while it shows.
    fn row(&self, ui: &mut Ui, band: &ReviewBand, row: &ReviewRow, now: i64) -> Option<ReviewsGo> {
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
        if let Some(back) = row.back.as_ref().filter(|_| painted.back) {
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
            };
            go = view.show(ui).or(go);
        }
        go
    }

    fn line(ui: &mut Ui, words: &str, colour: Color32) {
        Frame::new()
            .inner_margin(Margin::symmetric(theme::COVER_PAD_X, theme::COVER_PAD_Y))
            .show(ui, |ui| {
                ui.label(RichText::new(words).color(colour));
            });
    }
}
