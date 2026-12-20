use crate::chatstate::ChatUse;
use crate::folds::Folds;
use crate::historyview::HistoryView;
use crate::inplace::InPlace;
use crate::longlist::LongList;
use crate::merged::Which;
use crate::mergedview::{MergedGo, MergedView};
use crate::myprs::{Band, Card, CardUi, Group, MyPrs, Sub};
use crate::panehead::PaneHead;
use crate::pending::{Control, Pending};
use crate::rowactions::{detail_button, Show};
use crate::rowlines::{RowLines, RowStand};
use crate::state::State;
use crate::ticketbranch::{Branch, Kid};
use eframe::egui::{
    self, containers::Sides, text::LayoutJob, Frame, IdSalt, Margin, Pos2, Rect, RichText, Sense,
    Stroke, TextFormat, Ui, WidgetInfo,
};
use prw_ui::chatbutton::ChatButton;
use prw_ui::controls;
use prw_ui::icons::Icon;
use prw_ui::parts;
use prw_ui::spin::Spin;
use prw_ui::theme::{self, Palette, Tone};
use prw_ui::widgets::{self, FoldNote};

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
    show: &'a mut Option<Show>,
    repo_filter: Option<&'a str>,
}

impl Picks<'_> {
    fn chat(&mut self, ui: &mut Ui, cell: Rect, about: &str, using: impl FnOnce() -> ChatUse) {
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
        if button.show(&mut child).clicked() {
            *self.show = Some(Show::Chat(using()));
        }
    }

    fn detail(&mut self, ui: &mut Ui, cell: Rect, key: &str) {
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(cell)
                .id_salt(("detail-cell", key)),
        );
        if detail_button(&mut child, key).clicked() {
            *self.selected = Some(key.to_string());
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
    pub fn text_left() -> f32 {
        theme::PAD + theme::CARET / 2.0 + theme::CARET
    }

    pub fn ui(&mut self, ui: &mut Ui) -> Option<ListAction> {
        crate::profile_fn!();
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
            folds,
            merged,
            history,
            pending,
            show,
            ..
        } = &mut *self.state;
        let mut picks = Picks {
            selected,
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
                            indent: Self::text_left(),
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
        ui.horizontal(|ui| {
            ui.add_space(theme::PAD);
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
                let response = ui
                    .add_enabled_ui(!reading, |ui| widgets::link(ui, &words, false))
                    .inner
                    .on_hover_text(tip);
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
                ui.add_space(theme::PAD);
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
        crate::profile_fn!();
        match my_prs {
            Some(data) if data.band.cards.is_empty() => {
                if data.cover.is_none() && read_failed.is_none() {
                    Self::empty(ui, "No open PRs of yours in the watched repos");
                }
            }
            Some(data) => {
                Self::band(ui, &data.band, picks, folds, pending);
            }
            None if read_failed.is_none() => {
                Self::empty(ui, "Reading My PRs…");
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
            .inner_margin(Margin::symmetric(theme::COVER_PAD_X, theme::COVER_PAD_Y))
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

    fn empty(ui: &mut Ui, words: &str) {
        let t = theme::tokens(ui.ctx());
        Frame::new()
            .inner_margin(Margin::symmetric(theme::COVER_PAD_X, theme::COVER_PAD_Y))
            .show(ui, |ui| {
                ui.label(RichText::new(words).color(t.muted));
            });
    }

    fn matches_repo(card: &Card, repo_filter: Option<&str>) -> bool {
        repo_filter.is_none_or(|repo| card.repo == repo)
    }

    fn band(ui: &mut Ui, band: &Band, picks: &mut Picks, folds: &mut Folds, pending: &Pending) {
        let num_w = Self::number_width(ui, band);
        if band.groups.is_empty() {
            let cards: Vec<&Card> = band
                .cards
                .iter()
                .filter(|card| Self::matches_repo(card, picks.repo_filter))
                .collect();
            let list = LongList::new(("my_prs", ""), "My PRs", "PR");
            Self::card_rows(ui, list, &cards, num_w, picks, pending, 0);
            return;
        }
        for group in &band.groups {
            Self::group(ui, band, group, num_w, picks, folds, pending);
        }
    }

    fn number_width(ui: &Ui, band: &Band) -> f32 {
        band.cards
            .iter()
            .map(|card| RowLines::number_width(ui, card))
            .fold(0.0, f32::max)
    }

    fn group(
        ui: &mut Ui,
        band: &Band,
        group: &Group,
        num_w: f32,
        picks: &mut Picks,
        folds: &mut Folds,
        pending: &Pending,
    ) {
        let repo_filter = picks.repo_filter;
        let cards: Vec<&Card> = group
            .cards
            .iter()
            .filter_map(|key| band.card(key))
            .filter(|card| Self::matches_repo(card, repo_filter))
            .collect();
        let has_sub_cards = group.subs.iter().any(|sub| {
            sub.cards
                .iter()
                .filter_map(|key| band.card(key))
                .any(|card| Self::matches_repo(card, repo_filter))
        });
        if repo_filter.is_some() && cards.is_empty() && !has_sub_cards {
            return;
        }
        let list = LongList::new(("my_prs", &group.key), &group.title, "PR");
        if !group.fold {
            Self::card_rows(ui, list, &cards, num_w, picks, pending, 0);
            return;
        }
        let key = Folds::group(&group.key);
        let kept = folds.open(&key, true);
        let mut open = kept;
        let note = FoldNote {
            lead: &group.owner,
            warm: group.needs,
            rest: &group.say,
            room: theme::ICON_BUTTON.x,
        };
        let words = format!("{} ↗", group.key);
        let link = (!group.url.is_empty()).then_some((words.as_str(), group.url.as_str()));
        let head = widgets::story_header(ui, &group.title, &group.count, note, link, &mut open);
        let cell = Rect::from_center_size(head.room.center(), theme::ICON_BUTTON);
        picks.chat(ui, cell, &group.key, || ChatUse::ticket(&group.key));
        if open {
            let mut kids = Self::card_rows(ui, list, &cards, num_w, picks, pending, 1);
            for sub in &group.subs {
                let sub_cards: Vec<&Card> = sub
                    .cards
                    .iter()
                    .filter_map(|key| band.card(key))
                    .filter(|card| Self::matches_repo(card, repo_filter))
                    .collect();
                if repo_filter.is_some() && sub_cards.is_empty() {
                    continue;
                }
                let skey = Folds::group(&sub.key);
                let was = folds.open(&skey, true);
                let mut shown = was;
                let line = Self::sub_line(ui, sub, picks, &mut shown);
                let mut inner = Vec::new();
                if shown {
                    let title = if sub.title.is_empty() {
                        &sub.key
                    } else {
                        &sub.title
                    };
                    let list = LongList::new(("my_prs", &sub.key), title, "PR");
                    inner = Self::card_rows(ui, list, &sub_cards, num_w, picks, pending, 2);
                }
                Branch::from_head(line.left(), line.center().y, 1, &inner).paint(ui);
                kids.push(Kid::sub(line, 1, !sub_cards.is_empty()));
                if shown != was {
                    folds.keep(&skey, shown);
                }
            }
            Branch::from_head(head.row.left(), head.row.center().y, 0, &kids).paint(ui);
        }
        if open != kept {
            folds.keep(&key, open);
        }
    }

    fn card_rows(
        ui: &mut Ui,
        list: LongList<'_>,
        cards: &[&Card],
        num_w: f32,
        picks: &mut Picks,
        pending: &Pending,
        level: u8,
    ) -> Vec<Kid> {
        let drawn = list.show(
            ui,
            cards.len(),
            |at| IdSalt::new(&cards[at].key),
            |ui, at| {
                Kid::pr(
                    Self::row(ui, cards[at], num_w, picks, pending, level),
                    level,
                )
            },
        );
        let mut kids = drawn.rows;
        kids.extend(drawn.end.map(|end| Kid::pr(end, level)));
        kids
    }

    fn sub_line(ui: &mut Ui, sub: &Sub, picks: &mut Picks, open: &mut bool) -> Rect {
        let t = theme::tokens(ui.ctx());
        let (rect, response) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), theme::ROW + 2.0 * theme::ROW_PAD),
            Sense::click(),
        );
        let title_label = if sub.title.is_empty() {
            sub.key.as_str()
        } else {
            sub.title.as_str()
        };
        response.widget_info(|| WidgetInfo::selected(egui::Role::Button, true, *open, title_label));
        if response.clicked() && !sub.cards.is_empty() {
            *open = !*open;
        }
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
                *open,
            );
        }
        let cell = Picks::cell(rect.right() - theme::PAD, rect.center().y);
        picks.chat(ui, cell, &sub.key, || ChatUse::ticket(&sub.key));
        let left = caret + theme::TREE_STEP;
        let max_right = (cell.left() - theme::WIDE_GAP).max(left);
        let link = format!("{} ↗", sub.key);
        let link_size = ui
            .painter()
            .layout_no_wrap(link.clone(), theme::regular(theme::BODY), t.blue)
            .size();
        let link_at = Rect::from_min_size(
            Pos2::new(left, rect.center().y - link_size.y / 2.0),
            link_size,
        );
        if sub.url.is_empty() {
            ui.painter().text(
                link_at.min,
                egui::Align2::LEFT_TOP,
                &link,
                theme::regular(theme::BODY),
                t.blue,
            );
        } else {
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(link_at)
                    .id_salt(("sub-link", &sub.key)),
            );
            child.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            controls::web_link(&mut child, &link, &sub.url);
        }
        if !sub.title.is_empty() {
            let title_x = left + link_size.x;
            let room = (max_right - title_x).max(0.0);
            let words = format!(" · {}", sub.title);
            let galley = widgets::truncated(ui, &words, theme::regular(theme::BODY), t.muted, room);
            let at = Pos2::new(title_x, rect.center().y - galley.size().y / 2.0);
            ui.painter().galley(at, galley, t.muted);
        }
        rect
    }

    fn row(
        ui: &mut Ui,
        card: &Card,
        num_w: f32,
        picks: &mut Picks,
        pending: &Pending,
        level: u8,
    ) -> Rect {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let is_selected = picks.selected.as_deref() == Some(card.key.as_str());
        let (rect, response) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), theme::CARD_ROW + 2.0 * theme::ROW_PAD),
            Sense::click(),
        );
        response.widget_info(|| {
            WidgetInfo::selected(egui::Role::Button, true, is_selected, card.title.as_str())
        });
        if response.clicked() {
            *picks.selected = Some(card.key.clone());
        }
        if response.double_clicked() {
            *picks.selected = Some(card.key.clone());
            *picks.show = Some(Show::Detail);
        }
        let bg_slot = ui.painter().add(egui::Shape::Noop);
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(theme::KIT_STROKE, t.hair),
        );
        Self::edge(ui, rect, card, is_selected);

        let cy = rect.center().y;
        let mark_x =
            rect.left() + theme::PAD + f32::from(level) * theme::TREE_STEP + theme::CARET / 2.0;
        widgets::mark(ui, Pos2::new(mark_x, cy), card.mark());

        let chat_cell = Picks::cell(rect.right() - theme::PAD, cy);
        picks.chat(ui, chat_cell, &card.key, || {
            ChatUse::pr(&card.key, card.ticket.as_deref())
        });
        let detail_cell = Picks::cell(chat_cell.left() - theme::ICON_BAR_GAP, cy);
        picks.detail(ui, detail_cell, &card.key);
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
            left: rect.left() + Self::text_left() + f32::from(level) * theme::TREE_STEP,
            right: detail_cell.left() - theme::WIDE_GAP,
            cy,
            in_group: level > 0,
        };
        let drawn = if rect.width() < theme::ROW_BREAK {
            lines.narrow(ui)
        } else {
            lines.wide(ui, num_w)
        };
        if is_selected {
            ui.painter().set(
                bg_slot,
                prw_ui::widgets::picked_shape(t, rect, theme::NO_GAP),
            );
        } else if response.hovered() || drawn.link_hovered {
            ui.painter()
                .set(bg_slot, egui::Shape::rect_filled(rect, 0.0, t.hover));
        }

        let stand_tip = card
            .tip
            .as_deref()
            .filter(|tip| !tip.is_empty())
            .or_else(|| (drawn.stand_cut && !words.is_empty()).then_some(words));
        if let (Some(stand_rect), Some(tip)) = (drawn.stand_rect, stand_tip) {
            let stand = ui.interact(
                stand_rect,
                ui.scope_id().with(("stand-tip", &card.key)),
                Sense::hover(),
            );
            stand.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Label, ui.is_enabled(), words)
            });
            stand.on_hover_text(tip);
        }
        if drawn.title_cut {
            response.on_hover_text(card.title.as_str());
        }
        rect
    }

    fn edge(ui: &Ui, rect: Rect, card: &Card, selected: bool) {
        let t = theme::tokens(ui.ctx());
        let tone = card.tone();
        if matches!(tone, Tone::Amber | Tone::Red) {
            let shift = if selected && t.shapes.picked_row == theme::PickedRow::Bar {
                theme::PICKED_BAR + theme::KIT_STROKE
            } else {
                theme::NO_GAP
            };
            let edge = Rect::from_min_size(
                rect.min + egui::vec2(shift, theme::NO_GAP),
                egui::vec2(theme::CARD_EDGE, rect.height()),
            );
            ui.painter().rect_filled(edge, 0.0, t.mark(tone.colour(t)));
        }
    }
}
