use crate::ask::Ask;
use crate::inplace::InPlace;
use crate::longlist::LongList;
use crate::panehead::PaneHead;
use crate::pending::{Control, Pending};
use crate::prw::CardAction;
use crate::queue::{QueueAnswer, QueueList, QueueOpens, QueueRow, QueueState, Step};
use crate::queuepress::{self, QueuePress, ORDER};
use crate::queuerow::QueueRowView;
use eframe::egui::{
    self, containers::Sides, Align, Direction, Frame, IdSalt, Label, Layout, Margin, RichText,
    Stroke, Ui,
};
use prw_ui::icons::Icon;
use prw_ui::theme;
use prw_ui::{parts, widgets};

const RESET_TIP: &str = "Forget your order: the queue goes by its own rules again (Review now first, then a long wait, then smallest first)";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QueueGo {
    Refresh,
    Open { key: String, opens: QueueOpens },
    Card(CardAction),
    Copy(String),
    Ask(Ask),
}

impl From<QueuePress> for QueueGo {
    fn from(press: QueuePress) -> Self {
        QueueGo::Card(CardAction::Queue { press })
    }
}

struct BarRooms {
    words: f32,
    count: f32,
}

pub struct QueuePane<'a> {
    pub state: &'a QueueState,
    pub pending: &'a Pending,
}

impl QueuePane<'_> {
    pub fn controls(&self, ui: &mut Ui) -> Option<QueueGo> {
        PaneHead::controls(ui, "Refresh Review queue", self.state.is_reading())
            .then_some(QueueGo::Refresh)
    }

    pub fn ui(&mut self, ui: &mut Ui) -> Option<QueueGo> {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        ui.spacing_mut().item_spacing.y = theme::NO_GAP;
        if let Some(why) = self.state.failed() {
            PaneHead::line(ui, &format!("Review queue did not answer: {why}"), t.amber);
        }
        let order = InPlace::at(self.pending, Control::Queue(ORDER.into()), ORDER);
        if let Some(why) = order.why() {
            PaneHead::line(ui, why, t.red);
        }
        LongList::area()
            .id_salt("queue_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = theme::NO_GAP;
                self.body(ui, &mut go);
            });
        go
    }

    fn body(&self, ui: &mut Ui, go: &mut Option<QueueGo>) {
        let t = theme::tokens(ui.ctx());
        let Some(answer) = self.state.answer() else {
            if self.state.failed().is_none() {
                PaneHead::line(ui, "Reading the Review queue…", t.muted);
            }
            return;
        };
        let rooms = BarRooms {
            words: answer
                .queues
                .iter()
                .map(|queue| Self::words_width(ui, queue))
                .fold(theme::NO_GAP, f32::max),
            count: answer
                .queues
                .iter()
                .map(|queue| Self::count_width(ui, &self.count_words(queue)))
                .fold(theme::NO_GAP, f32::max),
        };
        for queue in &answer.queues {
            self.queue(ui, queue, &rooms, go);
        }
        Self::notes(ui, answer);
        if answer.placed {
            self.reset(ui, go);
        }
    }

    fn reset(&self, ui: &mut Ui, go: &mut Option<QueueGo>) {
        let pressed = Frame::new()
            .inner_margin(Margin::symmetric(theme::COVER_PAD_X, theme::COVER_PAD_Y))
            .show(ui, |ui| {
                let own = InPlace::at(self.pending, Control::Queue("reset".into()), ORDER);
                if own.draw(ui) {
                    return false;
                }
                ui.add_enabled_ui(!queuepress::ordering(self.pending), |ui| {
                    widgets::link(ui, "Reset to automatic order", false)
                        .on_hover_text(RESET_TIP)
                        .clicked()
                })
                .inner
            })
            .inner;
        if pressed {
            *go = Some(QueuePress::Reset.into());
        }
    }

    fn words_width(ui: &Ui, queue: &QueueList) -> f32 {
        let font = theme::regular(theme::BODY);
        parts::text_width(ui.ctx(), &queue.workers.words, font)
    }

    fn count_words(&self, queue: &QueueList) -> String {
        InPlace::at(
            self.pending,
            Control::Queue("workers".into()),
            queue.name.clone(),
        )
        .picked()
        .unwrap_or_else(|| queue.workers.n.to_string())
    }

    fn count_width(ui: &Ui, count: &str) -> f32 {
        parts::text_width(ui.ctx(), count, theme::semibold(theme::BODY))
    }

    fn bar(&self, ui: &mut Ui, queue: &QueueList, rooms: &BarRooms, go: &mut Option<QueueGo>) {
        let t = theme::tokens(ui.ctx());
        let workers_place = InPlace::at(
            self.pending,
            Control::Queue("workers".into()),
            queue.name.clone(),
        );
        let setting = workers_place.waits();
        let bar = Frame::new()
            .inner_margin(Margin::symmetric(theme::COVER_PAD_X, theme::COVER_PAD_Y))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                Sides::new().shrink_left().truncate().show(
                    ui,
                    |ui| {
                        let title = Label::new(
                            RichText::new(&queue.title)
                                .font(theme::semibold(theme::BODY))
                                .color(t.text),
                        )
                        .truncate();
                        ui.add(title).on_hover_text(&queue.title);
                    },
                    |ui| {
                        let workers = &queue.workers;
                        ui.horizontal(|ui| {
                            let said = RichText::new(&workers.words)
                                .font(theme::regular(theme::BODY))
                                .color(t.muted);
                            ui.allocate_ui_with_layout(
                                egui::vec2(rooms.words, ui.spacing().interact_size.y),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    ui.add(Label::new(said).extend())
                                        .on_hover_text(&workers.tip)
                                },
                            );
                            let mut step = |ui: &mut Ui, icon, what, step: &Step, n| {
                                let name = format!("{}: {what}", queue.title);
                                let pressed = ui
                                    .add_enabled_ui(step.on && !setting, |ui| {
                                        widgets::icon_button_tip(ui, icon, &name, &step.tip, false)
                                            .clicked()
                                    })
                                    .inner;
                                if pressed {
                                    let press = QueuePress::Workers {
                                        queue: queue.name.clone(),
                                        n,
                                        ack: false,
                                    };
                                    *go = Some(press.into());
                                }
                            };
                            step(
                                ui,
                                Icon::Plus,
                                "one more worker",
                                &workers.more,
                                workers.n + 1,
                            );
                            let count = workers_place
                                .picked()
                                .unwrap_or_else(|| workers.n.to_string());
                            widgets::pending(ui, setting, |ui| {
                                ui.allocate_ui_with_layout(
                                    egui::vec2(rooms.count, ui.spacing().interact_size.y),
                                    Layout::centered_and_justified(Direction::LeftToRight),
                                    |ui| {
                                        ui.label(
                                            RichText::new(count)
                                                .font(theme::semibold(theme::BODY))
                                                .color(t.text),
                                        )
                                    },
                                )
                                .inner
                            });
                            let fewer = workers.n.saturating_sub(1);
                            step(ui, Icon::Minus, "one worker less", &workers.less, fewer);
                            workers_place.reason(ui);
                        });
                    },
                );
            });
        let rect = bar.response.rect;
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(theme::KIT_STROKE, t.hair),
        );
    }

    fn queue(&self, ui: &mut Ui, queue: &QueueList, rooms: &BarRooms, go: &mut Option<QueueGo>) {
        let t = theme::tokens(ui.ctx());
        self.bar(ui, queue, rooms, go);
        if let Some(empty) = &queue.empty {
            PaneHead::line(ui, empty, t.muted);
        }
        LongList::new(("queue", &queue.name), &queue.title, "review").show(
            ui,
            queue.rows.len(),
            |at| IdSalt::new(&queue.rows[at].key),
            |ui, at| self.row(ui, &queue.rows[at], go),
        );
    }

    fn row(&self, ui: &mut Ui, row: &QueueRow, go: &mut Option<QueueGo>) {
        let view = QueueRowView {
            row,
            pending: self.pending,
        };
        let painted = view.show(ui);
        if let Some(ask) = painted.ask {
            *go = Some(QueueGo::Ask(ask));
        } else if let Some(way) = painted.way {
            let press = QueuePress::Order {
                key: row.key.clone(),
                way,
            };
            *go = Some(press.into());
        } else if let Some(prompt) = painted.copy {
            *go = Some(QueueGo::Copy(prompt));
        } else if let Some(action) = painted.card {
            *go = Some(QueueGo::Card(action));
        } else if let Some(opens) = row.opens.filter(|_| painted.response.clicked()) {
            *go = Some(QueueGo::Open {
                key: row.key.clone(),
                opens,
            });
        }
    }

    fn notes(ui: &mut Ui, answer: &QueueAnswer) {
        if answer.notes.is_empty() {
            return;
        }
        let t = theme::tokens(ui.ctx());
        Frame::new()
            .inner_margin(Margin::symmetric(theme::COVER_PAD_X, theme::COVER_PAD_Y))
            .show(ui, |ui| {
                for note in &answer.notes {
                    ui.label(RichText::new(note).color(t.muted));
                }
            });
    }
}
