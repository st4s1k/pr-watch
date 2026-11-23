// The Review queue pane: the two queues of reviews, PR reviews and then My PRs, each under a line with its title and its
// workers, with the reviews that run first and the PRs that wait for one after them, and under both the notes `prw` gives (why
// nothing starts, how many passes ran today). A head line with the refresh icon, drawn over `QueueState`. It draws what `prw`
// gave and returns what was pressed; the window does it. A click on a row with a card shows that card; a press (Pause,
// Resume, Stop) is sent to `prw`, after the question it asks first.
use crate::ask::Ask;
use crate::panehead::PaneHead;
use crate::prw::CardAction;
use crate::queue::{QueueAnswer, QueueList, QueueOpens, QueueState};
use crate::queuerow::QueueRowView;
use eframe::egui::{text::LayoutJob, Frame, Margin, RichText, ScrollArea, Stroke, TextFormat, Ui};
use prw_ui::theme;

/// What the Review queue pane asks of the window in a frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QueueGo {
    /// The refresh icon: read again.
    Refresh,
    /// A click on a row with a card: where it shows, and the PR's key.
    Open { key: String, opens: QueueOpens },
    /// A press that asks nothing first (Pause, Resume) or the link of a held pass: sent to `prw`.
    Card(CardAction),
    /// Copy as prompt: the line a session of yours runs, to the clipboard.
    Copy(String),
    /// A press that cannot be taken back (Stop): its question, which sends the press when it is answered yes.
    Ask(Ask),
}

/// The Review queue pane over the window's state.
pub struct QueuePane<'a> {
    pub state: &'a QueueState,
}

impl QueuePane<'_> {
    /// The pane; what a press asked for, when there was one this frame.
    pub fn ui(&mut self, ui: &mut Ui) -> Option<QueueGo> {
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        ui.spacing_mut().item_spacing.y = theme::NO_GAP;
        let mut title = LayoutJob::default();
        let name = TextFormat::simple(theme::semibold(theme::BODY), t.text);
        title.append("Review queue", 0.0, name);
        title.wrap.max_rows = 1;
        let head = PaneHead {
            title,
            refresh: "Refresh Review queue",
            reading: self.state.is_reading(),
        };
        if head.show(ui) {
            go = Some(QueueGo::Refresh);
        }
        if let Some(why) = &self.state.failed {
            PaneHead::line(ui, &format!("Review queue did not answer: {why}"), t.amber);
        }
        ScrollArea::vertical()
            .id_salt("queue_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = theme::NO_GAP;
                self.body(ui, &mut go);
            });
        go
    }

    /// The queues and the notes, or the words of the wait before the first answer.
    fn body(&self, ui: &mut Ui, go: &mut Option<QueueGo>) {
        let t = theme::tokens(ui.ctx());
        let Some(answer) = &self.state.answer else {
            if self.state.failed.is_none() {
                PaneHead::line(ui, "Reading the Review queue…", t.muted);
            }
            return;
        };
        for queue in &answer.queues {
            Self::queue(ui, queue, go);
        }
        Self::notes(ui, answer);
    }

    /// One queue: its line, "Nothing queued" while it has no row, and its rows.
    fn queue(ui: &mut Ui, queue: &QueueList, go: &mut Option<QueueGo>) {
        let t = theme::tokens(ui.ctx());
        let bar = Frame::new()
            .inner_margin(Margin::symmetric(theme::COVER_PAD_X, theme::COVER_PAD_Y))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(&queue.title)
                            .font(theme::semibold(theme::BODY))
                            .color(t.text),
                    );
                    let workers = RichText::new(&queue.workers.words).color(t.muted);
                    ui.label(workers).on_hover_text(&queue.workers.tip);
                });
            });
        let rect = bar.response.rect;
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(theme::KIT_STROKE, t.hair),
        );
        if let Some(empty) = &queue.empty {
            PaneHead::line(ui, empty, t.muted);
        }
        for row in &queue.rows {
            let painted = (QueueRowView { row }).show(ui);
            if let Some(ask) = painted.ask {
                *go = Some(QueueGo::Ask(ask));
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
    }

    /// The notes under both queues, muted, one line each in one block.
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
