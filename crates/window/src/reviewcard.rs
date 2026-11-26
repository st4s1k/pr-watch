// The opened card of one PR of someone else in the PR reviews pane, under its row: what `prw` works out and gives it (the
// cards' crate, `ReviewCard`). In order: what the background does next, the facts of a running review, the pills (stale
// main, a change request, a conflict, each failing check with "+2 more", the checks that run, the base and the level),
// the facts of its session, the line that says a review dropped your approval, how the last review ended, Approve (or
// Approve again), and while a review runs its steps with Pause, Stop and Open terminal. The window draws it and returns the
// press; a pill with a page opens it, and "+2 more" shows every failing check.
use crate::inplace::InPlace;
use crate::pending::{Control, Pending};
use crate::prw::CardAction;
use crate::reviewrow::ReviewRowView;
use crate::reviews::HeldGo;
use crate::reviews::{
    CardPill, CardTone, MorePill, PillItem, QueuedLine, ReviewCard, ReviewRow, Said,
};
use crate::reviewspane::ReviewsGo;
use crate::running::{PrOf, Running};
use eframe::egui::{self, Frame, Margin, OpenUrl, RichText, Sense, Stroke, Ui};
use prw_ui::spin::Spin;
use prw_ui::{parts, theme, widgets};

/// A card, with whether it shows every failing check and whether its row has a caret before its mark.
pub struct ReviewCardView<'a> {
    pub row: &'a ReviewRow,
    pub card: &'a ReviewCard,
    pub all_checks: bool,
    pub caret: bool,
    /// Review now was pressed and `prw` has not answered yet: the bar says "Queuing…".
    pub queuing: bool,
    /// Why `prw` did not start the review, while the card is what it was at the press.
    pub refused: Option<&'a str>,
    pub pending: &'a Pending,
}

impl ReviewCardView<'_> {
    /// Draws the card across the free width, with a line at its foot. What was pressed, when something was.
    pub fn show(&self, ui: &mut Ui) -> Option<ReviewsGo> {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        let left = ReviewRowView::text_left(self.caret) as i8;
        let frame = Frame::new().inner_margin(Margin {
            left,
            right: theme::PAD as i8,
            top: theme::NO_GAP as i8,
            bottom: theme::ROW_GAP as i8,
        });
        let shown = frame.show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing = egui::vec2(theme::SMALL_GAP, theme::ROW_GAP);
            self.body(ui, &mut go);
        });
        let rect = shown.response.rect;
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(theme::KIT_STROKE, t.hair),
        );
        go
    }

    fn body(&self, ui: &mut Ui, go: &mut Option<ReviewsGo>) {
        let t = theme::tokens(ui.ctx());
        let (card, row) = (self.card, self.row);
        if !card.notes.is_empty() {
            ui.label(RichText::new(&card.notes).color(t.muted));
        }
        if let Some(run) = &card.run {
            Self::said_line(ui, &run.meta);
        }
        self.pills(ui, go);
        self.waits(ui, go);
        Self::said_line(ui, &card.session);
        if !card.gone.is_empty() {
            ui.label(RichText::new(&card.gone).color(t.amber));
        }
        Self::said_line(ui, &card.line);
        self.bar(ui, go);
        if let Some(run) = &card.run {
            let (mut asking, mut watch) = (None, None);
            let on = PrOf {
                key: &row.key,
                repo: &row.repo,
                number: row.number,
            };
            if let Some(action) = Running::body(ui, on, &run.run, &mut asking, &mut watch) {
                *go = Some(ReviewsGo::Card(action));
            }
            if let Some(ask) = asking {
                *go = Some(ReviewsGo::Ask(ask));
            }
            if let Some(shown) = watch {
                *go = Some(ReviewsGo::Watch(shown));
            }
        }
    }

    /// The line of a review that was asked for: when it starts, or why it cannot, with the two words `prw` gives for a pass a
    /// limit holds (Copy as prompt, Open in my session). Else why Review now did not start one, in red.
    fn waits(&self, ui: &mut Ui, go: &mut Option<ReviewsGo>) {
        let t = theme::tokens(ui.ctx());
        if let Some(line) = &self.card.queued {
            self.queued(ui, line, go);
        } else if let Some(why) = self.refused {
            ui.label(RichText::new(why).color(t.red));
        }
    }

    fn queued(&self, ui: &mut Ui, line: &QueuedLine, go: &mut Option<ReviewsGo>) {
        let t = theme::tokens(ui.ctx());
        ui.horizontal_wrapped(|ui| {
            if line.spin {
                Spin::spinner(ui, theme::SPINNER_SMALL, t.muted);
            }
            ui.label(RichText::new(&line.words).color(t.muted));
            let Some(held) = &line.held else { return };
            match held.links(ui) {
                Some(HeldGo::Copy(prompt)) => *go = Some(ReviewsGo::Copy(prompt)),
                Some(HeldGo::Mine(key)) => {
                    *go = Some(ReviewsGo::Card(CardAction::HeldMine { key }));
                }
                None => {}
            }
        });
    }

    /// The bar, one line of blue words: Approve (or Approve again), Review now (Queuing… while `prw` answers, Queued once it
    /// is in line, Go first while it waits for a worker) and Move to Quiet.
    fn bar(&self, ui: &mut Ui, go: &mut Option<ReviewsGo>) {
        let (card, row) = (self.card, self.row);
        let words = card.approve.is_some()
            || card.go.is_some()
            || self.queuing
            || self.busy().words().is_some()
            || card.quiet.is_some()
            || card.did.is_some();
        if !words {
            return;
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::WIDE_GAP;
            if let Some(approve) = &card.approve {
                let action = CardAction::Approve {
                    key: row.key.clone(),
                    repo: row.repo.clone(),
                    number: row.number,
                    head: approve.head.clone(),
                };
                let place = InPlace::of(self.pending, &action);
                let pressed = !place.draw(ui)
                    && widgets::link(ui, &approve.words, false)
                        .on_hover_text(&approve.tip)
                        .clicked();
                place.reason(ui);
                if pressed {
                    *go = Some(ReviewsGo::Card(action));
                }
            }
            self.review_now(ui, go);
            self.busy().reason(ui);
            if let Some(quiet) = &card.quiet {
                if widgets::link(ui, &quiet.words, false)
                    .on_hover_text(&quiet.tip)
                    .clicked()
                {
                    *go = Some(ReviewsGo::Card(CardAction::Press {
                        key: row.key.clone(),
                        repo: row.repo.clone(),
                        number: row.number,
                        word: quiet.does.clone(),
                    }));
                }
            }
            if let Some(did) = &card.did {
                let tip = if did.running {
                    "Every step and what it did so far, in a panel"
                } else {
                    "Every step and what it did, in a panel"
                };
                if widgets::link(ui, "What it did", false)
                    .on_hover_text(tip)
                    .clicked()
                {
                    *go = Some(ReviewsGo::Did {
                        repo: row.repo.clone(),
                        number: row.number,
                        panel: Box::new(did.clone()),
                    });
                }
            }
        });
    }

    /// The bar's review word: "Queuing…" while the press waits, else what `prw` offers. A word that cannot be pressed (Queued)
    /// says why on hover.
    fn review_now(&self, ui: &mut Ui, go: &mut Option<ReviewsGo>) {
        if self.busy().draw(ui) {
            return;
        }
        let t = theme::tokens(ui.ctx());
        if self.queuing {
            Spin::spinner(ui, theme::SPINNER_SMALL, t.muted);
            ui.add_enabled_ui(false, |ui| widgets::link(ui, "Queuing…", false));
            return;
        }
        let Some(press) = &self.card.go else { return };
        if press.off {
            let drawn = ui.add_enabled_ui(false, |ui| widgets::link(ui, &press.words, false));
            drawn.inner.on_disabled_hover_text(&press.tip);
            return;
        }
        if widgets::link(ui, &press.words, false)
            .on_hover_text(&press.tip)
            .clicked()
        {
            *go = Some(ReviewsGo::ReviewNow {
                key: self.row.key.clone(),
                repo: self.row.repo.clone(),
                number: self.row.number,
            });
        }
    }

    fn busy(&self) -> InPlace<'_> {
        InPlace::at(
            self.pending,
            Control::Review("busy".into()),
            self.row.key.clone(),
        )
    }

    /// The pills, wrapped, in the order `prw` gave them: "+2 more" (every check and "Show less" once pressed) stands right
    /// after the failing checks.
    fn pills(&self, ui: &mut Ui, go: &mut Option<ReviewsGo>) {
        let card = self.card;
        if card.pills.is_empty() {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            for item in card.pill_line(self.all_checks) {
                match item {
                    PillItem::Pill(pill) => Self::pill(ui, pill),
                    PillItem::More(more) => {
                        if self.more(ui, more) {
                            *go = Some(ReviewsGo::Checks {
                                key: self.row.key.clone(),
                            });
                        }
                    }
                }
            }
        });
    }

    /// One pill: its click opens its page when `prw` names one.
    fn pill(ui: &mut Ui, pill: &CardPill) {
        let drawn = parts::pill(ui, &pill.words, pill.tone.pill(), pill.busy);
        let url = pill.url.as_deref().filter(|url| !url.is_empty());
        let drawn = match url {
            Some(_) => drawn.interact(Sense::click()),
            None => drawn,
        };
        let drawn = match pill.tip.is_empty() {
            true => drawn,
            false => drawn.on_hover_text(&pill.tip),
        };
        if let Some(url) = url.filter(|_| drawn.clicked()) {
            ui.ctx().open_url(OpenUrl::new_tab(url));
        }
    }

    /// The pill that shows or folds the failing checks past the third; whether it was pressed.
    fn more(&self, ui: &mut Ui, more: &MorePill) -> bool {
        let (words, tip) = match self.all_checks {
            true => (&more.less, &more.less_tip),
            false => (&more.words, &more.tip),
        };
        parts::pill(ui, words, more.tone.pill(), false)
            .interact(Sense::click())
            .on_hover_text(tip)
            .clicked()
    }

    /// A line of runs of words joined by " · ": each in its tone, with its hover text. Nothing for no run.
    fn said_line(ui: &mut Ui, said: &[Said]) {
        if said.is_empty() {
            return;
        }
        let t = theme::tokens(ui.ctx());
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = theme::NO_GAP;
            for (at, run) in said.iter().enumerate() {
                if at > 0 {
                    ui.label(RichText::new(" · ").color(t.faint));
                }
                let font = match run.tone {
                    CardTone::Muted => theme::regular(theme::BODY),
                    CardTone::Green | CardTone::Amber | CardTone::Red | CardTone::Plain => {
                        theme::semibold(theme::BODY)
                    }
                };
                let words = RichText::new(&run.words)
                    .font(font)
                    .color(run.tone.tone().colour(t));
                let label = ui.label(words);
                if !run.tip.is_empty() {
                    label.on_hover_text(&run.tip);
                }
            }
        });
    }
}
