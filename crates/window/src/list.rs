use crate::chatstate::ChatUse;
use crate::clickedpr::ClickedPr;
use crate::folds::Folds;
use crate::historyview::HistoryView;
use crate::inplace::InPlace;
use crate::longlist::LongList;
use crate::merged::Which;
use crate::mergedview::{MergedGo, MergedView};
use crate::myprs::{Band, Card, CardUi, Group, MyPrs, Sub};
use crate::panehead::PaneHead;
use crate::pending::{Control, Pending};
use crate::prlines::{PrLine, PrLines};
use crate::rowactions::{allocate_detail, paint_detail, Show};
use crate::rowlines::{RowLines, RowStand};
use crate::rowtext::{RowLink, RowSpot};
use crate::state::State;
use eframe::egui::{
    self, containers::Sides, text::LayoutJob, Frame, Margin, Pos2, Rect, RichText, Sense, Stroke,
    TextFormat, Ui, WidgetInfo,
};
use prw_ui::chatbutton::ChatButton;
use prw_ui::controls;
use prw_ui::icons::Icon;
use prw_ui::parts;
use prw_ui::spin::Spin;
use prw_ui::theme::{self, Palette, Tone};
use prw_ui::widgets::{self, FoldNote, IconSlot};

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ListAction {
    Refresh,
    CheckNow,
    Merged(MergedGo),
    HistoryOpened,
}

pub struct List<'a> {
    pub state: &'a mut State,
}

struct Picks<'a> {
    selected: &'a mut Option<String>,
    clicked: &'a mut Option<ClickedPr>,
    show: &'a mut Option<Show>,
    repo_filter: Option<&'a str>,
}

impl Picks<'_> {
    fn pick(&mut self, key: &str) {
        *self.selected = Some(key.to_string());
        *self.clicked = None;
    }

    fn allocate_chat<'a>(ui: &mut Ui, cell: Rect, about: &'a str) -> (ChatButton<'a>, IconSlot) {
        let button = ChatButton {
            about,
            words: false,
            unread: false,
        };
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(cell)
                .id_salt(("chat-cell", about)),
        );
        let slot = button.allocate_bare(&mut child);
        (button, slot)
    }

    fn paint_chat(
        &mut self,
        ui: &mut Ui,
        cell: Rect,
        button: &ChatButton<'_>,
        slot: IconSlot,
        shown: bool,
        using: impl FnOnce() -> ChatUse,
    ) {
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(cell)
                .id_salt(("chat-paint", button.about)),
        );
        if button.paint_bare(&mut child, slot, shown).clicked() {
            *self.show = Some(Show::Chat(using()));
        }
    }

    fn allocate_detail(ui: &mut Ui, cell: Rect, key: &str) -> IconSlot {
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(cell)
                .id_salt(("detail-cell", key)),
        );
        allocate_detail(&mut child, key)
    }

    fn paint_detail(&mut self, ui: &mut Ui, cell: Rect, slot: IconSlot, key: &str, shown: bool) {
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(cell)
                .id_salt(("detail-paint", key)),
        );
        if paint_detail(&mut child, slot, key, shown).clicked() {
            self.pick(key);
            *self.show = Some(Show::Detail);
        }
    }

    fn cell(right: f32, cy: f32) -> Rect {
        Rect::from_center_size(
            Pos2::new(right - theme::ICON_BUTTON.x / 2.0, cy),
            theme::ICON_BUTTON,
        )
    }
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
            repo_filter,
            selected,
            clicked,
            folds,
            merged,
            history,
            pending,
            show,
            ..
        } = &mut *self.state;
        let mut picks = Picks {
            selected,
            clicked,
            show,
            repo_filter: repo_filter.as_deref(),
        };

        LongList::area().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = theme::NO_GAP;
            let yours = merged.answer().and_then(|answer| answer.list(Which::Mine));
            let (go, opened_history) = ui
                .scope(|ui| {
                    Self::cards(
                        ui,
                        my_prs.as_ref(),
                        read_failed.as_deref(),
                        &mut picks,
                        folds,
                        pending,
                    );
                    let go = yours.and_then(|list| {
                        MergedView {
                            which: Which::Mine,
                            list,
                            state: merged,
                            folds,
                            indent: theme::HEAD_TEXT,
                        }
                        .ui(ui)
                    });
                    let opened = my_prs.is_some()
                        && HistoryView {
                            answer: history.answer(),
                            failed: history.failed(),
                            reading: history.is_reading(),
                            folds,
                        }
                        .ui(ui);
                    (go, opened)
                })
                .inner;
            if let Some(go) = go {
                action = Some(ListAction::Merged(go));
            } else if opened_history && action.is_none() {
                action = Some(ListAction::HistoryOpened);
            }
        });

        action
    }

    fn rebase_all(&mut self, ui: &mut Ui) {
        let State {
            my_prs,
            pending,
            rebase,
            rebase_wanted,
            ..
        } = &mut *self.state;
        let Some(data) = my_prs.as_ref() else {
            return;
        };
        let all = &data.band.rebase_all;
        let free = |key: &&String| pending.intent(&Control::Rebase, key).is_none();
        let rebasing = all
            .iter()
            .find_map(|key| InPlace::at(pending, Control::Rebase, key.as_str()).words());
        let waits = all.iter().any(|key| pending.waits(&Control::Rebase, key));
        let reason = all
            .iter()
            .find_map(|key| pending.reason(&Control::Rebase, key));
        let behind = all.iter().filter(free).count();
        let reading = rebase.is_reading();
        if behind < 2 && rebasing.is_none() && reason.is_none() {
            return;
        }
        let inset = f32::from(theme::PANE_PAD);
        ui.horizontal(|ui| {
            ui.add_space(inset);
            if let Some(words) = rebasing {
                let t = theme::tokens(ui.ctx());
                widgets::pending(ui, waits, |ui| {
                    ui.label(RichText::new(words).color(t.blue))
                });
            }
            if behind >= 2 {
                let words = if reading {
                    "Reading GitHub\u{2026}".to_string()
                } else {
                    format!("Rebase all behind ({behind})")
                };
                let tip = "Rebase each of your PRs behind main on it and push them, one after another (asks first)";
                let response = widgets::tooltip(
                    ui.add_enabled_ui(!reading, |ui| widgets::link(ui, &words, false))
                        .inner,
                    tip,
                );
                response.widget_info(|| {
                    WidgetInfo::labeled(egui::Role::Button, !reading, "Rebase all behind")
                });
                if response.clicked() {
                    *rebase_wanted = Some(all.iter().filter(free).cloned().collect());
                }
            }
        });
        if let Some(why) = reason {
            ui.horizontal(|ui| {
                ui.add_space(inset);
                widgets::refused(ui, why);
            });
        }
    }

    fn cards(
        ui: &mut Ui,
        my_prs: Option<&MyPrs>,
        read_failed: Option<&str>,
        picks: &mut Picks,
        folds: &mut Folds,
        pending: &Pending,
    ) {
        match my_prs {
            Some(data) if data.band.cards.is_empty() => {
                if data.cover.is_none() && read_failed.is_none() {
                    PaneHead::line(
                        ui,
                        "No open PRs of yours in the watched repos.",
                        theme::tokens(ui.ctx()).muted,
                    );
                }
            }
            Some(data) => {
                Self::band(ui, &data.band, picks, folds, pending);
            }
            None if read_failed.is_none() => {
                PaneHead::line(ui, "Reading My PRs…", theme::tokens(ui.ctx()).muted);
            }
            None => {}
        }
    }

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

    pub(crate) fn cover_bar(ui: &mut Ui, line: &str, sub: &str, retry: bool, spin: bool) -> bool {
        let t = theme::tokens(ui.ctx());
        let mut retried = false;
        Frame::new()
            .fill(t.red_wash)
            .stroke(Stroke::new(theme::KIT_STROKE, t.red_edge))
            .inner_margin(Margin::symmetric(theme::PANE_PAD, theme::PAD_MARGIN))
            .show(ui, |ui| {
                Sides::new().shrink_left().show(
                    ui,
                    |ui| {
                        parts::callout(
                            ui,
                            Tone::Red,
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

    fn band(ui: &mut Ui, band: &Band, picks: &mut Picks, folds: &mut Folds, pending: &Pending) {
        let lines = PrLines::of(band, picks.repo_filter, folds);
        let origin = ui.cursor().min;
        LongList::new("my_prs", "My PRs", "PR")
            .says(lines.pr_count())
            .known(&|at| lines.line(at).height())
            .show(
                ui,
                lines.count(),
                |at| lines.key(at),
                |ui, at| match lines.line(at) {
                    PrLine::Story { group, open } => Self::story(ui, group, open, picks, folds),
                    PrLine::Subtask { sub, open, .. } => {
                        Self::sub_line(ui, sub, open, picks, folds);
                    }
                    PrLine::Pr { card, level } => Self::row(ui, card, picks, pending, level),
                },
            );
        lines.paint_branches(ui, origin);
    }

    fn story(ui: &mut Ui, group: &Group, open: bool, picks: &mut Picks, folds: &mut Folds) {
        let note = FoldNote {
            lead: &group.owner,
            warm: group.needs,
            rest: &group.say,
            room: theme::ICON_BUTTON.x,
        };
        let words = RowLink::new(&group.key, &group.url).words();
        let link = (!group.url.is_empty()).then_some((words.as_str(), group.url.as_str()));
        let mut shown = open;
        let head = widgets::story_header(ui, &group.title, &group.count, note, link, &mut shown);
        let cell = Picks::cell(head.room.right() - theme::PAD, head.room.center().y);
        let (chat, slot) = Picks::allocate_chat(ui, cell, &group.key);
        let reveal =
            ui.rect_contains_pointer(head.room) || theme::forced_hover(ui.ctx()) || slot.focused();
        picks.paint_chat(ui, cell, &chat, slot, reveal, || {
            ChatUse::ticket(&group.key)
        });
        if shown != open {
            Self::keep_fold(ui, folds, &group.key, shown);
        }
    }

    fn keep_fold(ui: &Ui, folds: &mut Folds, key: &str, open: bool) {
        folds.keep(&Folds::group(key), open);
        ui.ctx()
            .request_discard("a pressed fold of My PRs changes the lines below it");
    }

    fn sub_line(ui: &mut Ui, sub: &Sub, open: bool, picks: &mut Picks, folds: &mut Folds) {
        let t = theme::tokens(ui.ctx());
        let (rect, response) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), PrLine::SUBTASK_HIGH),
            Sense::click(),
        );
        let title_label = if sub.title.is_empty() {
            sub.key.as_str()
        } else {
            sub.title.as_str()
        };
        let mut shown = open;
        if response.clicked() && !sub.cards.is_empty() {
            shown = !open;
            Self::keep_fold(ui, folds, &sub.key, shown);
        }
        response.widget_info(|| WidgetInfo::selected(egui::Role::Button, true, shown, title_label));
        if !sub.cards.is_empty() && response.hovered() {
            ui.painter().rect_filled(rect, theme::NO_GAP, t.hover);
        }
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(theme::KIT_STROKE, t.hair),
        );
        let caret = rect.left() + theme::PAD + theme::TREE_STEP;
        if !sub.cards.is_empty() {
            widgets::caret(
                ui,
                Pos2::new(caret + theme::CARET / 2.0, rect.center().y),
                shown,
            );
        }
        let cell = Picks::cell(rect.right() - theme::PAD, rect.center().y);
        let (chat, slot) = Picks::allocate_chat(ui, cell, &sub.key);
        let reveal = response.hovered()
            || ui.rect_contains_pointer(rect)
            || theme::forced_hover(ui.ctx())
            || response.has_focus()
            || slot.focused();
        picks.paint_chat(ui, cell, &chat, slot, reveal, || ChatUse::ticket(&sub.key));
        let left = caret + theme::TREE_STEP;
        let max_right = (cell.left() - theme::WIDE_GAP).max(left);
        let cy = rect.center().y;
        let link = RowLink::new(&sub.key, &sub.url).show(ui, RowSpot { left, cy }, &sub.key);
        if !sub.title.is_empty() {
            let spot = RowSpot {
                left: link.right(),
                cy,
            };
            let room = (max_right - spot.left).max(theme::NO_GAP);
            let words = format!(" · {}", sub.title);
            let font = theme::regular(theme::BODY);
            let galley = widgets::truncated(ui, words, font, t.muted, room);
            spot.words(ui, galley, &sub.title, &sub.key);
        }
    }

    fn row(ui: &mut Ui, card: &Card, picks: &mut Picks, pending: &Pending, level: u8) {
        let t = theme::tokens(ui.ctx());
        let is_selected = picks.selected.as_deref() == Some(card.key.as_str());
        let (rect, response) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), PrLine::PR_HIGH),
            Sense::click(),
        );
        response.widget_info(|| {
            WidgetInfo::selected(egui::Role::Button, true, is_selected, card.title.as_str())
        });
        if response.clicked() {
            picks.pick(&card.key);
        }
        if response.double_clicked() {
            picks.pick(&card.key);
            *picks.show = Some(Show::Detail);
        }
        let bg_slot = ui.painter().add(egui::Shape::Noop);
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(theme::KIT_STROKE, t.hair),
        );
        Self::edge(ui, rect, card);

        let cy = rect.center().y;
        let first = cy - theme::ROW / 2.0;
        let mark_x =
            rect.left() + theme::PAD + f32::from(level) * theme::TREE_STEP + theme::CARET / 2.0;
        if is_selected {
            widgets::raw_mark(ui, Pos2::new(mark_x, first), card.mark());
        } else {
            widgets::mark(ui, Pos2::new(mark_x, first), card.mark());
        }

        let row_hovered =
            response.hovered() || ui.rect_contains_pointer(rect) || theme::forced_hover(ui.ctx());
        let detail_left = Self::row_icons(
            ui,
            rect,
            cy,
            card,
            is_selected || row_hovered || response.has_focus(),
            picks,
        );
        let rebase = InPlace::at(pending, Control::Rebase, card.key.as_str());
        let (words, colour) = match rebase.words() {
            Some(words) if rebase.waits() => (words, t.blue.gamma_multiply(theme::BUSY_OPACITY)),
            Some(words) => (words, t.blue),
            None => (card.stand_word(), card.tone().colour(t)),
        };
        let lines = RowLines {
            card,
            stand: RowStand {
                words,
                colour,
                spins: card.icon.as_deref() == Some("spinner"),
            },
            left: rect.left() + theme::HEAD_TEXT + f32::from(level) * theme::TREE_STEP,
            right: detail_left - theme::WIDE_GAP,
            cy,
            in_group: level > 0,
        };
        let room = (lines.right - lines.left).max(theme::NO_GAP);
        let drawn = if rect.width() >= theme::ROW_BREAK && RowLines::fits_wide(room) {
            lines.wide(ui)
        } else {
            lines.narrow(ui)
        };
        if is_selected {
            let bg = if Self::has_edge(card) {
                egui::Shape::rect_filled(rect, theme::NO_GAP, theme::selected_fill(ui.ctx()))
            } else {
                prw_ui::widgets::picked_shape_in(ui, rect, theme::NO_GAP)
            };
            ui.painter().set(bg_slot, bg);
        } else if row_hovered || drawn.link_hovered {
            ui.painter()
                .set(bg_slot, egui::Shape::rect_filled(rect, 0.0, t.hover));
        }

        Self::stand_tooltip(ui, card, words, drawn.stand_rect, drawn.stand_cut);
        if drawn.title_cut {
            widgets::tooltip(response, card.title.as_str());
        }
    }

    fn stand_tooltip(
        ui: &mut Ui,
        card: &Card,
        words: &str,
        stand_rect: Option<Rect>,
        stand_cut: bool,
    ) {
        let stand_tip = card
            .tip
            .as_deref()
            .filter(|tip| !tip.is_empty())
            .or_else(|| (stand_cut && !words.is_empty()).then_some(words));
        if let (Some(stand_rect), Some(tip)) = (stand_rect, stand_tip) {
            let stand = ui.interact(
                stand_rect,
                ui.scope_id().with(("stand-tip", &card.key)),
                Sense::hover(),
            );
            stand.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Label, ui.is_enabled(), words)
            });
            widgets::tooltip(stand, tip);
        }
    }

    fn row_icons(
        ui: &mut Ui,
        rect: Rect,
        cy: f32,
        card: &Card,
        row_reveal: bool,
        picks: &mut Picks,
    ) -> f32 {
        let chat_cell = Picks::cell(rect.right() - theme::PAD, cy);
        let detail_cell = Picks::cell(chat_cell.left() - theme::ICON_BAR_GAP, cy);
        let (chat_btn, chat_slot) = Picks::allocate_chat(ui, chat_cell, &card.key);
        let detail_slot = Picks::allocate_detail(ui, detail_cell, &card.key);
        let reveal = row_reveal || chat_slot.focused() || detail_slot.focused();
        picks.paint_chat(ui, chat_cell, &chat_btn, chat_slot, reveal, || {
            ChatUse::pr(&card.key, card.ticket.as_deref())
        });
        picks.paint_detail(ui, detail_cell, detail_slot, &card.key, reveal);
        detail_cell.left()
    }

    fn has_edge(card: &Card) -> bool {
        matches!(card.tone(), Tone::Amber | Tone::Red)
    }

    fn edge(ui: &Ui, rect: Rect, card: &Card) {
        let t = theme::tokens(ui.ctx());
        if Self::has_edge(card) {
            let edge = Rect::from_min_size(rect.min, egui::vec2(theme::CARD_EDGE, rect.height()));
            ui.painter()
                .rect_filled(edge, 0.0, t.mark(card.tone().colour(t)));
        }
    }
}
