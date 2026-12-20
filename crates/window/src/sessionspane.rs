use crate::ask::Ask;
use crate::longlist::LongList;
use crate::pager::Pager;
use crate::panehead::PaneHead;
use crate::pending::Pending;
use crate::prw::CardAction;
use crate::sessionrow::{SessionRowView, Slots};
use crate::sessions::{SessionRow, SessionRowUi, SessionsAnswer, SessionsState};
use eframe::egui::{Frame, IdSalt, Margin, RichText, Ui};
use prw_types::clock;
use prw_ui::theme;

const NO_SESSION: &str = "No session yet. Each session PR Watch starts shows here, live or ended, as long as the logs are kept (Settings › General).";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionsGo {
    Refresh,
    Page(usize),
    Open { id: String, name: String },
    Press(CardAction),
    Ask(Ask),
}

pub struct SessionsPane<'a> {
    pub state: &'a mut SessionsState,
    pub pending: &'a Pending,
}

impl SessionsPane<'_> {
    pub fn controls(&self, ui: &mut Ui) -> Option<SessionsGo> {
        PaneHead::controls(ui, "Refresh Sessions", self.state.is_listing())
            .then_some(SessionsGo::Refresh)
    }

    pub fn ui(&mut self, ui: &mut Ui) -> Option<SessionsGo> {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        Frame::new()
            .fill(t.bg)
            .inner_margin(Margin::same(theme::KIT_MARGIN))
            .show(ui, |ui| {
                LongList::area()
                    .id_salt("sessions_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.head(ui);
                        ui.add_space(theme::KIT_SECTION_GAP);
                        self.body(ui, &mut go);
                    });
            });
        go
    }

    fn head(&self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        if let Some(answer) = self.state.answer() {
            Self::count(ui, answer);
        }
        if let Some(why) = self.state.failed() {
            let words = format!("Sessions did not answer: {why}");
            ui.label(RichText::new(words).color(t.amber));
        }
    }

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

    fn body(&mut self, ui: &mut Ui, go: &mut Option<SessionsGo>) {
        let t = theme::tokens(ui.ctx());
        let Some(answer) = self.state.answer() else {
            if self.state.failed().is_none() {
                ui.add_space(theme::KIT_SECTION_GAP);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("Reading Sessions…").color(t.muted));
                });
            }
            return;
        };
        if answer.rows.is_empty() {
            ui.add_space(theme::KIT_SECTION_GAP);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(NO_SESSION).color(t.muted));
            });
            return;
        }
        let now = clock::now();
        let slots = Slots::of(ui, &answer.rows, now);
        LongList::new("sessions", "Sessions", "session").show(
            ui,
            answer.rows.len(),
            |at| IdSalt::new(&answer.rows[at].id),
            |ui, at| {
                if let Some(open) = Self::row(ui, &answer.rows[at], now, self.pending, &slots) {
                    *go = Some(open);
                }
            },
        );
        if let Some(page) = Pager::show(ui, answer.page, answer.pages) {
            *go = Some(SessionsGo::Page(page));
        }
    }

    fn row(
        ui: &mut Ui,
        row: &SessionRow,
        now: i64,
        pending: &Pending,
        slots: &Slots,
    ) -> Option<SessionsGo> {
        crate::profile_fn!();
        let painted = SessionRowView {
            row,
            now,
            pending,
            slots,
        }
        .show(ui);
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
