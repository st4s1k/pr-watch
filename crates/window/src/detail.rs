// The detail pane: the picked PR card's head, its bar (the switches Auto-fix and Auto-push, and what else the card offers: Review
// now, Send all to my session, the session's moves, Stages, What it did: `CardBar`), step strip, Not ready fold with the presses
// `prw` offers in its owner cells (Push, Mark it ready on GitHub) and opened item bodies (`FoldBody`), Plan row with inline code
// pieces, and Review row.
use crate::cardbar::CardBar;
use crate::cardouts::Outs;
use crate::foldbody::FoldBody;
use crate::folds::Folds;
use crate::myprs::{parts, Card, CardFold, CardReview, CardStep, FoldRow, Piece, PlanCriterion};
use crate::offer::OwnerOffer;
use crate::prw::CardAction;
use crate::running::{PrOf, Running};
use crate::state::State;
use eframe::egui::{
    self, containers::Sides, Frame, Margin, Pos2, Rect, RichText, Role, ScrollArea, Sense, Stroke,
    Ui, UiBuilder, WidgetInfo,
};
use prw_ui::controls;
use prw_ui::inline::{InlineText, Piece as UiPiece};
use prw_ui::spin::Spin;
use prw_ui::theme;
use prw_ui::widgets::{self, selectable, FoldNote};

/// The detail pane, over the window's state.
pub struct Detail<'a> {
    pub state: &'a mut State,
}

/// One acceptance criterion of a plan: a dot for how far it got, then its words with the code pieces drawn as code.
pub(crate) fn criterion(ui: &mut Ui, item: &PlanCriterion) {
    let t = theme::tokens(ui.ctx());
    ui.horizontal_top(|ui| {
        let (dot_colour, filled) = match item.status.as_str() {
            "done" => (t.green, true),
            "test written" => (t.blue, true),
            _ => (t.muted, false),
        };
        controls::dot(ui, dot_colour, filled);
        let pieces: Vec<UiPiece> = if item.pieces.is_empty() {
            vec![UiPiece::Text(item.text.clone())]
        } else {
            item.pieces.iter().map(Piece::to_ui).collect()
        };
        InlineText::draw(ui, &pieces, t.text);
    });
}

impl Detail<'_> {
    pub fn ui(&mut self, ui: &mut Ui) -> Option<CardAction> {
        let t = theme::tokens(ui.ctx());
        let Some(card) = self
            .state
            .selected
            .as_deref()
            .and_then(|key| {
                self.state
                    .my_prs
                    .as_ref()?
                    .band
                    .cards
                    .iter()
                    .find(|c| c.key == key)
            })
            .cloned()
        else {
            ui.add_space(theme::WIDE_GAP);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("Pick a pull request in the list").color(t.muted))
            });
            return None;
        };

        // A card opened in the list draws its body there; this pane never draws it a second time.
        let in_list = self.state.opened.contains(&card.key);
        let mut action = None;
        let mut outs = Outs::of(&mut *self.state);

        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = theme::NO_GAP;
                Frame::new()
                    .inner_margin(Margin::symmetric(theme::DETAIL_PAD_X, theme::DETAIL_PAD_Y))
                    .show(ui, |ui| {
                        Self::head(ui, &card);
                        if in_list {
                            ui.add_space(theme::SECTION_GAP);
                            ui.label(RichText::new("Opened in the list").color(t.faint));
                        } else {
                            action = Self::body(ui, &card, &mut outs);
                        }
                    });
            });
        action
    }

    /// What an opened card shows under its head: its bar, step strip, Not ready fold, Plan and Review. Drawn under the
    /// card's row in the list, or here when the card is only picked.
    pub(crate) fn body(ui: &mut Ui, card: &Card, outs: &mut Outs) -> Option<CardAction> {
        let mut action = None;
        ui.add_space(theme::SECTION_GAP);
        if let Some(pressed) = CardBar::show(ui, card, outs) {
            action = Some(pressed);
        }
        if !card.steps.is_empty() {
            ui.add_space(theme::SECTION_GAP);
            Self::steps(ui, &card.steps);
        }
        if let Some(fold) = &card.fold {
            ui.add_space(theme::SECTION_GAP);
            if let Some(pressed) = Self::fold(ui, card, fold, outs) {
                action = Some(pressed);
            }
        }
        if !card.plan.is_empty() {
            ui.add_space(theme::SECTION_GAP);
            Self::plan(ui, card, outs.folds);
        }
        if let Some(review) = &card.review {
            ui.add_space(theme::SECTION_GAP);
            if let Some(pressed) = Self::review(ui, card, review, outs) {
                action = Some(pressed);
            }
        }
        action
    }

    fn head(ui: &mut Ui, card: &Card) {
        let t = theme::tokens(ui.ctx());
        Sides::new().shrink_left().truncate().show(
            ui,
            |ui| {
                ui.add(selectable(
                    RichText::new(&card.title).font(theme::semibold(theme::TITLE)),
                ));
            },
            |ui| {
                let label = format!("#{} ↗", card.number);
                if card.url.is_empty() {
                    ui.add(selectable(RichText::new(label).color(t.blue)));
                } else {
                    controls::web_link(ui, &label, &card.url);
                }
            },
        );
        let byline = card.meta();
        if !byline.is_empty() {
            ui.add_space(theme::TIGHT_GAP);
            ui.add(selectable(RichText::new(byline).color(t.muted)));
        }
        ui.add_space(theme::TIGHT_GAP);
        Sides::new().shrink_left().truncate().show(
            ui,
            |ui| {
                let colour = card.tone().colour(t);
                if card.icon.as_deref() == Some("spinner") {
                    Spin::spinner(ui, theme::SPINNER_SMALL, colour);
                }
                ui.add(selectable(
                    RichText::new(&card.word)
                        .font(theme::semibold(theme::BODY))
                        .color(colour),
                ));
            },
            |ui| {
                if let Some(calls) = card.calls_words() {
                    ui.add(selectable(
                        RichText::new(calls)
                            .font(theme::semibold(theme::BODY))
                            .color(t.amber),
                    ));
                }
            },
        );
        if let Some(fact) = card.fact_words() {
            ui.add_space(theme::TIGHT_GAP);
            ui.add(selectable(RichText::new(fact).color(t.muted)));
        }
    }

    /// Horizontal step strip: Review, Fix, Push, Merge with state dot and fact.
    fn steps(ui: &mut Ui, steps: &[CardStep]) {
        let t = theme::tokens(ui.ctx());
        Frame::new()
            .fill(t.head)
            .stroke(Stroke::new(theme::KIT_STROKE, t.edge))
            .corner_radius(theme::corner())
            .inner_margin(Margin::symmetric(theme::COVER_PAD_X, theme::COVER_PAD_Y))
            .show(ui, |ui| {
                ui.columns(steps.len(), |cols| {
                    for (col, step) in cols.iter_mut().zip(steps) {
                        Self::step_cell(col, step);
                    }
                });
            });
    }

    fn step_cell(ui: &mut Ui, step: &CardStep) {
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
            controls::dot(ui, dot_colour, filled);
            ui.label(RichText::new(&step.name).font(theme::semibold(theme::BODY)));
        });
        if !step.fact.is_empty() {
            if step.url.is_empty() {
                ui.label(RichText::new(&step.fact).color(t.muted));
            } else {
                controls::web_link(ui, &step.fact, &step.url);
            }
        }
        if !step.doing.is_empty() {
            ui.label(RichText::new(&step.doing).color(t.faint));
        }
    }

    /// The Not ready fold: summary header, foldable rows with their bodies, clear-points line, heads-up lines,
    /// and optional checks fold.
    fn fold(ui: &mut Ui, card: &Card, fold: &CardFold, outs: &mut Outs) -> Option<CardAction> {
        let t = theme::tokens(ui.ctx());
        if fold.line.state == "ready" {
            ui.label(
                RichText::new("Ready to merge · all clear")
                    .font(theme::semibold(theme::BODY))
                    .color(t.green),
            );
            return Self::fold_tail(ui, card, fold, outs);
        }
        let (title, count) = match fold.line.state.as_str() {
            "review" => (
                "Ready for review",
                if fold.line.checks {
                    "waits for checks and a teammate's approval".to_string()
                } else {
                    "waits for a teammate's approval".to_string()
                },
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
        if !Self::fold_header(ui, outs.folds, &key, true, title, &count, "") {
            return None;
        }

        let mut action = None;
        for row in &fold.rows {
            action = Self::fold_row(ui, card, row, outs).or(action);
        }
        if !fold.green.is_empty() {
            ui.add_space(theme::ROW_GAP);
            ui.label(RichText::new(&fold.green).color(t.faint));
        }
        Self::fold_tail(ui, card, fold, outs).or(action)
    }

    /// Heads-up lines and optional checks fold, shown both when Ready to merge and inside an opened Not ready fold.
    fn fold_tail(ui: &mut Ui, card: &Card, fold: &CardFold, outs: &mut Outs) -> Option<CardAction> {
        let t = theme::tokens(ui.ctx());
        let mut action = None;
        for head in &fold.heads {
            if !head.is_empty() {
                ui.add_space(theme::TIGHT_GAP);
                ui.label(RichText::new(format!("Heads-up: {head}")).color(t.muted));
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
        x += theme::CARET + theme::ROW_GAP;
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
        if !owner_text.is_empty() {
            let galley = ui.painter().layout_no_wrap(
                owner_text.to_owned(),
                theme::regular(theme::BODY),
                owner_colour,
            );
            let ox = right - galley.size().x;
            ui.painter().galley(
                Pos2::new(ox, cy - galley.size().y / 2.0),
                galley,
                owner_colour,
            );
            right = ox - theme::WIDE_GAP;
        }

        let mut pressed = None;
        if let Some(offer) = OwnerOffer::of(card, &row.owner) {
            let width = ui
                .painter()
                .layout_no_wrap(
                    offer.words().to_owned(),
                    theme::regular(theme::BODY),
                    t.blue,
                )
                .size()
                .x;
            let cell = Rect::from_min_max(
                Pos2::new(right - width, rect.top()),
                Pos2::new(right, rect.bottom()),
            );
            pressed = ui
                .scope_builder(UiBuilder::new().max_rect(cell), |ui| offer.draw(ui))
                .inner;
            right = cell.left() - theme::WIDE_GAP;
        }

        let room = (right - x).max(theme::NO_GAP);
        let title = widgets::truncated(ui, &row.title, theme::regular(theme::BODY), t.text, room);
        ui.painter()
            .galley(Pos2::new(x, cy - title.size().y / 2.0), title, t.text);

        if row.body && is_open {
            pressed = FoldBody::show(ui, card, row, outs).or(pressed);
        }
        pressed
    }

    /// The Plan row: each acceptance criterion drawn with `InlineText::draw` for inline code pieces.
    fn plan(ui: &mut Ui, card: &Card, folds: &mut Folds) {
        let count = card.plan.len().to_string();
        let note = card.ticket.as_deref().unwrap_or("");
        let key = Folds::part(&card.key, parts::PLAN);
        if !Self::fold_header(ui, folds, &key, true, "Plan", &count, note) {
            return;
        }
        ui.add_space(theme::ROW_GAP);
        for item in &card.plan {
            criterion(ui, item);
            ui.add_space(theme::ROW_GAP);
        }
    }

    /// The Review row: while the review runs its bar, steps and presses (`Running`), else summary and criteria count
    /// behind its fold.
    fn review(
        ui: &mut Ui,
        card: &Card,
        review: &CardReview,
        outs: &mut Outs,
    ) -> Option<CardAction> {
        if review.running {
            return Running::show(ui, PrOf::of(card), &review.run, outs.asking, outs.watch);
        }
        let t = theme::tokens(ui.ctx());
        let key = Folds::part(&card.key, parts::REVIEW);
        if !Self::fold_header(ui, outs.folds, &key, false, "Review", &review.count, "") {
            return None;
        }
        ui.add_space(theme::ROW_GAP);
        if !review.summary.is_empty() {
            ui.label(RichText::new(&review.summary).color(t.text));
        }
        if let Some(criteria) = &review.criteria {
            for row in &criteria.rows {
                ui.add_space(theme::TIGHT_GAP);
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(&row.n)
                            .font(theme::semibold(theme::BODY))
                            .color(t.muted),
                    );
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
        None
    }

    /// A fold's header over what the window kept for `key`, else its `start`. A press is kept in `folds`, which draws at
    /// once. Whether the fold is open is returned.
    fn fold_header(
        ui: &mut Ui,
        folds: &mut Folds,
        key: &str,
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
