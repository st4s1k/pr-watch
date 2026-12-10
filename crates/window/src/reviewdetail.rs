use crate::autoreview::AutoReviewRow;
use crate::detail::pick_text;
use crate::inplace::InPlace;
use crate::pending::{Control, Listed, Pending};
use crate::prw::CardAction;
use crate::reviewask::ReviewAsk;
use crate::reviewrow::ReviewRowView;
use crate::reviews::HeldGo;
use crate::reviews::{
    CardPill, CardTone, MorePill, PillItem, QueuedLine, ReviewCard, ReviewRow, Said,
};
use crate::reviewspane::ReviewsGo;
use crate::rowactions::RowAction;
use crate::running::{PrOf, Running};
use eframe::egui::{self, containers::Sides, Frame, Margin, OpenUrl, RichText, ScrollArea, Ui};
use prw_ui::spin::Spin;
use prw_ui::widgets::{self, selectable};
use prw_ui::{controls, parts, theme};

pub struct ReviewDetail<'a> {
    pub row: &'a ReviewRow,
    pub card: Option<&'a ReviewCard>,
    pub all_checks: bool,
    pub refused: Option<&'a str>,
    pub pending: &'a Pending,
}

impl ReviewDetail<'_> {
    pub fn empty(ui: &mut Ui) {
        pick_text(ui, "Pick a pull request in PR reviews");
    }

    pub fn show(&self, ui: &mut Ui) -> Option<ReviewsGo> {
        crate::profile_fn!();
        let mut go = None;
        let margin = Margin::symmetric(theme::DETAIL_PAD_X, theme::DETAIL_PAD_Y);
        ScrollArea::vertical()
            .id_salt(("review_detail", &self.row.key))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                Frame::new().inner_margin(margin).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.spacing_mut().item_spacing = egui::vec2(theme::SMALL_GAP, theme::TIGHT_GAP);
                    self.head(ui);
                    if let Some(card) = self.card {
                        ui.add_space(theme::ROW_GAP);
                        ui.spacing_mut().item_spacing.y = theme::SECTION_GAP;
                        self.body(ui, card, &mut go);
                    }
                });
            });
        go
    }

    fn head(&self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        let row = self.row;
        if !row.title.is_empty() {
            ui.add(selectable(
                RichText::new(&row.title).font(theme::semibold(theme::TITLE)),
            ));
        }
        let link = format!("{} #{} ↗", row.repo, row.number);
        if row.url.is_empty() {
            ui.add(selectable(RichText::new(link).color(t.blue)));
        } else {
            controls::web_link(ui, &link, &row.url);
        }
        let by = row.by().map(|by| format!("by {by}"));
        let pieces: Vec<String> = [by, row.size()].into_iter().flatten().collect();
        let tag = ReviewRowView::tag(row);
        if pieces.is_empty() && tag.is_none() {
            return;
        }
        ui.add_space(theme::TIGHT_GAP);
        Sides::new().shrink_left().truncate().show(
            ui,
            |ui| {
                if !pieces.is_empty() {
                    ui.add(selectable(RichText::new(pieces.join(" · ")).color(t.muted)));
                }
            },
            |ui| {
                if let Some(tag) = tag {
                    ReviewRowView::tag_pill(ui, tag);
                }
            },
        );
    }

    fn body(&self, ui: &mut Ui, card: &ReviewCard, go: &mut Option<ReviewsGo>) {
        let t = theme::tokens(ui.ctx());
        let row = self.row;
        if !card.notes.is_empty() {
            ui.label(RichText::new(&card.notes).color(t.muted));
        }
        if let Some(run) = &card.run {
            Self::said_line(ui, &run.meta);
        }
        self.pills(ui, card, go);
        self.waits(ui, card, go);
        Self::said_line(ui, &card.session);
        if !card.gone.is_empty() {
            ui.label(RichText::new(&card.gone).color(t.amber));
        }
        if let Some(line) = &card.merge_after {
            line.show(ui, t.amber);
        }
        Self::said_line(ui, &card.line);
        Self::stops(ui, &card.stops);
        self.auto_review(ui, card, go);
        self.bar(ui, card, go);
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

    fn auto_review(&self, ui: &mut Ui, card: &ReviewCard, go: &mut Option<ReviewsGo>) {
        let Some(line) = &card.auto_review else {
            return;
        };
        let row = AutoReviewRow {
            key: &self.row.key,
            repo: &self.row.repo,
            number: self.row.number,
            line,
            pending: self.pending,
            list: Listed::Reviews,
        };
        if let Some(action) = row.show(ui) {
            *go = Some(ReviewsGo::Card(action));
        }
    }

    fn waits(&self, ui: &mut Ui, card: &ReviewCard, go: &mut Option<ReviewsGo>) {
        let t = theme::tokens(ui.ctx());
        if let Some(line) = &card.queued {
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

    fn bar(&self, ui: &mut Ui, card: &ReviewCard, go: &mut Option<ReviewsGo>) {
        let row = self.row;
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
            self.review_resume(ui, card, go);
            self.review_now(ui, card, go);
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
            let stages = widgets::tooltip(
                RowAction::chip(ui, "Stages"),
                "The states this PR went through and is in",
            );
            if stages.clicked() {
                *go = Some(ReviewsGo::Stages {
                    key: row.key.clone(),
                });
            }
        });
    }

    fn review_resume(&self, ui: &mut Ui, card: &ReviewCard, go: &mut Option<ReviewsGo>) {
        let Some(press) = &card.resume else {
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

    fn review_now(&self, ui: &mut Ui, card: &ReviewCard, go: &mut Option<ReviewsGo>) {
        if self.busy().draw(ui) || InPlace::of(self.pending, &self.now()).draw(ui) {
            return;
        }
        let Some(press) = &card.go else { return };
        if press.off {
            let drawn = ui.add_enabled_ui(false, |ui| widgets::link(ui, &press.words, false));
            drawn.inner.on_disabled_hover_text(&press.tip);
            return;
        }
        if widgets::link(ui, &press.words, false)
            .on_hover_text(&press.tip)
            .clicked()
        {
            *go = Some(if press.asks {
                ReviewsGo::AskNow(ReviewAsk::new(
                    &self.row.key,
                    &self.row.repo,
                    self.row.number,
                    &self.row.title,
                    self.now(),
                ))
            } else {
                ReviewsGo::Card(self.now())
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

    fn pills(&self, ui: &mut Ui, card: &ReviewCard, go: &mut Option<ReviewsGo>) {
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
