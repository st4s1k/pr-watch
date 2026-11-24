// The Sessions pane: every session PR Watch started, live or ended, the hosts no session owns and the sessions you opened
// yourself, a row each, live first. A title with the refresh icon, the count, the folder the records are kept in, the rows
// of one page and the pager, drawn over `SessionsState`. It draws what `prw` gave and returns what was pressed; the window
// does it. A click on a row that opens asks for its screen; a press on it (Stop, End session, Export, End it) is sent to
// `prw`, after the question it asks first.
use crate::ask::Ask;
use crate::pager::Pager;
use crate::prw::CardAction;
use crate::sessionrow::SessionRowView;
use crate::sessions::{SessionRow, SessionsAnswer, SessionsState};
use eframe::egui::{containers::Sides, Frame, Margin, RichText, ScrollArea, Ui};
use prw_core::clock;
use prw_ui::icons::Icon;
use prw_ui::spin::Spin;
use prw_ui::theme;
use prw_ui::widgets;

/// The empty list's words, as the page says them.
const NO_SESSION: &str = "No session yet. Each review PR Watch starts shows here, live or ended, as long as the logs are kept (Settings › General).";

/// What the Sessions pane asks of the window in a frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionsGo {
    /// The refresh icon: read again.
    Refresh,
    /// Another page, counted from 1.
    Page(usize),
    /// A row's screen: the session's id and its name.
    Open { id: String, name: String },
    /// A press on a row that asks nothing first: sent to `prw`.
    Press(CardAction),
    /// A press that cannot be taken back: its question, which sends the press when it is answered yes.
    Ask(Ask),
}

/// The Sessions pane over the window's state.
pub struct SessionsPane<'a> {
    pub state: &'a mut SessionsState,
}

impl SessionsPane<'_> {
    /// The pane; what a press asked for, when there was one this frame.
    pub fn ui(&mut self, ui: &mut Ui) -> Option<SessionsGo> {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        Frame::new()
            .fill(t.bg)
            .inner_margin(Margin::same(theme::KIT_MARGIN))
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .id_salt("sessions_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.head(ui, &mut go);
                        ui.add_space(theme::KIT_SECTION_GAP);
                        self.body(ui, &mut go);
                    });
            });
        go
    }

    /// The title with the refresh icon, the count, where the records are kept, and why the last read failed.
    fn head(&self, ui: &mut Ui, go: &mut Option<SessionsGo>) {
        let t = theme::tokens(ui.ctx());
        let reading = self.state.is_listing();
        Sides::new().shrink_left().truncate().show(
            ui,
            |ui| {
                ui.label(
                    RichText::new("Sessions")
                        .font(theme::semibold(theme::TITLE))
                        .color(t.text),
                );
            },
            |ui| {
                if widgets::icon_button(ui, Icon::Refresh, "Refresh Sessions", false).clicked() {
                    *go = Some(SessionsGo::Refresh);
                }
                if reading {
                    Spin::spinner(ui, theme::SPINNER_SMALL, t.muted);
                }
            },
        );
        if let Some(answer) = &self.state.answer {
            Self::count(ui, answer);
            if !answer.path.is_empty() {
                let words = format!(
                    "From {}, kept as long as the logs, and what runs now",
                    answer.path
                );
                ui.label(RichText::new(words).color(t.muted));
            }
        }
        if let Some(why) = &self.state.failed {
            let words = format!("Sessions did not answer: {why}");
            ui.label(RichText::new(words).color(t.amber));
        }
    }

    /// "3 live sessions · 1 rogue", the rogue ones in red.
    fn count(ui: &mut Ui, answer: &SessionsAnswer) {
        let t = theme::tokens(ui.ctx());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::TIGHT_GAP;
            ui.label(RichText::new(answer.live_words()).color(t.text));
            if answer.rogue > 0 {
                ui.label(RichText::new("·").color(t.muted));
                let rogue = format!("{} rogue", answer.rogue);
                ui.label(
                    RichText::new(rogue)
                        .font(theme::semibold(theme::BODY))
                        .color(t.red),
                );
            }
        });
    }

    /// The rows and the pager: nothing until the first answer.
    fn body(&mut self, ui: &mut Ui, go: &mut Option<SessionsGo>) {
        let t = theme::tokens(ui.ctx());
        let Some(answer) = &self.state.answer else {
            if self.state.failed.is_none() {
                ui.label(RichText::new("Reading Sessions…").color(t.muted));
            }
            return;
        };
        if answer.rows.is_empty() {
            ui.label(RichText::new(NO_SESSION).color(t.muted));
            return;
        }
        let now = clock::now();
        for row in &answer.rows {
            if let Some(open) = Self::row(ui, row, now) {
                *go = Some(open);
            }
        }
        if let Some(page) = Pager::show(ui, answer.page, answer.pages) {
            *go = Some(SessionsGo::Page(page));
        }
    }

    /// One row: a press on it, or a click on one that opens, which asks for its screen.
    fn row(ui: &mut Ui, row: &SessionRow, now: i64) -> Option<SessionsGo> {
        crate::profile_fn!();
        let painted = SessionRowView { row, now }.show(ui);
        if let Some(press) = painted.pressed.and_then(|n| row.presses.get(n)) {
            let action = row.action(press);
            return Some(match &press.ask {
                Some(ask) => SessionsGo::Ask(Ask::new(&ask.title, &ask.sub, &press.words, action)),
                None => SessionsGo::Press(action),
            });
        }
        (row.opens() && painted.response.clicked()).then(|| SessionsGo::Open {
            id: row.id.clone(),
            name: row.name.clone(),
        })
    }
}
