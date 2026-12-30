use crate::autoreview::AutoReviewRow;
use crate::blockedline::BlockedLineUi;
use crate::detail::{pick_text, Detail};
use crate::folds::Folds;
use crate::inplace::InPlace;
use crate::pending::{Control, Listed, Pending};
use crate::prw::CardAction;
use crate::reviewask::ReviewAsk;
use crate::reviewrow::ReviewRowView;
use crate::reviews::{
    CardPill, CardTone, CardToneUi, HeldGo, HeldView, MorePill, PillItem, QueuedLine, ReviewCard,
    ReviewRow, Said,
};
use crate::reviewspane::ReviewsGo;
use crate::reviewstages::ReviewStages;
use crate::running::{PrOf, Running};
use crate::slackthreads::SlackThreadsView;
use eframe::egui::{self, containers::Sides, Frame, Margin, RichText, ScrollArea, Stroke, Ui};
use prw_types::AskFor;
use prw_ui::spin::Spin;
use prw_ui::summaryfold::SummaryFold;
use prw_ui::weburl::WebUrl;
use prw_ui::widgets::{self, selectable};
use prw_ui::{controls, parts, theme};

pub struct ReviewDetail<'a> {
    pub row: &'a ReviewRow,
    pub card: Option<&'a ReviewCard>,
    pub all_checks: bool,
    pub refused: Option<&'a str>,
    pub pending: &'a Pending,
    pub folds: &'a mut Folds,
}

impl ReviewDetail<'_> {
    pub fn empty(ui: &mut Ui) {
        pick_text(ui, "Pick a pull request in PR reviews");
    }

    pub fn show(&mut self, ui: &mut Ui) -> Option<ReviewsGo> {
        let mut go = None;
        let margin = Margin::symmetric(theme::PANE_PAD, theme::PAD_MARGIN);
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
        let last_read = row.last_read.as_ref().filter(|lr| lr.active());
        let tag = self
            .card
            .is_none()
            .then(|| ReviewRowView::tag(row))
            .flatten();
        if pieces.is_empty() && last_read.is_none() && tag.is_none() {
            return;
        }
        ui.add_space(theme::TIGHT_GAP);
        let right_w = tag.map_or(0.0, |tag| {
            parts::pill_width(ui.ctx(), &tag.words) + theme::WIDE_GAP
        });
        let left_room = (ui.available_width() - right_w).max(0.0);
        let draw_left = |ui: &mut Ui| {
            let Some(lr) = last_read else {
                if !pieces.is_empty() {
                    ui.add(selectable(RichText::new(pieces.join(" · ")).color(t.muted)));
                }
                return;
            };
            let words = lr.long();
            let font = theme::regular(theme::BODY);
            let age_w = parts::text_width(ui.ctx(), &words, font.clone());
            let dot_w = parts::text_width(ui.ctx(), " · ", font.clone());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = theme::NO_GAP;
                let pieces_room = left_room - age_w - dot_w;
                if !pieces.is_empty() && pieces_room > 0.0 {
                    let joined = pieces.join(" · ");
                    let shown = if parts::text_width(ui.ctx(), &joined, font.clone()) > pieces_room
                    {
                        let galley =
                            widgets::truncated(ui, joined, font.clone(), t.muted, pieces_room);
                        galley
                            .rows
                            .first()
                            .map(|row| row.text())
                            .unwrap_or_default()
                    } else {
                        joined
                    };
                    if !shown.is_empty()
                        && parts::text_width(ui.ctx(), &shown, font.clone()) <= pieces_room + 1.0
                    {
                        ui.add(
                            egui::Label::new(RichText::new(format!("{shown} · ")).color(t.muted))
                                .selectable(true),
                        );
                    }
                }
                let resp =
                    ui.add(egui::Label::new(RichText::new(&words).color(t.muted)).selectable(true));
                widgets::tooltip(resp, &lr.tip(&row.repo));
            });
        };
        if let Some(tag) = tag {
            Sides::new().shrink_left().show(ui, draw_left, |ui| {
                ReviewRowView::tag_pill(ui, tag);
            });
        } else {
            draw_left(ui);
        }
    }

    fn body(&mut self, ui: &mut Ui, card: &ReviewCard, go: &mut Option<ReviewsGo>) {
        let t = theme::tokens(ui.ctx());
        let row = self.row;
        ReviewStages { row, card }.show(ui);
        self.bar(ui, card, go);
        self.open_blockers(ui, card, go);
        if let Some(run) = &card.run {
            Self::said_line(ui, &run.meta);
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
        self.secondary_folds(ui, card, go, t);
    }

    fn open_blockers(&self, ui: &mut Ui, card: &ReviewCard, go: &mut Option<ReviewsGo>) {
        let count = card.pills.len()
            + card.stops.len()
            + usize::from(!card.gone.is_empty())
            + usize::from(card.merge_after.is_some())
            + usize::from(card.queued.is_some())
            + usize::from(self.refused.is_some());
        if count == 0 {
            return;
        }
        let t = theme::tokens(ui.ctx());
        Frame::new()
            .fill(t.card)
            .stroke(Stroke::new(theme::KIT_STROKE, t.edge))
            .corner_radius(theme::corner())
            .inner_margin(Margin::symmetric(theme::PANE_PAD, theme::PAD_MARGIN))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = theme::ROW_GAP;
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Open blockers")
                            .font(theme::semibold(theme::BODY))
                            .color(t.text),
                    );
                    ui.label(RichText::new(count.to_string()).color(t.muted));
                });
                self.pills(ui, card, go);
                self.waits(ui, card, go);
                if !card.gone.is_empty() {
                    ui.label(RichText::new(&card.gone).color(t.amber));
                }
                if let Some(line) = &card.merge_after {
                    line.show(ui, t.amber);
                }
                Self::stops(ui, &card.stops);
            });
    }

    fn secondary_folds(
        &mut self,
        ui: &mut Ui,
        card: &ReviewCard,
        go: &mut Option<ReviewsGo>,
        t: &theme::Palette,
    ) {
        let row = self.row;
        if !card.notes.is_empty() || !row.words.is_empty() {
            let fold_key = Folds::review_part(&row.key, "description");
            let open = Detail::summary_fold(
                ui,
                self.folds,
                &fold_key,
                false,
                "Description",
                "",
                "State and notes",
            );
            if open {
                SummaryFold::body(ui, |ui| {
                    for words in [&card.notes, &row.words] {
                        if !words.is_empty() {
                            ui.label(RichText::new(words).color(t.muted));
                        }
                    }
                });
            }
        }
        if !card.session.is_empty() {
            let fold_key = Folds::review_part(&row.key, "reviewers");
            let hint = Self::joined(&card.session);
            let open =
                Detail::summary_fold(ui, self.folds, &fold_key, false, "Reviewers", "", &hint);
            if open {
                SummaryFold::body(ui, |ui| Self::said_line(ui, &card.session));
            }
        }
        if !card.line.is_empty() {
            let fold_key = Folds::review_part(&row.key, "settled");
            let hint = Self::joined(&card.line);
            let open = Detail::summary_fold(ui, self.folds, &fold_key, false, "Settled", "", &hint);
            if open {
                SummaryFold::body(ui, |ui| Self::said_line(ui, &card.line));
            }
        }
        if let Some(line) = &card.auto_review {
            let fold_key = Folds::review_part(&row.key, "auto_review");
            let state = if line.on { "On" } else { "Off" };
            let hint = if line.words.is_empty() {
                state.to_string()
            } else {
                format!("{state} \u{b7} {}", line.words)
            };
            let open =
                Detail::summary_fold(ui, self.folds, &fold_key, false, "Auto review", "", &hint);
            if open {
                SummaryFold::body(ui, |ui| self.auto_review(ui, card, go));
            }
        }
        if !card.slack_threads.is_empty() {
            SlackThreadsView::show(ui, self.folds, &row.key, &card.slack_threads);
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
        }
        if let Some(why) = self.refused {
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
            match HeldView::links(held, ui, self.pending, Listed::Reviews) {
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
                    && widgets::tooltip(widgets::link(ui, &approve.words, false), &approve.tip)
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
                    auto: false,
                    ask: AskFor::Full,
                };
                let place = InPlace::listed(self.pending, &action, Listed::Reviews);
                let pressed = !place.draw(ui)
                    && widgets::tooltip(widgets::link(ui, &quiet.words, false), &quiet.tip)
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
                if widgets::tooltip(widgets::link(ui, "What it did", false), tip).clicked() {
                    *go = Some(ReviewsGo::Did {
                        repo: row.repo.clone(),
                        number: row.number,
                        panel: Box::new(did.clone()),
                    });
                }
            }
            let stages =
                crate::rowactions::stages_button(ui, "The states this PR went through and is in");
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
            && widgets::tooltip(
                if card.approve.is_none() {
                    widgets::main_button(ui, &press.words)
                } else {
                    widgets::link(ui, &press.words, false)
                },
                &press.tip,
            )
            .clicked();
        place.reason(ui);
        if pressed {
            *go = Some(ReviewsGo::Card(action));
        }
    }

    fn review_now(&self, ui: &mut Ui, card: &ReviewCard, go: &mut Option<ReviewsGo>) {
        let action = self.now(
            card.go
                .as_ref()
                .map(|press| press.ask_for)
                .unwrap_or_default(),
        );
        if self.busy().draw(ui) || InPlace::of(self.pending, &action).draw(ui) {
            return;
        }
        let Some(press) = &card.go else { return };
        if press.off {
            let drawn = ui.add_enabled_ui(false, |ui| widgets::link(ui, &press.words, false));
            widgets::disabled_tooltip(drawn.inner, &press.tip);
            return;
        }
        if widgets::tooltip(widgets::link(ui, &press.words, false), &press.tip).clicked() {
            *go = Some(if press.asks {
                ReviewsGo::AskNow(ReviewAsk::new(
                    &self.row.repo,
                    self.row.number,
                    &self.row.title,
                    action,
                ))
            } else {
                ReviewsGo::Card(action)
            });
        }
    }

    fn now(&self, ask: AskFor) -> CardAction {
        CardAction::ReviewNow {
            key: self.row.key.clone(),
            repo: self.row.repo.clone(),
            number: self.row.number,
            auto: false,
            ask,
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
        let url = pill.url.as_deref().filter(|url| WebUrl::is_allowed(url));
        let drawn = match url {
            Some(_) => parts::pill_link(ui, &pill.words, pill.tone.pill(), pill.busy),
            None => parts::pill(ui, &pill.words, pill.tone.pill(), pill.busy),
        };
        let drawn = if pill.tip.is_empty() {
            drawn
        } else {
            widgets::tooltip(drawn, &pill.tip)
        };
        if let Some(url) = url.filter(|_| drawn.clicked()) {
            WebUrl::open(ui.ctx(), url);
        }
    }

    fn more(&self, ui: &mut Ui, more: &MorePill) -> bool {
        let (words, tip) = if self.all_checks {
            (&more.less, &more.less_tip)
        } else {
            (&more.words, &more.tip)
        };
        widgets::tooltip(parts::pill_link(ui, words, more.tone.pill(), false), tip).clicked()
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

    pub(crate) fn joined(said: &[Said]) -> String {
        let words: Vec<&str> = said
            .iter()
            .map(|one| one.words.as_str())
            .filter(|words| !words.is_empty())
            .collect();
        words.join(" \u{b7} ")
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
                    widgets::tooltip(label, &run.tip);
                }
            }
        });
    }
}
