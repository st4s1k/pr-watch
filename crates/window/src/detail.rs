// The detail pane: the picked PR card's head, switch bar (Auto-fix, Auto-push), step strip, Not ready fold with the
// presses `prw` offers in its owner cells (Push, Mark it ready on GitHub) and opened item bodies, Plan row with inline
// code pieces, and Review row.
use crate::ask::Ask;
use crate::myprs::{parts, Card, CardFold, CardReview, CardStep, FoldRow, Piece, PlanCriterion};
use crate::offer::OwnerOffer;
use crate::prw::CardAction;
use crate::replies::Replies;
use crate::running::{PrOf, Running};
use crate::sessions::Watch;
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

        let mut action = None;

        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = theme::NO_GAP;
                Frame::new()
                    .inner_margin(Margin::symmetric(theme::DETAIL_PAD_X, theme::DETAIL_PAD_Y))
                    .show(ui, |ui| {
                        Self::head(ui, &card);
                        ui.add_space(theme::SECTION_GAP);
                        if let Some(pressed) = Self::bar(ui, &card) {
                            action = Some(pressed);
                        }
                        if !card.steps.is_empty() {
                            ui.add_space(theme::SECTION_GAP);
                            Self::steps(ui, &card.steps);
                        }
                        if let Some(fold) = &card.fold {
                            ui.add_space(theme::SECTION_GAP);
                            if let Some(pressed) = Self::fold(ui, &card, fold) {
                                action = Some(pressed);
                            }
                        }
                        if !card.plan.is_empty() {
                            ui.add_space(theme::SECTION_GAP);
                            if let Some(pressed) = Self::plan(ui, &card) {
                                action = Some(pressed);
                            }
                        }
                        if let Some(review) = &card.review {
                            ui.add_space(theme::SECTION_GAP);
                            let (asking, watch) = (&mut self.state.asking, &mut self.state.watch);
                            if let Some(pressed) = Self::review(ui, &card, review, asking, watch) {
                                action = Some(pressed);
                            }
                        }
                    });
            });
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

    /// Card bar: Auto-fix switch and Auto-push switch (disabled while Auto-fix is off).
    fn bar(ui: &mut Ui, card: &Card) -> Option<CardAction> {
        let t = theme::tokens(ui.ctx());
        let mut action = None;
        ui.horizontal_wrapped(|ui| {
            let mut auto_fix = card.auto_fix;
            let fix_label = ui.label(RichText::new("Auto-fix").color(t.muted));
            let fix_switch =
                widgets::switch(ui, &mut auto_fix, "Auto-fix").labelled_by(fix_label.id);
            if fix_switch.changed() {
                action = Some(CardAction::AutoFix {
                    key: card.key.clone(),
                    repo: card.repo.clone(),
                    number: card.number,
                    on: auto_fix,
                });
            }

            ui.add_space(theme::BAR_GAP);
            let push_colour = if card.auto_fix { t.muted } else { t.dim };
            ui.add_enabled_ui(card.auto_fix, |ui| {
                let mut auto_push = card.auto_push;
                let push_label = ui.label(RichText::new("Auto-push").color(push_colour));
                let push_switch =
                    widgets::switch(ui, &mut auto_push, "Auto-push").labelled_by(push_label.id);
                if push_switch.changed() {
                    action = Some(CardAction::AutoPush {
                        key: card.key.clone(),
                        repo: card.repo.clone(),
                        number: card.number,
                        on: auto_push,
                    });
                }
            });
        });
        action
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
    fn fold(ui: &mut Ui, card: &Card, fold: &CardFold) -> Option<CardAction> {
        let t = theme::tokens(ui.ctx());
        if fold.line.state == "ready" {
            ui.label(
                RichText::new("Ready to merge · all clear")
                    .font(theme::semibold(theme::BODY))
                    .color(t.green),
            );
            return Self::fold_tail(ui, card, fold);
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
        let (open, mut action) =
            Self::fold_header(ui, &card.key, parts::READY, title, &count, "", fold.open);
        if !open {
            return action;
        }

        for row in &fold.rows {
            action = Self::fold_row(ui, card, row).or(action);
        }
        if !fold.green.is_empty() {
            ui.add_space(theme::ROW_GAP);
            ui.label(RichText::new(&fold.green).color(t.faint));
        }
        Self::fold_tail(ui, card, fold).or(action)
    }

    /// Heads-up lines and optional checks fold, shown both when Ready to merge and inside an opened Not ready fold.
    fn fold_tail(ui: &mut Ui, card: &Card, fold: &CardFold) -> Option<CardAction> {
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
            let (soft_open, pressed) =
                Self::fold_header(ui, &card.key, parts::SOFT, &soft.summary, "", "", soft.open);
            action = pressed;
            if soft_open {
                for row in &soft.rows {
                    action = Self::fold_row(ui, card, row).or(action);
                }
            }
        }
        action
    }

    fn fold_row(ui: &mut Ui, card: &Card, row: &FoldRow) -> Option<CardAction> {
        let t = theme::tokens(ui.ctx());
        let mut is_open = row.open;
        let mut fold_press = None;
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
                fold_press = Some(Self::fold_press(&card.key, &row.part, is_open));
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

        let body = (row.body && is_open).then(|| Self::fold_body(ui, card, row));
        pressed.or(fold_press).or(body.flatten())
    }

    fn fold_body(ui: &mut Ui, card: &Card, row: &FoldRow) -> Option<CardAction> {
        let t = theme::tokens(ui.ctx());
        let opens = &row.opens;
        if opens.is_null() {
            return None;
        }
        ui.indent(("fold-body", &row.id), |ui| {
            let mut pressed = None;
            ui.add_space(theme::ROW_GAP);
            match opens["kind"].as_str().unwrap_or("") {
                "finding" | "settledfinding" => {
                    if let Some(problem) = opens["problem"].as_str().filter(|s| !s.is_empty()) {
                        ui.label(RichText::new(problem).color(t.text));
                    }
                    if let Some(how) = opens["how"].as_str().filter(|s| !s.is_empty()) {
                        ui.label(RichText::new(how).color(t.muted));
                    }
                    Replies::thread(ui, &opens["thread"]);
                    pressed = Self::settled_replies(ui, card, &opens["replies"]);
                    Self::place_line(ui, &opens["place"]);
                    if let Some(fix) = opens["fix"]["text"].as_str().filter(|s| !s.is_empty()) {
                        ui.add_space(theme::TIGHT_GAP);
                        ui.label(RichText::new(fix).color(t.muted));
                    }
                }
                "comment" => {
                    Self::comment_body(ui, opens);
                }
                "ended" => {
                    for part in opens["parts"].as_array().into_iter().flatten() {
                        Self::comment_body(ui, part);
                    }
                }
                "check" => Self::check_body(ui, opens),
                "conflict" | "behind" => Self::behind_body(ui, opens),
                "wait" => Self::wait_body(ui, opens),
                "change" => Self::change_body(ui, opens),
                "merge" => {
                    if let Some(text) = opens["line"]["text"].as_str().filter(|s| !s.is_empty()) {
                        ui.label(RichText::new(text).color(t.muted));
                    }
                }
                _ => {
                    if let Some(text) = opens["text"].as_str().filter(|s| !s.is_empty()) {
                        ui.label(RichText::new(text).color(t.muted));
                    }
                }
            }
            ui.add_space(theme::ROW_GAP);
            pressed
        })
        .inner
    }

    /// A settled finding's replies behind a fold `prw` keeps (`replies f1`): its words over the replies while it is open.
    fn settled_replies(
        ui: &mut Ui,
        card: &Card,
        replies: &serde_json::Value,
    ) -> Option<CardAction> {
        let part = replies["part"].as_str().filter(|part| !part.is_empty())?;
        let kept = replies["open"].as_bool().unwrap_or(false);
        let words = replies["summary"].as_str().unwrap_or("");
        let pressed = widgets::link(ui, words, false).clicked();
        if kept {
            Replies::thread(ui, &replies["thread"]);
        }
        pressed.then(|| Self::fold_press(&card.key, part, !kept))
    }

    fn check_body(ui: &mut Ui, opens: &serde_json::Value) {
        let t = theme::tokens(ui.ctx());
        let required = opens["required"].as_bool().unwrap_or(false);
        let accent = if required { t.red } else { t.amber };
        let name = opens["name"].as_str().unwrap_or("");
        let url = opens["url"].as_str().unwrap_or("");
        let mut suffix = String::from("failed");
        if required {
            suffix.push_str(" · required");
        }
        if let Some(at) = opens["at"].as_str().filter(|s| !s.is_empty()) {
            suffix.push_str(&format!(" · {at}"));
        }
        if opens["rerun"]["state"].as_str() == Some("running") {
            let started = opens["rerun"]["started"].as_str().unwrap_or("");
            suffix.push_str(&format!(" · re-running · started {started}"));
        }
        if !name.is_empty() {
            ui.horizontal_wrapped(|ui| {
                if url.is_empty() {
                    ui.label(
                        RichText::new(name)
                            .font(theme::semibold(theme::BODY))
                            .color(accent),
                    );
                } else {
                    controls::web_link(ui, name, url);
                }
                ui.label(RichText::new(suffix).color(accent));
            });
        }
        if let Some(ran_text) = opens["ran"]["text"].as_str().filter(|s| !s.is_empty()) {
            let colour = match opens["ran"]["tone"].as_str().unwrap_or("") {
                "red" => t.red,
                "amber" => t.amber,
                _ => t.muted,
            };
            ui.label(RichText::new(ran_text).color(colour));
        }
        if let Some(told_name) = opens["told"]["name"].as_str().filter(|s| !s.is_empty()) {
            let at = opens["told"]["at"].as_str().unwrap_or("");
            ui.label(
                RichText::new(format!(
                    "Check session {told_name} looked at {at} and told you"
                ))
                .color(t.muted),
            );
        }
        let found = &opens["found"];
        if found.is_object() {
            if let Some(verdict) = found["verdict"].as_str().filter(|s| !s.is_empty()) {
                ui.add_space(theme::TIGHT_GAP);
                ui.label(
                    RichText::new(verdict)
                        .font(theme::semibold(theme::BODY))
                        .color(t.text),
                );
            }
            if let Some(details) = found["details"].as_str().filter(|s| !s.is_empty()) {
                ui.label(RichText::new(details).color(t.muted));
            }
            if let Some(at) = found["at"].as_str().filter(|s| !s.is_empty()) {
                ui.label(RichText::new(format!("Investigated · {at}")).color(t.faint));
            }
        }
    }

    fn behind_body(ui: &mut Ui, opens: &serde_json::Value) {
        let t = theme::tokens(ui.ctx());
        let quiet = opens["quiet"].as_bool().unwrap_or(false);
        let what = opens["what"].as_str().unwrap_or("");
        let tail = opens["tail"].as_str().unwrap_or("");
        let line_colour = if quiet { t.muted } else { t.red };
        let stale_url = opens["stale"]["url"].as_str().unwrap_or("");
        if !what.is_empty() || !tail.is_empty() {
            if stale_url.is_empty() {
                ui.label(RichText::new(format!("{what}{tail}")).color(line_colour));
            } else {
                ui.horizontal_wrapped(|ui| {
                    controls::web_link(ui, what, stale_url);
                    if !tail.is_empty() {
                        ui.label(RichText::new(tail).color(line_colour));
                    }
                });
            }
        }
        if opens["solve"]["state"].as_str() == Some("on") {
            let who = opens["solve"]["who"].as_str().unwrap_or("");
            let at = opens["solve"]["at"].as_str().unwrap_or("");
            ui.label(RichText::new(format!("{who} is on it · {at}")).color(t.blue));
        }
        if opens["now"]["state"].as_str() == Some("running") {
            ui.label(RichText::new("Rebasing…").color(t.blue));
        }
        let note = &opens["note"];
        if note.is_object() {
            let text = note["text"].as_str().unwrap_or("");
            if note["kind"].as_str() == Some("skipped") {
                let at = note["at"].as_str().unwrap_or("");
                ui.label(RichText::new(format!("Not rebased: {text} ({at})")).color(t.muted));
                if let Some(detail) = note["detail"].as_str().filter(|s| !s.is_empty()) {
                    ui.label(RichText::new(detail).color(t.faint));
                }
            } else if !text.is_empty() {
                ui.label(RichText::new(text).color(t.muted));
            }
        }
        if let Some(text) = opens["suggested"]["text"]
            .as_str()
            .filter(|s| !s.is_empty())
        {
            let at = opens["suggested"]["at"].as_str().unwrap_or("");
            ui.add_space(theme::TIGHT_GAP);
            ui.label(
                RichText::new(format!("Suggested resolution · {at} · the choice is yours"))
                    .color(t.muted),
            );
            ui.label(RichText::new(text).color(t.text));
        }
        if let Some(commits) = opens["commits"].as_str().filter(|s| !s.is_empty()) {
            ui.label(RichText::new(commits).color(t.muted));
        }
    }

    fn wait_body(ui: &mut Ui, opens: &serde_json::Value) {
        let t = theme::tokens(ui.ctx());
        if let Some(pr) = opens["after"]["pr"].as_str().filter(|s| !s.is_empty()) {
            ui.label(RichText::new(format!("{pr} closed unmerged")).color(t.text));
        }
        let mark = &opens["mark"];
        if mark.is_object() {
            let yours = mark["yours"].as_bool().unwrap_or(false);
            let who = mark["who"].as_str().unwrap_or("");
            let what = mark["what"].as_str().unwrap_or("");
            let by = mark["by"].as_str().unwrap_or("");
            let link_url = mark["link"]["url"].as_str().unwrap_or("");
            let link_name = mark["link"]["name"].as_str().unwrap_or("link");
            ui.horizontal_wrapped(|ui| {
                if !yours && (!who.is_empty() || !what.is_empty()) {
                    ui.label(RichText::new(format!("{who}: {what}")).color(t.text));
                }
                if !link_url.is_empty() {
                    controls::web_link(ui, &format!("{link_name} ↗"), link_url);
                }
                if !by.is_empty() {
                    ui.label(RichText::new(by).color(t.muted));
                }
            });
        }
    }

    fn change_body(ui: &mut Ui, opens: &serde_json::Value) {
        let t = theme::tokens(ui.ctx());
        if let Some(said) = opens["said"].as_str().filter(|s| !s.is_empty()) {
            ui.label(RichText::new(said).color(t.text));
        }
        let files: Vec<&str> = opens["files"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|f| f["name"].as_str())
            .filter(|s| !s.is_empty())
            .collect();
        if !files.is_empty() {
            let noun = if files.len() == 1 { "file" } else { "files" };
            ui.label(
                RichText::new(format!(
                    "conflicts in {} {noun}: {}",
                    files.len(),
                    files.join(", ")
                ))
                .color(t.muted),
            );
        }
        if let Some(cmd) = opens["command"]["text"].as_str().filter(|s| !s.is_empty()) {
            InlineText::draw(ui, &[UiPiece::Code(cmd.to_owned())], t.text);
        }
        let by = opens["by"].as_str().unwrap_or("");
        let at = opens["at"].as_str().unwrap_or("");
        if !by.is_empty() || !at.is_empty() {
            let mut meta = format!("handed by {by}, {at}");
            if let Some(why) = opens["why"]["text"].as_str().filter(|s| !s.is_empty()) {
                meta.push_str(&format!(" · {why}"));
            }
            if let Some(did) = opens["done"]["did"].as_str().filter(|s| !s.is_empty()) {
                meta.push_str(&format!(" · done: {did}"));
                if opens["done"]["pushed"].as_bool().unwrap_or(false) {
                    meta.push_str(" · pushed");
                }
            }
            ui.label(RichText::new(meta).color(t.faint));
        }
    }

    fn comment_body(ui: &mut Ui, opens: &serde_json::Value) {
        Replies::line(ui, &opens["first"]);
        Replies::thread(ui, &opens["thread"]);
        Self::place_line(ui, &opens["place"]);
    }

    fn place_line(ui: &mut Ui, place: &serde_json::Value) {
        let t = theme::tokens(ui.ctx());
        let text = place["text"].as_str().unwrap_or("");
        if text.is_empty() {
            return;
        }
        let url = place["url"].as_str().unwrap_or("");
        if url.is_empty() {
            ui.label(RichText::new(text).color(t.muted));
        } else {
            controls::web_link(ui, text, url);
        }
    }

    /// The Plan row: each acceptance criterion drawn with `InlineText::draw` for inline code pieces.
    fn plan(ui: &mut Ui, card: &Card) -> Option<CardAction> {
        let count = card.plan.len().to_string();
        let note = card.ticket.as_deref().unwrap_or("");
        let (open, action) = Self::fold_header(
            ui,
            &card.key,
            parts::PLAN,
            "Plan",
            &count,
            note,
            card.plan_open,
        );
        if !open {
            return action;
        }
        ui.add_space(theme::ROW_GAP);
        for item in &card.plan {
            criterion(ui, item);
            ui.add_space(theme::ROW_GAP);
        }
        action
    }

    /// The Review row: while the review runs its bar, steps and presses (`Running`), else summary and criteria count
    /// behind its fold.
    fn review(
        ui: &mut Ui,
        card: &Card,
        review: &CardReview,
        asking: &mut Option<Ask>,
        watch: &mut Option<Watch>,
    ) -> Option<CardAction> {
        if review.running {
            return Running::show(ui, PrOf::of(card), &review.run, asking, watch);
        }
        let t = theme::tokens(ui.ctx());
        let (open, action) = Self::fold_header(
            ui,
            &card.key,
            parts::REVIEW,
            "Review",
            &review.count,
            "",
            review.open,
        );
        if !open {
            return action;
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
        action
    }

    /// A fold's header over the state `prw` kept. A press gives the state it leaves the fold
    /// in, which draws at once, and the card's `Fold` press for `part`.
    fn fold_header(
        ui: &mut Ui,
        key: &str,
        part: &str,
        title: &str,
        count: &str,
        note: &str,
        kept: bool,
    ) -> (bool, Option<CardAction>) {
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
        (
            open,
            (open != kept).then(|| Self::fold_press(key, part, open)),
        )
    }

    fn fold_press(key: &str, part: &str, open: bool) -> CardAction {
        CardAction::Fold {
            key: key.into(),
            part: part.into(),
            open,
        }
    }
}
