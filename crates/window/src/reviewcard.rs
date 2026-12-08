use crate::inplace::InPlace;
use crate::pending::{Control, Listed, Pending};
use crate::prw::CardAction;
use crate::reviewrow::ReviewRowView;
use crate::reviews::HeldGo;
use crate::reviews::{
    CardPill, CardTone, MorePill, PillItem, QueuedLine, ReviewCard, ReviewRow, Said,
};
use crate::reviewspane::ReviewsGo;
use crate::running::{PrOf, Running};
use eframe::egui::{self, Frame, Margin, OpenUrl, RichText, Stroke, Ui};
use num_traits::ToPrimitive;
use prw_ui::spin::Spin;
use prw_ui::{parts, theme, widgets};

pub struct ReviewCardView<'a> {
    pub row: &'a ReviewRow,
    pub card: &'a ReviewCard,
    pub all_checks: bool,
    pub refused: Option<&'a str>,
    pub pending: &'a Pending,
}

impl ReviewCardView<'_> {
    pub fn show(&self, ui: &mut Ui) -> Option<ReviewsGo> {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        let left = ReviewRowView::text_left().to_i8().unwrap_or(i8::MAX);
        let frame = Frame::new().inner_margin(Margin {
            left,
            right: theme::PAD_MARGIN,
            top: theme::NO_MARGIN,
            bottom: theme::ROW_MARGIN,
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
        Self::stops(ui, &card.stops);
        self.bar(ui, go);
        if let Some(run) = &card.run {
            let (mut asking, mut watch) = (None, None);
            let on = PrOf {
                key: &row.key,
                repo: &row.repo,
                number: row.number,
                pending: self.pending,
                list: Listed::Reviews,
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
            match held.links(ui, self.pending, Listed::Reviews) {
                Some(HeldGo::Copy(prompt)) => *go = Some(ReviewsGo::Copy(prompt)),
                Some(HeldGo::Mine(key)) => {
                    *go = Some(ReviewsGo::Card(CardAction::HeldMine { key }));
                }
                None => {}
            }
        });
    }

    fn bar(&self, ui: &mut Ui, go: &mut Option<ReviewsGo>) {
        let (card, row) = (self.card, self.row);
        let words = card.approve.is_some()
            || card.go.is_some()
            || card.resume.is_some()
            || InPlace::of(self.pending, &self.now()).words().is_some()
            || self.busy().words().is_some()
            || card.quiet.is_some()
            || card.did.is_some();
        if !words {
            return;
        }
        ui.horizontal_wrapped(|ui| {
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
            self.review_resume(ui, go);
            self.review_now(ui, go);
            self.busy().reason(ui);
            if let Some(quiet) = &card.quiet {
                let action = CardAction::Press {
                    key: row.key.clone(),
                    repo: row.repo.clone(),
                    number: row.number,
                    word: quiet.does.clone(),
                };
                let place = InPlace::listed(self.pending, &action, Listed::Reviews);
                let pressed = !place.draw(ui)
                    && widgets::link(ui, &quiet.words, false)
                        .on_hover_text(&quiet.tip)
                        .clicked();
                place.reason(ui);
                if pressed {
                    *go = Some(ReviewsGo::Card(action));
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

    fn review_resume(&self, ui: &mut Ui, go: &mut Option<ReviewsGo>) {
        let Some(press) = &self.card.resume else {
            return;
        };
        let action = CardAction::ReviewResume {
            key: self.row.key.clone(),
            repo: self.row.repo.clone(),
            number: self.row.number,
            force: false,
        };
        let place = InPlace::of(self.pending, &action);
        let pressed = !place.draw(ui)
            && widgets::link(ui, &press.words, false)
                .on_hover_text(&press.tip)
                .clicked();
        place.reason(ui);
        if pressed {
            *go = Some(ReviewsGo::Card(action));
        }
    }

    fn review_now(&self, ui: &mut Ui, go: &mut Option<ReviewsGo>) {
        if self.busy().draw(ui) || InPlace::of(self.pending, &self.now()).draw(ui) {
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

    fn now(&self) -> CardAction {
        CardAction::ReviewNow {
            key: self.row.key.clone(),
            repo: self.row.repo.clone(),
            number: self.row.number,
        }
    }

    fn busy(&self) -> InPlace<'_> {
        InPlace::at(
            self.pending,
            Control::Review("busy".into()),
            self.row.key.clone(),
        )
    }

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

    fn pill(ui: &mut Ui, pill: &CardPill) {
        let url = pill.url.as_deref().filter(|url| !url.is_empty());
        let drawn = match url {
            Some(_) => parts::pill_link(ui, &pill.words, pill.tone.pill(), pill.busy),
            None => parts::pill(ui, &pill.words, pill.tone.pill(), pill.busy),
        };
        let drawn = if pill.tip.is_empty() {
            drawn
        } else {
            drawn.on_hover_text(&pill.tip)
        };
        if let Some(url) = url.filter(|_| drawn.clicked()) {
            ui.ctx().open_url(OpenUrl::new_tab(url));
        }
    }

    fn more(&self, ui: &mut Ui, more: &MorePill) -> bool {
        let (words, tip) = if self.all_checks {
            (&more.less, &more.less_tip)
        } else {
            (&more.words, &more.tip)
        };
        parts::pill_link(ui, words, more.tone.pill(), false)
            .on_hover_text(tip)
            .clicked()
    }

    fn stops(ui: &mut Ui, stops: &[String]) {
        if stops.is_empty() {
            return;
        }
        let t = theme::tokens(ui.ctx());
        for (at, why) in stops.iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = theme::NO_GAP;
                ui.label(
                    RichText::new(format!("Try {} stopped", at + 1))
                        .font(theme::semibold(theme::BODY))
                        .color(t.red),
                );
                ui.label(RichText::new(" · ").color(t.faint));
                ui.label(RichText::new(why).color(t.muted));
            });
        }
    }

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
                    CardTone::Blue
                    | CardTone::Green
                    | CardTone::Amber
                    | CardTone::Red
                    | CardTone::Plain => theme::semibold(theme::BODY),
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
