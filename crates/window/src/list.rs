// The My PRs pane: one header line ("My PRs N", the state counts, "private reviews", and the Refresh button), an
// optional offline or failed-read cover over the list only, and one dense row per card from `/api/my-prs`.
use crate::cardouts::Outs;
use crate::detail::Detail;
use crate::folds::Folds;
use crate::merged::Which;
use crate::mergedview::{MergedGo, MergedView};
use crate::myprs::{Band, Card, Group, MyPrs, Sub};
use crate::panehead::PaneHead;
use crate::prw::CardAction;
use crate::state::State;
use eframe::egui::{
    self, containers::Sides, text::LayoutJob, Frame, Margin, Pos2, Rect, RichText, ScrollArea,
    Sense, Stroke, TextFormat, Ui, WidgetInfo,
};
use prw_ui::controls;
use prw_ui::icons::Icon;
use prw_ui::parts;
use prw_ui::spin::Spin;
use prw_ui::theme::{self, board::Tone as BoardTone, Palette};
use prw_ui::widgets::{self, FoldNote};
use std::collections::HashSet;

/// An action requested by a button in the My PRs pane, handled by `App`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ListAction {
    Refresh,
    CheckNow,
    /// A press on the Merged list under the cards.
    Merged(MergedGo),
    /// A press in the body of a card opened under its row.
    Card(CardAction),
}

/// What the cards of the list share while they are drawn: which are opened and picked, what an opened card can ask of the
/// window (`Outs`), and the press made in one's body.
struct Shown<'a> {
    opened: &'a mut HashSet<String>,
    selected: &'a mut Option<String>,
    outs: Outs<'a>,
    pressed: Option<CardAction>,
}

/// The My PRs list pane, over the window's state.
pub struct List<'a> {
    pub state: &'a mut State,
}

impl List<'_> {
    pub fn ui(&mut self, ui: &mut Ui) -> Option<ListAction> {
        let mut action = None;
        ui.spacing_mut().item_spacing.y = theme::NO_GAP;

        if self.header(ui) {
            action = Some(ListAction::Refresh);
        }

        self.rebase_all(ui);

        if let Some(why) = self.state.read_failed.as_deref() {
            if Self::cover_bar(ui, "PR Watch's state is unknown", why, true, false) {
                action = Some(ListAction::Refresh);
            }
        } else if let Some(cover) = self
            .state
            .my_prs
            .as_ref()
            .and_then(|data| data.cover.as_ref())
        {
            if Self::cover_bar(ui, &cover.line, &cover.sub, cover.retry, cover.spin) {
                action = Some(ListAction::CheckNow);
            }
        }

        let State {
            my_prs,
            read_failed,
            opened,
            selected,
            folds,
            asking,
            watch,
            show,
            did_wanted,
            rebase_wanted,
            wait_form,
            merged,
            ..
        } = &mut *self.state;
        let mut shown = Shown {
            opened,
            selected,
            outs: Outs {
                folds,
                asking,
                watch,
                show,
                did_wanted,
                rebase: rebase_wanted,
                wait: wait_form,
            },
            pressed: None,
        };

        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = theme::NO_GAP;
                let yours = merged
                    .answer
                    .as_ref()
                    .and_then(|answer| answer.list(Which::Mine));
                let go = ui
                    .scope(|ui| {
                        Self::cards(ui, my_prs, read_failed, &mut shown);
                        yours.and_then(|list| {
                            MergedView {
                                which: Which::Mine,
                                list,
                                state: merged,
                                folds: shown.outs.folds,
                            }
                            .ui(ui)
                        })
                    })
                    .inner;
                if let Some(go) = go {
                    action = Some(ListAction::Merged(go));
                }
            });

        if let Some(pressed) = shown.pressed {
            action = Some(ListAction::Card(pressed));
        }
        action
    }

    /// Rebase all behind (N): two or more of your PRs are behind main and no rebase runs on them. It asks first, in the
    /// window's question, what it would push.
    fn rebase_all(&mut self, ui: &mut Ui) {
        let keys = match self.state.my_prs.as_ref() {
            Some(data) if data.band.rebase_all.len() > 1 => data.band.rebase_all.clone(),
            _ => return,
        };
        ui.horizontal(|ui| {
            ui.add_space(theme::PAD);
            let words = format!("Rebase all behind ({})", keys.len());
            let tip = "Rebase each of your PRs behind main on it and push them, one after another (asks first)";
            let response = widgets::link(ui, &words, false).on_hover_text(tip);
            response.widget_info(|| {
                WidgetInfo::labeled(egui::Role::Button, true, "Rebase all behind")
            });
            if response.clicked() {
                self.state.rebase_wanted = Some(keys);
            }
        });
    }

    /// The band's cards, or the words that say why there are none.
    fn cards(ui: &mut Ui, my_prs: &Option<MyPrs>, read_failed: &Option<String>, shown: &mut Shown) {
        match my_prs.as_ref() {
            Some(data) if data.band.cards.is_empty() => {
                if data.cover.is_none() && read_failed.is_none() {
                    Self::empty(ui, "No open PRs of yours in the watched repos");
                }
            }
            Some(data) => {
                Self::band(ui, &data.band, shown);
            }
            None if read_failed.is_none() => {
                Self::empty(ui, "Reading My PRs…");
            }
            None => {}
        }
    }

    /// One head line: "My PRs N", the counts, " · private reviews", and the Refresh My PRs icon button at the right.
    fn header(&self, ui: &mut Ui) -> bool {
        let t = theme::tokens(ui.ctx());
        PaneHead {
            title: Self::header_job(t, self.state.my_prs.as_ref()),
            refresh: "Refresh My PRs",
            reading: false,
        }
        .show(ui)
    }

    fn header_job(t: &Palette, data: Option<&MyPrs>) -> LayoutJob {
        let mut job = LayoutJob::default();
        job.append(
            "My PRs",
            0.0,
            TextFormat::simple(theme::semibold(theme::BODY), t.text),
        );
        if let Some(data) = data {
            if data.band.count > 0 {
                job.append(
                    &format!(" {}", data.band.count),
                    0.0,
                    TextFormat::simple(theme::regular(theme::BODY), t.muted),
                );
            }
            for count in &data.band.counts {
                job.append(
                    " · ",
                    0.0,
                    TextFormat::simple(theme::regular(theme::BODY), t.faint),
                );
                let (font, colour) = if count.strong {
                    (theme::semibold(theme::BODY), t.text)
                } else {
                    (theme::regular(theme::BODY), t.muted)
                };
                job.append(
                    &format!("{} {}", count.count, count.word),
                    0.0,
                    TextFormat::simple(font, colour),
                );
            }
        }
        job.append(
            " · private reviews",
            0.0,
            TextFormat::simple(theme::regular(theme::BODY), t.faint),
        );
        job.wrap.max_rows = 1;
        job
    }

    /// The offline or failed-read cover over the list only: red callout + optional Retry button or spinner.
    pub(crate) fn cover_bar(ui: &mut Ui, line: &str, sub: &str, retry: bool, spin: bool) -> bool {
        let t = theme::tokens(ui.ctx());
        let mut retried = false;
        Frame::new()
            .fill(t.red_wash)
            .stroke(Stroke::new(theme::KIT_STROKE, t.red_edge))
            .inner_margin(Margin::symmetric(theme::COVER_PAD_X, theme::COVER_PAD_Y))
            .show(ui, |ui| {
                Sides::new().shrink_left().show(
                    ui,
                    |ui| {
                        parts::callout(
                            ui,
                            BoardTone::Bad,
                            Icon::Warning.image(theme::ICON).tint(t.red),
                            line,
                            sub,
                        );
                    },
                    |ui| {
                        if spin {
                            Spin::spinner(ui, theme::SPINNER_SMALL, t.red);
                        }
                        if retry
                            && controls::plain_button(
                                ui,
                                Icon::Refresh.image(theme::ICON),
                                "Retry",
                                controls::Kind::Plain,
                            )
                            .clicked()
                        {
                            retried = true;
                        }
                    },
                );
            });
        retried
    }

    fn empty(ui: &mut Ui, words: &str) {
        let t = theme::tokens(ui.ctx());
        Frame::new()
            .inner_margin(Margin::symmetric(theme::COVER_PAD_X, theme::COVER_PAD_Y))
            .show(ui, |ui| {
                ui.label(RichText::new(words).color(t.muted));
            });
    }

    /// The band's cards: under the title lines `prw` groups them by, or one plain list when it names no group (Jira
    /// signed out, or an older `prw serve`). A press on a title line is kept in `folds`.
    fn band(ui: &mut Ui, band: &Band, shown: &mut Shown) {
        if band.groups.is_empty() {
            for card in &band.cards {
                Self::card(ui, card, shown);
            }
            return;
        }
        for group in &band.groups {
            Self::group(ui, band, group, shown);
        }
    }

    /// One group: a plain card, or a title line that folds its cards (a story's own, then each subtask's line and cards).
    fn group(ui: &mut Ui, band: &Band, group: &Group, shown: &mut Shown) {
        if !group.fold {
            Self::rows(ui, band, &group.cards, shown);
            return;
        }
        let key = Folds::group(&group.key);
        let kept = shown.outs.folds.open(&key, true);
        let mut open = kept;
        let note = FoldNote {
            lead: &group.owner,
            warm: group.needs,
            rest: &group.say,
        };
        let words = format!("{} ↗", group.key);
        let link = (!group.url.is_empty()).then_some((words.as_str(), group.url.as_str()));
        widgets::fold_header(ui, &group.title, &group.count, note, link, &mut open);
        if open {
            Self::rows(ui, band, &group.cards, shown);
            for sub in &group.subs {
                Self::sub_line(ui, sub);
                Self::rows(ui, band, &sub.cards, shown);
            }
        }
        if open != kept {
            shown.outs.folds.keep(&key, open);
        }
    }

    fn rows(ui: &mut Ui, band: &Band, keys: &[String], shown: &mut Shown) {
        for card in keys.iter().filter_map(|key| band.card(key)) {
            Self::card(ui, card, shown);
        }
    }

    /// A card's row, and under it its body when the card is opened.
    fn card(ui: &mut Ui, card: &Card, shown: &mut Shown) {
        Self::row(ui, card, shown.opened, shown.selected);
        if !shown.opened.contains(&card.key) {
            return;
        }
        Frame::new()
            .inner_margin(Margin::symmetric(theme::DETAIL_PAD_X, theme::DETAIL_PAD_Y))
            .show(ui, |ui| {
                ui.push_id(("opened-card", &card.key), |ui| {
                    if let Some(pressed) = Detail::body(ui, card, &mut shown.outs) {
                        shown.pressed = Some(pressed);
                    }
                });
            });
    }

    /// A story's subtask line, "API-8 ↗ · Settle its bets", over its cards.
    fn sub_line(ui: &mut Ui, sub: &Sub) {
        let t = theme::tokens(ui.ctx());
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), theme::ROW), Sense::hover());
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(theme::KIT_STROKE, t.hair),
        );
        let inside = Rect::from_min_max(
            Pos2::new(
                rect.left() + theme::PAD + theme::CARET + theme::TIGHT_GAP,
                rect.top(),
            ),
            rect.max,
        );
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(inside)
                .id_salt(("sub-line", &sub.key))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        child.spacing_mut().item_spacing.x = theme::NO_GAP;
        let link = format!("{} ↗", sub.key);
        if sub.url.is_empty() {
            child.label(RichText::new(link).color(t.blue));
        } else {
            controls::web_link(&mut child, &link, &sub.url);
        }
        if !sub.title.is_empty() {
            child.label(RichText::new(format!(" · {}", sub.title)).color(t.muted));
        }
    }

    fn row(ui: &mut Ui, card: &Card, opened: &mut HashSet<String>, selected: &mut Option<String>) {
        let t = theme::tokens(ui.ctx());
        let is_open = opened.contains(&card.key);
        let is_selected = selected.as_deref() == Some(card.key.as_str());
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), theme::ROW), Sense::click());
        response.widget_info(|| {
            WidgetInfo::selected(egui::Role::Button, true, is_open, card.title.as_str())
        });
        if response.clicked() {
            if !opened.remove(&card.key) {
                opened.insert(card.key.clone());
            }
            *selected = Some(card.key.clone());
        }
        let bg_slot = ui.painter().add(egui::Shape::Noop);
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(theme::KIT_STROKE, t.hair),
        );

        let cy = rect.center().y;
        widgets::caret(
            ui,
            Pos2::new(rect.left() + theme::PAD + theme::CARET / 2.0, cy),
            is_open,
        );
        let mark_x = rect.left() + theme::PAD + theme::CARET + theme::PAD;
        widgets::mark(ui, Pos2::new(mark_x, cy), card.mark());

        // Right side first: optional "needs your call · N" in amber, then the state word (with optional spinner).
        let mut right = rect.right() - theme::PAD;
        let left = mark_x + theme::CARET;
        if let Some(calls) = card.calls_words() {
            let galley = ui
                .painter()
                .layout_no_wrap(calls, theme::semibold(theme::BODY), t.amber);
            let x = right - galley.size().x;
            ui.painter()
                .galley(Pos2::new(x, cy - galley.size().y / 2.0), galley, t.amber);
            right = x - theme::WIDE_GAP;
        }

        let state_font = theme::semibold(theme::BODY);
        let state_colour = card.tone().colour(t);
        let has_spinner = card.icon.as_deref() == Some("spinner");
        let spin_w = if has_spinner {
            theme::SPINNER_SMALL + theme::SMALL_GAP
        } else {
            0.0
        };
        let natural_state = ui
            .painter()
            .layout_no_wrap(card.word.clone(), state_font.clone(), state_colour)
            .size()
            .x;
        let max_state = ((right - left) * 0.42 - spin_w).max(0.0);
        let state_w = natural_state.min(max_state);
        let state_galley = widgets::truncated(ui, &card.word, state_font, state_colour, state_w);
        let state_x = right - state_galley.size().x;
        ui.painter().galley(
            Pos2::new(state_x, cy - state_galley.size().y / 2.0),
            state_galley,
            state_colour,
        );
        if has_spinner {
            let spin_center =
                Pos2::new(state_x - theme::SMALL_GAP - theme::SPINNER_SMALL / 2.0, cy);
            let spin_rect =
                Rect::from_center_size(spin_center, egui::Vec2::splat(theme::SPINNER_SMALL));
            Spin::paint(ui, spin_rect, state_colour);
        }

        let room = (state_x - spin_w - theme::WIDE_GAP - left).max(0.0);
        let (truncated, link_hovered) = Self::title_and_meta(ui, card, left, cy, room);
        if is_selected {
            ui.painter()
                .set(bg_slot, egui::Shape::rect_filled(rect, 0.0, t.selected));
        } else if response.hovered() || link_hovered {
            ui.painter()
                .set(bg_slot, egui::Shape::rect_filled(rect, 0.0, t.hover));
        }

        let fact = card.fact_words();
        let tip = card.tip.as_deref().filter(|s| !s.is_empty());
        if truncated || natural_state > state_w {
            let mut parts = vec![card.title.clone(), format!("#{}", card.number)];
            let meta = card.meta();
            if !meta.is_empty() {
                parts.push(meta);
            }
            parts.push(card.word.clone());
            if let Some(f) = fact {
                parts.push(f);
            }
            response.on_hover_text(parts.join(" · "));
        } else if let Some(f) = fact {
            response.on_hover_text(f);
        } else if let Some(tip) = tip {
            response.on_hover_text(tip);
        }
    }

    /// The title, "#N ↗" link, then "repo · N lines · draft · age". Truncates meta first, then title.
    fn title_and_meta(ui: &mut Ui, card: &Card, left: f32, cy: f32, room: f32) -> (bool, bool) {
        let t = theme::tokens(ui.ctx());
        let num_text = format!("#{} ↗", card.number);
        let num_galley =
            ui.painter()
                .layout_no_wrap(num_text.clone(), theme::regular(theme::BODY), t.blue);
        let num_w = num_galley.size().x + theme::SMALL_GAP;
        let title_font = theme::semibold(theme::BODY);
        let title_natural = ui
            .painter()
            .layout_no_wrap(card.title.clone(), title_font.clone(), t.text)
            .size()
            .x;
        let title_room = (room - num_w).max(0.0);
        let title = widgets::truncated(
            ui,
            &card.title,
            title_font,
            t.text,
            title_natural.min(title_room),
        );
        let mut x = left;
        ui.painter().galley(
            Pos2::new(x, cy - title.size().y / 2.0),
            title.clone(),
            t.text,
        );
        x += title.size().x + theme::SMALL_GAP;
        let mut link_hovered = false;
        if x + num_galley.size().x <= left + room {
            let num_pos = Pos2::new(x, cy - num_galley.size().y / 2.0);
            if card.url.is_empty() {
                ui.painter().galley(num_pos, num_galley.clone(), t.blue);
            } else {
                let num_rect = Rect::from_min_size(num_pos, num_galley.size());
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(num_rect)
                        .id_salt(("pr-link", &card.key)),
                );
                child.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                controls::web_link(&mut child, &num_text, &card.url);
                link_hovered = child.ui_contains_pointer();
            }
            x += num_galley.size().x;
        }
        let meta_room = left + room - x - theme::PAD;
        let mut cut = title.size().x < title_natural;
        if meta_room > theme::HEAD_ROW {
            let meta = Self::meta_job(t, card, meta_room);
            let galley = ui.painter().layout_job(meta);
            cut |= galley.rows.first().is_some_and(|r| r.ends_with_newline)
                || galley.size().x > meta_room;
            ui.painter().galley(
                Pos2::new(x + theme::PAD, cy - galley.size().y / 2.0),
                galley,
                t.muted,
            );
        } else {
            cut = true;
        }
        (cut, link_hovered)
    }

    /// "api · 142 lines · draft · 1 h": the repo semibold, the rest muted.
    fn meta_job(t: &Palette, card: &Card, width: f32) -> LayoutJob {
        let mut job = LayoutJob::default();
        if !card.repo.is_empty() {
            job.append(
                &card.repo,
                0.0,
                TextFormat::simple(theme::semibold(theme::BODY), t.text),
            );
        }
        let mut rest = Vec::new();
        if let Some(lines) = card.lines {
            rest.push(format!("{lines} lines"));
        }
        if card.draft {
            rest.push("draft".to_string());
        }
        if let Some(age) = card.age.as_deref().filter(|a| !a.is_empty()) {
            rest.push(age.to_string());
        }
        if !rest.is_empty() {
            let prefix = if card.repo.is_empty() { "" } else { " · " };
            job.append(
                &format!("{prefix}{}", rest.join(" · ")),
                0.0,
                TextFormat::simple(theme::regular(theme::BODY), t.muted),
            );
        }
        job.wrap.max_width = width;
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        job
    }
}
