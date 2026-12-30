use crate::blockedline::BlockedLineUi;
use crate::cardbar::CardBar;
use crate::cardouts::Outs;
use crate::chatstate::ChatUse;
use crate::fold::Fold;
use crate::foldbody::FoldBody;
use crate::folds::Folds;
use crate::handsteps::HandView;
use crate::inplace::InPlace;
use crate::liveline::LiveLine;
use crate::mainview::MainView;
use crate::myprs::{
    parts, Card, CardFold, CardReview, CardStep, CardUi, FoldLine, FoldRow, PieceView,
    PlanCriterion, ReviewCriteria, RowMarkUi,
};
use crate::offer::OwnerOffer;
use crate::pending::{Control, Pending};
use crate::prw::CardAction;
use crate::reviewersrow::ReviewersRow;
use crate::reviewfold::ReviewSettled;
use crate::rowactions::Show;
use crate::rowtext::RowSpot;
use crate::running::{PrOf, Running};
use crate::slackthreads::SlackThreadsView;
use crate::state::State;
use crate::ticketdetail::TicketDetail;
use eframe::egui::{
    self, containers::Sides, text::LayoutJob, Align, Frame, Label, Layout, Margin, Pos2, Rect,
    RichText, Role, ScrollArea, Sense, Stroke, Ui, UiBuilder, WidgetInfo,
};
use prw_ui::controls;
use prw_ui::density::Density;
use prw_ui::inline::{InlineText, Piece as UiPiece};
use prw_ui::spin::Spin;
use prw_ui::splitrow::SplitRow;
use prw_ui::summaryfold::SummaryFold;
use prw_ui::theme;
use prw_ui::wholefacts::WholeFacts;
use prw_ui::widgets::{self, selectable, FoldNote};

const ASK: &str = "Ask \u{203a}";
const TITLE_ROWS: usize = 2;

struct FoldSpan<'a> {
    rect: Rect,
    x: f32,
    right: f32,
    owner_text: &'a str,
    offer: Option<&'a OwnerOffer>,
    offer_width: Option<f32>,
}

pub struct Detail<'a> {
    pub state: &'a mut State,
    pub view: MainView,
}

pub(crate) fn pick_text(ui: &mut Ui, words: &str) {
    let t = theme::tokens(ui.ctx());
    ui.add_space(theme::WIDE_GAP);
    ui.vertical_centered(|ui| ui.label(RichText::new(words).color(t.muted)));
}

pub(crate) fn criterion(ui: &mut Ui, item: &PlanCriterion) {
    let t = theme::tokens(ui.ctx());
    ui.horizontal_top(|ui| {
        let (dot_colour, filled) = match item.status.as_str() {
            "done" => (t.green, true),
            "test written" => (t.blue, true),
            _ => (t.muted, false),
        };
        controls::line_dot(ui, dot_colour, filled);
        let pieces: Vec<UiPiece> = if item.pieces.is_empty() {
            vec![UiPiece::Text(item.text.clone())]
        } else {
            item.pieces.iter().map(PieceView::to_ui).collect()
        };
        InlineText::draw(ui, &pieces, t.text);
    });
}

impl Detail<'_> {
    pub fn ui(&mut self, ui: &mut Ui) -> Option<CardAction> {
        if self.view == MainView::MyTickets {
            let mut pressed = None;
            TicketDetail {
                tickets: &mut self.state.tickets,
                folds: &mut self.state.folds,
                pending: &self.state.pending,
                asking: &mut self.state.asking,
                starting: &mut self.state.starting,
                claim_wanted: &mut self.state.claim_wanted,
                watch: &mut self.state.watch,
                show: &mut self.state.show,
                pressed: &mut pressed,
            }
            .ui(ui);
            return pressed;
        }
        let (card, mut outs) = Outs::of(&mut *self.state);
        let Some(card) = card else {
            pick_text(ui, "Pick a pull request in My PRs");
            return None;
        };

        let mut action = None;

        ScrollArea::vertical()
            .id_salt(("my_pr_detail", &card.key))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = theme::NO_GAP;
                Frame::new()
                    .inner_margin(Margin::symmetric(theme::PANE_PAD, theme::PAD_MARGIN))
                    .show(ui, |ui| {
                        Self::head(ui, card, outs.pending);
                        ui.add_space(theme::SECTION_GAP);
                        Self::claim(ui, card);
                        if !card.steps.is_empty() {
                            Self::steps(ui, &card.steps, &mut outs);
                            ui.add_space(theme::SECTION_GAP);
                        }
                        if let Some(pressed) = CardBar::offers(ui, card, &mut outs) {
                            action = Some(pressed);
                        }
                        if let Some(fold) = &card.fold {
                            ui.add_space(theme::SECTION_GAP);
                            if let Some(pressed) = Self::fold(ui, card, fold, &mut outs) {
                                action = Some(pressed);
                            }
                        }
                        if let Some(hand) = &card.hand {
                            ui.add_space(theme::SECTION_GAP);
                            let key = &card.key;
                            HandView::plain(key, hand).ui(ui, outs.folds);
                        }
                        if let Some(pressed) = Self::reviewers(ui, card, &mut outs) {
                            action = Some(pressed);
                        }
                        if !card.plan.is_empty() {
                            ui.add_space(theme::SECTION_GAP);
                            Self::plan(ui, card, outs.folds);
                        }
                        if let Some(review) = &card.review {
                            ui.add_space(theme::SECTION_GAP);
                            if let Some(pressed) = Self::review(ui, card, review, &mut outs) {
                                action = Some(pressed);
                            }
                        }
                        if !card.slack_threads.is_empty() {
                            ui.add_space(theme::SECTION_GAP);
                            SlackThreadsView::show(ui, outs.folds, &card.key, &card.slack_threads);
                        }
                        ui.add_space(theme::SECTION_GAP);
                        let auto_key = Folds::part(&card.key, parts::AUTO);
                        let auto_hint = Self::auto_hint(card);
                        if Self::summary_fold(
                            ui,
                            outs.folds,
                            &auto_key,
                            false,
                            "Automation",
                            "",
                            &auto_hint,
                        ) {
                            let pressed = SummaryFold::body(ui, |ui| {
                                CardBar::switches(ui, card, outs.pending)
                            });
                            action = pressed.or(action.take());
                        }
                    });
            });
        action
    }

    fn reviewers(ui: &mut Ui, card: &Card, outs: &mut Outs<'_>) -> Option<CardAction> {
        let reviewers = card.reviewers.as_ref()?;
        ui.add_space(theme::SECTION_GAP);
        let key = Folds::part(&card.key, parts::REVIEWERS);
        let count = if reviewers.people.is_empty() {
            String::new()
        } else {
            reviewers.people.len().to_string()
        };
        let approved = reviewers.people.iter().filter(|p| p.approved).count();
        let hint = if reviewers.people.is_empty() {
            "Nobody asked".to_string()
        } else {
            format!("{approved} approved")
        };
        if !Self::summary_fold(ui, outs.folds, &key, false, "Reviewers", &count, &hint) {
            return None;
        }
        let row = ReviewersRow { card, reviewers };
        SummaryFold::body(ui, |ui| row.show(ui, outs))
    }

    pub(crate) fn title(ui: &mut Ui, words: &str) {
        let t = theme::tokens(ui.ctx());
        let font = theme::semibold(theme::TITLE);
        let room = ui.available_width();
        let mut title = LayoutJob::simple(words.to_owned(), font, t.text, room);
        title.wrap.max_rows = TITLE_ROWS;
        ui.add(Label::new(title).selectable(true).wrap());
    }

    fn claim(ui: &mut Ui, card: &Card) {
        let Some(claim) = card.ticket_claim.as_ref().filter(|c| !c.line.is_empty()) else {
            return;
        };
        let t = theme::tokens(ui.ctx());
        let words = WholeFacts::of(
            ui,
            &claim.line,
            ui.available_width(),
            &theme::regular(theme::BODY),
        );
        ui.add(widgets::selectable_wrap(
            RichText::new(words).color(t.muted),
        ));
        ui.add_space(theme::ROW_GAP);
    }

    fn head(ui: &mut Ui, card: &Card, pending: &Pending) {
        let t = theme::tokens(ui.ctx());
        Sides::new().shrink_left().show(
            ui,
            |ui| Self::title(ui, &card.title),
            |ui| {
                let label = card.number_words();
                if card.url.is_empty() {
                    ui.add(selectable(RichText::new(label).color(t.blue)));
                } else {
                    controls::web_link(ui, &label, &card.url);
                }
            },
        );
        let byline = card.meta();
        let last_read = card.last_read.as_ref().filter(|lr| lr.active());
        if !byline.is_empty() || last_read.is_some() {
            ui.add_space(theme::TIGHT_GAP);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = theme::NO_GAP;
                if !byline.is_empty() {
                    let end = if last_read.is_some() { " · " } else { "" };
                    let words = WholeFacts::of(
                        ui,
                        &format!("{byline}{end}"),
                        ui.available_width(),
                        &theme::regular(theme::BODY),
                    );
                    let words = RichText::new(words).color(t.muted);
                    ui.add(widgets::selectable_wrap(words));
                }
                if let Some(lr) = last_read {
                    let words = lr.long();
                    let resp = ui.add(
                        egui::Label::new(RichText::new(&words).color(t.muted)).selectable(true),
                    );
                    widgets::tooltip(resp, &lr.tip(&card.repo));
                }
            });
        }
        ui.add_space(theme::TIGHT_GAP);
        ui.horizontal_wrapped(|ui| {
            let strong = |words: &str, colour| {
                let font = theme::semibold(theme::BODY);
                widgets::selectable_wrap(RichText::new(words).font(font).color(colour))
            };
            if !InPlace::at(pending, Control::Rebase, card.key.clone()).draw(ui) {
                let colour = card.tone().colour(t);
                if card.icon.as_deref() == Some("spinner") {
                    Spin::spinner(ui, theme::SPINNER_SMALL, colour);
                }
                let word = card.stand_word();
                if !word.is_empty() {
                    ui.add(strong(word, colour));
                }
            }
            if let Some(calls) = card.calls_words() {
                ui.add(strong(&calls, t.amber));
            }
        });
        if let Some(line) = &card.merge_after {
            ui.add_space(theme::TIGHT_GAP);
            line.show(ui, t.amber);
        }
        if let Some(tip) = card.tip.as_deref().filter(|tip| !tip.is_empty()) {
            ui.add_space(theme::TIGHT_GAP);
            ui.add(widgets::selectable_wrap(RichText::new(tip).color(t.muted)));
        } else if !(card.fold.is_some() && card.has_ready_fact()) {
            if let Some(fact) = card.fact_words() {
                ui.add_space(theme::TIGHT_GAP);
                ui.add(widgets::selectable_wrap(RichText::new(fact).color(t.muted)));
            }
        }
        if let Some(stopped) = &card.stopped {
            if !stopped.stays.is_empty() {
                ui.add_space(theme::TIGHT_GAP);
                ui.add(widgets::selectable_wrap(
                    RichText::new(&stopped.stays).color(t.muted),
                ));
            }
            if let Some(why) = pending.reason(&Control::Word("pr-resume".into()), &card.key) {
                ui.add_space(theme::TIGHT_GAP);
                widgets::refused(ui, why);
            }
        }
    }

    fn steps(ui: &mut Ui, steps: &[CardStep], outs: &mut Outs) {
        let t = theme::tokens(ui.ctx());
        Frame::new()
            .fill(t.card)
            .stroke(Stroke::new(theme::KIT_STROKE, t.edge))
            .corner_radius(theme::corner())
            .inner_margin(Margin::symmetric(theme::PANE_PAD, theme::PAD_MARGIN))
            .show(ui, |ui| {
                if Density::of_ui(ui).is_compact() {
                    for (at, step) in steps.iter().enumerate() {
                        if at > 0 {
                            ui.add_space(theme::ROW_GAP);
                        }
                        Self::step_cell(ui, step, outs);
                    }
                } else {
                    Self::step_row(ui, steps, steps.len(), outs);
                }
            });
        LiveLine::show(ui, steps, outs);
    }

    fn step_row(ui: &mut Ui, steps: &[CardStep], columns: usize, outs: &mut Outs) {
        ui.columns(columns, |cols| {
            for (col, step) in cols.iter_mut().zip(steps) {
                col.with_layout(egui::Layout::top_down(egui::Align::LEFT), |ui| {
                    Self::step_cell(ui, step, outs);
                });
            }
        });
    }

    fn step_cell(ui: &mut Ui, step: &CardStep, outs: &mut Outs) {
        let t = theme::tokens(ui.ctx());
        let (dot_colour, filled) = match step.state.as_str() {
            "done" => (t.green, true),
            "stuck" => (t.red, true),
            "run" => (t.blue, true),
            "you" => (t.amber, true),
            "waits" => (t.amber, false),
            _ => (t.muted, false),
        };
        ui.horizontal(|ui| {
            if step.is_active() {
                controls::breathing_dot(ui, dot_colour);
            } else {
                controls::dot(ui, dot_colour, filled);
            }
            ui.label(RichText::new(&step.name).font(theme::semibold(theme::BODY)));
        });
        LiveLine::step_fact(ui, step, outs);
    }

    fn fold(ui: &mut Ui, card: &Card, fold: &CardFold, outs: &mut Outs) -> Option<CardAction> {
        let t = theme::tokens(ui.ctx());
        if fold.line.state == "ready" {
            ui.label(
                RichText::new("Ready to merge · all clear")
                    .font(theme::semibold(theme::BODY))
                    .color(t.green),
            );
            return Self::fold_tail(ui, card, fold, outs, false);
        }
        let (title, count) = match fold.line.state.as_str() {
            "review" => (
                "Ready for review",
                FoldLine::waiting(&fold.line.say, fold.line.checks).to_string(),
            ),
            _ => (
                "Not ready",
                format!(
                    "{} left before merge",
                    fold.line.left.unwrap_or(fold.rows.len() as u64)
                ),
            ),
        };
        let key = Folds::part(&card.key, parts::READY);
        let top = ui.cursor().top();
        let open = Self::fold_header(ui, outs.folds, &key, true, title, &count, "");
        if !fold.line.asked.is_empty() {
            let head = Rect::from_x_y_ranges(ui.max_rect().x_range(), top..=ui.min_rect().bottom());
            let response = ui.interact(head, ui.scope_id().with("asked"), Sense::hover());
            widgets::tooltip(response, &fold.line.asked.join("\n"));
        }
        if !open {
            return None;
        }

        let mut action = None;
        for row in &fold.rows {
            action = Self::fold_row(ui, card, row, outs).or(action);
        }
        if !fold.green.is_empty() {
            ui.add_space(theme::ROW_GAP);
            Self::indented_note(ui, RichText::new(&fold.green).color(t.faint));
        }
        Self::fold_tail(ui, card, fold, outs, true).or(action)
    }

    fn indented_note(ui: &mut Ui, words: RichText) {
        Frame::new()
            .inner_margin(Margin {
                left: theme::HEAD_TEXT_MARGIN,
                right: theme::PAD_MARGIN,
                top: theme::NO_MARGIN,
                bottom: theme::NO_MARGIN,
            })
            .show(ui, |ui| {
                ui.label(words);
            });
    }

    fn fold_tail(
        ui: &mut Ui,
        card: &Card,
        fold: &CardFold,
        outs: &mut Outs,
        indented: bool,
    ) -> Option<CardAction> {
        let t = theme::tokens(ui.ctx());
        let mut action = None;
        for head in &fold.heads {
            if !head.is_empty() {
                ui.add_space(theme::TIGHT_GAP);
                let words = RichText::new(format!("Heads-up: {head}")).color(t.muted);
                if indented {
                    Self::indented_note(ui, words);
                } else {
                    ui.label(words);
                }
            }
        }
        if let Some(soft) = &fold.soft {
            ui.add_space(theme::ROW_GAP);
            let key = Folds::part(&card.key, parts::SOFT);
            if Self::fold_header(ui, outs.folds, &key, false, &soft.summary, "", "") {
                for row in &soft.rows {
                    action = Self::fold_row(ui, card, row, outs).or(action);
                }
            }
        }
        action
    }

    fn fold_row(ui: &mut Ui, card: &Card, row: &FoldRow, outs: &mut Outs) -> Option<CardAction> {
        let t = theme::tokens(ui.ctx());
        let key = Folds::part(&card.key, &row.part);
        let mut is_open = outs.folds.open(&key, row.call);
        let sense = if row.body {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), theme::ROW), sense);
        if row.body {
            response.widget_info(|| {
                WidgetInfo::selected(Role::Button, true, is_open, row.title.as_str())
            });
            if response.clicked() {
                is_open = !is_open;
                outs.folds.keep(&key, is_open);
            }
        } else {
            response.widget_info(|| WidgetInfo::labeled(Role::Label, true, row.title.as_str()));
        }

        if response.hovered() && row.body {
            ui.painter().rect_filled(rect, theme::NO_GAP, t.hover);
        }
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(theme::KIT_STROKE, t.hair),
        );

        let cy = rect.center().y;
        let mut x = rect.left() + theme::PAD;
        if row.body {
            widgets::caret(ui, Pos2::new(x + theme::CARET / 2.0, cy), is_open);
        }
        x += theme::CARET + theme::PAD;
        widgets::mark(ui, Pos2::new(x, cy), row.mark.mark());
        x += theme::CARET;

        let owner_text = if row.owner.said.is_empty() {
            row.owner.name.as_str()
        } else {
            row.owner.said.as_str()
        };
        let owner_colour = match row.owner.kind.as_str() {
            "you" | "call" => t.amber,
            "told" | "session" => t.blue,
            _ => t.muted,
        };
        let mut right = rect.right() - theme::PAD;
        let offer = card
            .ticket_claim
            .is_none()
            .then(|| OwnerOffer::of(card, &row.owner))
            .flatten();
        let offer_width = offer
            .as_ref()
            .map(|offer| SplitRow::label_w(ui, offer.words(outs.pending)));
        let offer_space = offer_width.map_or(theme::NO_GAP, |w| w + theme::WIDE_GAP);
        let avail = (right - x).max(theme::NO_GAP);
        let min_title = (avail * 0.4).min(120.0);
        let owner_max = (avail - min_title - offer_space).max(theme::NO_GAP);
        if !owner_text.is_empty() && owner_max > theme::NO_GAP {
            let galley = widgets::truncated(
                ui,
                owner_text,
                theme::regular(theme::BODY),
                owner_colour,
                owner_max,
            );
            let ox = (right - galley.size().x).max(x);
            let salt = (&card.key, &row.part, "owner");
            RowSpot { left: ox, cy }.words(ui, galley, owner_text, salt);
            right = (ox - theme::WIDE_GAP).max(x);
        }

        let span = FoldSpan {
            rect,
            x,
            right,
            owner_text,
            offer: offer.as_ref(),
            offer_width,
        };
        let pressed = Self::fold_row_controls(ui, card, row, outs, &span);
        if row.body && is_open {
            FoldBody::show(ui, card, row, outs).or(pressed)
        } else {
            pressed
        }
    }

    fn fold_row_controls(
        ui: &mut Ui,
        card: &Card,
        row: &FoldRow,
        outs: &mut Outs,
        span: &FoldSpan<'_>,
    ) -> Option<CardAction> {
        let t = theme::tokens(ui.ctx());
        let cy = span.rect.center().y;
        let x = span.x;
        let mut right = span.right;
        let mut pressed = None;
        if let (Some(offer), Some(width)) = (span.offer, span.offer_width) {
            let cell = Rect::from_min_max(
                Pos2::new((right - width).max(x), span.rect.top()),
                Pos2::new(right, span.rect.bottom()),
            );
            pressed = ui
                .scope_builder(
                    UiBuilder::new()
                        .max_rect(cell)
                        .layout(Layout::left_to_right(Align::Center)),
                    |ui| offer.draw(ui, outs.pending),
                )
                .inner;
            right = (cell.left() - theme::WIDE_GAP).max(x);
        }
        if ui.rect_contains_pointer(span.rect) {
            let (asked, left) = Self::ask_link(ui, span.rect, x, right);
            right = left.max(x);
            if asked {
                let quote = if span.owner_text.is_empty() {
                    row.title.clone()
                } else {
                    format!("{} \u{b7} {}", row.title, span.owner_text)
                };
                let using = ChatUse::pr(&card.key, card.ticket.as_deref());
                *outs.show = Some(Show::Ask(using, quote));
            }
        }
        let room = (right - x).max(theme::NO_GAP);
        let title = widgets::truncated(ui, &row.title, theme::regular(theme::BODY), t.text, room);
        let salt = (&card.key, &row.part, "title");
        RowSpot { left: x, cy }.words(ui, title, &row.title, salt);
        if let Some(offer) = span.offer {
            offer.reason(ui, outs.pending);
        }
        pressed
    }

    fn ask_link(ui: &mut Ui, rect: Rect, min_left: f32, right: f32) -> (bool, f32) {
        let t = theme::tokens(ui.ctx());
        let width = ui
            .painter()
            .layout_no_wrap(ASK.to_owned(), theme::regular(theme::BODY), t.blue)
            .size()
            .x;
        let cell = Rect::from_min_max(
            Pos2::new((right - width).max(min_left), rect.top()),
            Pos2::new(right, rect.bottom()),
        );
        let asked = ui
            .scope_builder(
                UiBuilder::new()
                    .max_rect(cell)
                    .layout(Layout::left_to_right(Align::Center)),
                |ui| widgets::link(ui, ASK, false).clicked(),
            )
            .inner;
        (asked, cell.left() - theme::WIDE_GAP)
    }

    fn plan(ui: &mut Ui, card: &Card, folds: &mut Folds) {
        let count = card.plan.len().to_string();
        let note = card.ticket.as_deref().unwrap_or("");
        let key = Folds::part(&card.key, parts::PLAN);
        if !Self::summary_fold(ui, folds, &key, false, "Plan", &count, note) {
            return;
        }
        SummaryFold::body(ui, |ui| {
            ui.spacing_mut().item_spacing.y = theme::ROW_GAP;
            for item in &card.plan {
                criterion(ui, item);
            }
        });
    }

    fn review(
        ui: &mut Ui,
        card: &Card,
        review: &CardReview,
        outs: &mut Outs,
    ) -> Option<CardAction> {
        if review.running {
            let on = PrOf::of(card, outs.pending);
            return Running::show(ui, on, &review.run, outs.asking, outs.watch);
        }
        let key = Folds::part(&card.key, parts::REVIEW);
        let start = !review.rows.is_empty();
        let hint = if outs.folds.open(&key, start) {
            ""
        } else {
            &review.summary
        };
        if !Self::summary_fold(ui, outs.folds, &key, start, "Review", &review.count, hint) {
            return None;
        }
        SummaryFold::body(ui, |ui| Self::review_body(ui, card, review, outs))
    }

    fn review_body(
        ui: &mut Ui,
        card: &Card,
        review: &CardReview,
        outs: &mut Outs,
    ) -> Option<CardAction> {
        let t = theme::tokens(ui.ctx());
        if !review.summary.is_empty() {
            ui.label(RichText::new(&review.summary).color(t.text));
        }
        if let Some(criteria) = &review.criteria {
            Self::criteria(ui, criteria);
        }
        crate::reviewfold::ReviewFold::facts_line(ui, &review.facts);
        if let Some(fixed) = &review.fixed {
            crate::reviewfold::ReviewFold::fixed(ui, fixed);
        }
        let mut action = None;
        for row in &review.rows {
            action = Self::fold_row(ui, card, row, outs).or(action);
        }
        if let Some(settled) = &review.settled {
            action = Self::settled(ui, card, settled, outs).or(action);
        }
        action
    }

    fn criteria(ui: &mut Ui, criteria: &ReviewCriteria) {
        let t = theme::tokens(ui.ctx());
        let font = theme::semibold(theme::BODY);
        let number_w = criteria
            .rows
            .iter()
            .map(|row| prw_ui::parts::text_width(ui.ctx(), &row.n, font.clone()))
            .fold(theme::NO_GAP, f32::max);
        for row in &criteria.rows {
            ui.add_space(theme::TIGHT_GAP);
            ui.horizontal_wrapped(|ui| {
                let number = RichText::new(&row.n).font(font.clone()).color(t.muted);
                let drawn = ui.label(number).rect.width();
                ui.add_space(number_w - drawn);
                ui.label(RichText::new(&row.says).color(t.text));
                if !row.verdict.is_empty() {
                    let colour = match row.verdict.as_str() {
                        "met" => t.green,
                        "out of scope" => t.faint,
                        _ => t.amber,
                    };
                    ui.label(RichText::new(&row.verdict).color(colour));
                }
            });
        }
    }

    fn settled(
        ui: &mut Ui,
        card: &Card,
        settled: &ReviewSettled,
        outs: &mut Outs,
    ) -> Option<CardAction> {
        let t = theme::tokens(ui.ctx());
        let key = Folds::part(&card.key, parts::SETTLED);
        let count = settled.count.to_string();
        if !Self::summary_fold(ui, outs.folds, &key, false, &settled.summary, &count, "") {
            return None;
        }
        SummaryFold::body(ui, |ui| {
            let mut action = None;
            for section in &settled.sections {
                ui.label(RichText::new(&section.heading).color(t.muted));
                for row in &section.rows {
                    action = Self::fold_row(ui, card, row, outs).or(action);
                }
            }
            action
        })
    }

    pub(crate) fn summary_fold(
        ui: &mut Ui,
        folds: &mut Folds,
        key: &Fold<'_>,
        start: bool,
        title: &str,
        count: &str,
        hint: &str,
    ) -> bool {
        let kept = folds.open(key, start);
        let mut open = kept;
        widgets::summary_fold(ui, title, count, hint, &mut open);
        if open != kept {
            folds.keep(key, open);
        }
        open
    }

    fn auto_hint(card: &Card) -> String {
        let state = |on: bool| if on { "On" } else { "Off" };
        format!(
            "Fix: {} \u{b7} Push: {}",
            state(card.auto.auto_fix),
            state(card.auto.auto_push)
        )
    }

    fn fold_header(
        ui: &mut Ui,
        folds: &mut Folds,
        key: &Fold<'_>,
        start: bool,
        title: &str,
        count: &str,
        note: &str,
    ) -> bool {
        let kept = folds.open(key, start);
        let mut open = kept;
        widgets::fold_header(
            ui,
            title,
            count,
            FoldNote {
                rest: note,
                ..FoldNote::default()
            },
            None,
            &mut open,
        );
        if open != kept {
            folds.keep(key, open);
        }
        open
    }
}
