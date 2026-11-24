// The My tickets pane: the state that reads `/api/tickets` (the kept list, Jira once, then Jira each minute, and the
// refresh icon's read now), and the pane that draws the groups over it. What you opened is the window's `Folds`.
// The window sorts and counts nothing: the groups, their order and their counts are what `prw` gave.
use crate::ask::Ask;
use crate::fold::Fold;
use crate::folds::Folds;
use crate::neededcard::NeededCard;
use crate::othersband::OthersBand;
use crate::pending::Pending;
use crate::prw::{CardAction, Prw, TicketPress};
use crate::rowactions::{Does, RowAction, RowActions, Show};
use crate::sessions::Watch;
use crate::startask::StartAsk;
use crate::ticketasks::{NeededAsk, TicketAsks};
use crate::ticketcard::{Pressed, TicketCardView};
use crate::ticketchats::TicketChats;
use crate::ticketrow::{RowLook, RowView};
use crate::tickets::{TicketGroup, TicketRow, Tickets, TicketsRead};
use eframe::egui::{
    self, containers::Sides, text::LayoutJob, Frame, Margin, Pos2, RichText, Role, ScrollArea,
    Sense, Stroke, TextFormat, Ui, WidgetInfo,
};
use prw_ui::icons::Icon;
use prw_ui::spin::Spin;
use prw_ui::theme::{self, Palette};
use prw_ui::widgets::{self, FoldNote};
use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, TryRecvError};

/// How often the pane reads Jira through `prw`, in seconds. `prw` itself reads Jira at most once a minute.
const TICKETS_EVERY: f64 = 60.0;

/// What `prw` says when the last read of Jira failed.
const DID_NOT_ANSWER: &str = "Jira did not answer";

type Reading = (TicketsRead, Receiver<Result<Tickets, String>>);

/// What the window keeps of My tickets: the last answer and why a read failed, and the one read in flight. What you
/// opened is the window's `Folds`.
#[derive(Default)]
pub struct TicketsState {
    pub answer: Option<Tickets>,
    chat_keys: String,
    /// What stands beside the list: the asks for a ticket, the words typed in answer boxes, the drafts and the presses.
    pub asks: TicketAsks,
    pub failed: Option<String>,
    /// What each ticket's Chat button says: whether it has new words.
    pub chats: TicketChats,
    /// The row last clicked, or shown from the search popup, by key.
    pub picked: Option<String>,
    /// Egui time of the last answer, or of the last read that failed.
    read_at: Option<f64>,
    /// Whether Jira was asked for, so the first look at the list does not wait a minute.
    jira_asked: bool,
    reading: Option<Reading>,
    /// A read asked for while another ran: it goes out when that one is in.
    again: Option<TicketsRead>,
    /// The key of the picked row still to be shown: its story and its fold opened, and the list scrolled to it.
    to_show: Option<String>,
}

impl TicketsState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads `read` from `prw`. One at a time: the same read twice is one, and another waits for the one that runs.
    pub fn read(&mut self, prw: &dyn Prw, read: TicketsRead) {
        match &self.reading {
            Some((going, _)) if *going == read => {}
            Some(_) if read == TicketsRead::Kept => {
                self.again.get_or_insert(read);
            }
            Some(_) => self.again = Some(read),
            None => {
                self.jira_asked |= read != TicketsRead::Kept;
                self.asks.read_needed(prw);
                self.reading = Some((read, prw.tickets(read)));
            }
        }
    }

    /// The read that is due at `now`: the kept list while there is no answer, Jira once after the first answer, then Jira
    /// each minute. None while one runs, and none once Jira is signed out.
    fn due(&self, now: f64) -> Option<TicketsRead> {
        if self.reading.is_some() {
            return None;
        }
        let read = match &self.answer {
            None => TicketsRead::Kept,
            Some(answer) if answer.login => TicketsRead::Opened,
            Some(_) => return None,
        };
        let waited = self.read_at.is_none_or(|at| now - at >= TICKETS_EVERY);
        let first_look = self.answer.is_some() && !self.jira_asked;
        (waited || first_look).then_some(read)
    }

    /// Reads what is due at `now`.
    pub fn read_when_due(&mut self, prw: &dyn Prw, now: f64) {
        if let Some(read) = self.due(now) {
            self.read(prw, read);
        }
    }

    pub fn is_reading(&self) -> bool {
        self.reading.is_some()
    }

    pub fn read_after_press(&mut self, prw: &dyn Prw) {
        match &self.reading {
            Some((TicketsRead::Kept, _)) => {
                self.again.get_or_insert(TicketsRead::Kept);
            }
            _ => self.read(prw, TicketsRead::Kept),
        }
    }

    fn keep(&mut self, answer: Option<Tickets>) {
        self.chat_keys = answer
            .as_ref()
            .map(|answer| answer.keys().join(","))
            .unwrap_or_default();
        self.answer = answer;
    }

    pub fn poll_chats(&mut self, prw: &dyn Prw, now: f64, shown: bool) {
        self.chats.poll(prw, now, shown, &self.chat_keys);
    }

    /// Takes the answer when it has come, and sends the read that waited for it. A failed read keeps the last rows.
    pub fn poll(&mut self, prw: &dyn Prw, now: f64) -> bool {
        if self.asks.poll(prw) {
            // a press went through: the list shows what `prw` kept now
            self.read(prw, TicketsRead::Kept);
        }
        let Some((_, receiver)) = &self.reading else {
            return false;
        };
        let result = match receiver.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => {
                Err("Reading My tickets ended without an answer".into())
            }
        };
        self.reading = None;
        self.read_at = Some(now);
        let landed = match result {
            Ok(answer) => {
                self.asks.listed();
                self.keep(Some(answer));
                self.failed = None;
                true
            }
            Err(why) => {
                self.failed = Some(why);
                false
            }
        };
        if let Some(read) = self.again.take() {
            self.read(prw, read);
        }
        landed
    }

    /// Jira is signed in now. An answer from when it was not is out of date, so it goes and the list is read again,
    /// Jira included at once after the kept list.
    pub fn signed_in(&mut self) {
        if self.answer.as_ref().is_some_and(|answer| !answer.login) {
            self.keep(None);
            self.read_at = None;
            self.jira_asked = false;
        }
    }

    /// Picks the row of `key` and has it shown, with the story and the fold that hold it opened, as soon as an answer
    /// lists it: one that comes later when the answer in hand does not.
    pub fn show_row(&mut self, key: String) {
        self.picked = Some(key.clone());
        self.to_show = Some(key);
    }

    /// Opens what hides the row to show, once an answer lists it. True in the frame it did: the one to scroll to the row
    /// in. Picking another row meanwhile drops it.
    fn reveal(&mut self, folds: &mut Folds) -> bool {
        let (Some(answer), Some(key)) = (&self.answer, self.to_show.clone()) else {
            return false;
        };
        if self.picked.as_deref() != Some(key.as_str()) {
            self.to_show = None;
            return false;
        }
        let Some(place) = answer.place_of(&key) else {
            return false;
        };
        self.to_show = None;
        if let Some(story) = place.story {
            folds.keep(&Folds::ticket(story), true);
        }
        let hidden = answer
            .groups
            .iter()
            .find(|group| group.id == place.group && group.fold)
            .filter(|group| !shows(group, folds));
        if let Some(group) = hidden {
            folds.keep(&Folds::status(&group.id), true);
        }
        true
    }
}

/// Whether a fold shows its rows: as you pressed it, else as `prw` starts it.
fn shows(group: &TicketGroup, folds: &Folds) -> bool {
    folds.open(&Folds::status(&group.id), group.open)
}

/// The My tickets pane, over its state. Stop on a started ticket puts its question into `asking`, and Start its own into
/// `starting`; the window draws them over the panes. A button pressed puts its press into `pressed`, which the window sends
/// to `prw`. Open terminal puts the session to show into `watch`, which the window gives to the Sessions pane.
pub struct MyTickets<'a> {
    pub state: &'a mut TicketsState,
    pub folds: &'a mut Folds,
    pub asking: &'a mut Option<Ask>,
    pub starting: &'a mut Option<StartAsk>,
    pub pressed: &'a mut Option<CardAction>,
    pub watch: &'a mut Option<Watch>,
    pub show: &'a mut Option<Show>,
    pub pending: &'a Pending,
}

impl MyTickets<'_> {
    pub fn ui(&mut self, ui: &mut Ui) -> Option<TicketsRead> {
        crate::profile_fn!();
        ui.spacing_mut().item_spacing.y = theme::NO_GAP;
        let refresh = self.header(ui);
        self.says(ui);
        let scroll = self.state.reveal(self.folds);
        let TicketsState {
            answer,
            picked,
            asks,
            chats,
            ..
        } = &mut *self.state;
        let chats = &*chats;
        let pending = self.pending;
        let (folds, asking, starting, pressed, watch, show) = (
            &mut *self.folds,
            &mut *self.asking,
            &mut *self.starting,
            &mut *self.pressed,
            &mut *self.watch,
            &mut *self.show,
        );
        ScrollArea::vertical()
            .id_salt("tickets_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = theme::NO_GAP;
                let Some(answer) = answer.as_ref() else {
                    return;
                };
                let wanted = asks.needed.answer.clone();
                let listed = wanted.as_deref().map_or(&[][..], |needed| &needed.asks);
                let needs = NeededCard::placed(listed, answer);
                let mut opening = Opening {
                    folds,
                    asks,
                    needs: &needs,
                    picked,
                    versions: &answer.versions,
                    asking,
                    starting,
                    pressed,
                    watch,
                    show,
                    start_full: answer.start_full,
                    stale: answer.stale,
                    scroll,
                    chats,
                    pending,
                };
                OthersBand {
                    questions: &answer.questions,
                }
                .show(ui, opening.folds, opening.asks);
                opening.needed(ui, "");
                for group in &answer.groups {
                    opening.group(ui, group);
                }
            });
        refresh.then_some(TicketsRead::Now)
    }

    /// One head line: "My tickets N · as of 14:41", a spinner while a read runs, and the refresh icon at the right.
    fn header(&self, ui: &mut Ui) -> bool {
        let t = theme::tokens(ui.ctx());
        let mut refresh = false;
        let bar = Frame::new()
            .fill(t.head)
            .inner_margin(Margin::symmetric(theme::COVER_PAD_X, theme::NO_GAP as i8))
            .show(ui, |ui| {
                ui.set_min_height(theme::HEAD_ROW);
                Sides::new().shrink_left().truncate().show(
                    ui,
                    |ui| {
                        ui.horizontal_centered(|ui| {
                            ui.label(self.header_job(t));
                        });
                    },
                    |ui| {
                        if widgets::icon_button(ui, Icon::Refresh, "Refresh My tickets", false)
                            .clicked()
                        {
                            refresh = true;
                        }
                        if self.state.is_reading() {
                            Spin::spinner(ui, theme::SPINNER_SMALL, t.muted);
                        }
                    },
                );
            });
        let rect = bar.response.rect;
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(theme::KIT_STROKE, t.edge),
        );
        refresh
    }

    fn header_job(&self, t: &Palette) -> LayoutJob {
        let plain = |colour| TextFormat::simple(theme::regular(theme::BODY), colour);
        let mut job = LayoutJob::default();
        job.append(
            "My tickets",
            0.0,
            TextFormat::simple(theme::semibold(theme::BODY), t.text),
        );
        if let Some(answer) = &self.state.answer {
            if answer.count > 0 {
                job.append(&format!(" {}", answer.count), 0.0, plain(t.muted));
            }
            if !answer.last_read.is_empty() {
                let colour = if answer.last_read.starts_with(DID_NOT_ANSWER) {
                    t.amber
                } else {
                    t.faint
                };
                job.append(" · ", 0.0, plain(t.faint));
                job.append(&answer.last_read, 0.0, plain(colour));
            }
            if answer.checking {
                job.append(" · checking now", 0.0, plain(t.faint));
            }
        }
        job.wrap.max_rows = 1;
        job
    }

    /// The lines under the header: why the last read failed, what `prw` notes, or that the first read is still to come.
    fn says(&self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        if let Some(why) = &self.state.failed {
            Self::line(ui, why, t.red);
        }
        match &self.state.answer {
            Some(answer) if !answer.note.is_empty() => Self::line(ui, &answer.note, t.muted),
            None if self.state.failed.is_none() => Self::line(ui, "Reading My tickets…", t.muted),
            _ => {}
        }
    }

    fn line(ui: &mut Ui, words: &str, colour: egui::Color32) {
        Frame::new()
            .inner_margin(Margin::symmetric(theme::COVER_PAD_X, theme::COVER_PAD_Y))
            .show(ui, |ui| {
                ui.label(RichText::new(words).color(colour));
            });
    }
}

/// What drawing the groups changes: the folds and stories you open (`folds`), the row you pick, the questions Stop and Start ask, the
/// press a button gives and the session Open terminal shows. `start_full` is the choice Start's dialog opens on. Its `scroll`
/// is the frame to scroll to the picked row in.
struct Opening<'a> {
    folds: &'a mut Folds,
    asks: &'a mut TicketAsks,
    /// The asks for a ticket, by the row each stands under (none: the top).
    needs: &'a BTreeMap<&'a str, Vec<&'a NeededAsk>>,
    picked: &'a mut Option<String>,
    /// The version of each ticket's kept step, by key: what a press sends.
    versions: &'a BTreeMap<String, String>,
    asking: &'a mut Option<Ask>,
    starting: &'a mut Option<StartAsk>,
    pressed: &'a mut Option<CardAction>,
    watch: &'a mut Option<Watch>,
    show: &'a mut Option<Show>,
    start_full: bool,
    stale: bool,
    scroll: bool,
    /// What each ticket's Chat button says.
    chats: &'a TicketChats,
    pending: &'a Pending,
}

impl Opening<'_> {
    /// One group: a heading, or a fold, then its rows (a fold's only while it is open).
    fn group(&mut self, ui: &mut Ui, group: &TicketGroup) {
        if group.fold {
            let was = shows(group, self.folds);
            let mut open = was;
            let note = FoldNote::default();
            widgets::fold_header(ui, &group.title, &group.note, note, None, &mut open);
            if open != was {
                self.folds.keep(&Folds::status(&group.id), open);
            }
            if !open {
                return;
            }
        } else if !group.title.is_empty() {
            Self::heading(ui, group);
        }
        for row in &group.rows {
            self.tree(ui, row, false);
        }
    }

    /// A row and, while it is open, what stands under it: a started ticket's card (steps, plan, switch, Stop and the row's
    /// buttons), then a story's subtasks, each a row of its own. A row that no longer opens (its session was stopped)
    /// holds nothing open: its plan stays in the answer, but the ticket is not started and has no caret to close it by.
    fn tree(&mut self, ui: &mut Ui, row: &TicketRow, indent: bool) {
        let key = Folds::ticket(&row.key);
        let version = row.version_in(self.versions);
        let mut actions = RowActions::of(row, version);
        self.chats.label(&mut actions, &row.key);
        self.row(ui, row, indent, &actions, &key);
        if !(row.opens() && self.folds.open(&key, false)) {
            // the asks for a ticket stand under their row, open or not
            self.needed(ui, &row.key);
            return;
        }
        if row.has_card() {
            let card = TicketCardView {
                row,
                version,
                indent,
                actions: &actions,
                pending: self.pending,
            };
            match card.show(ui, self.asking, self.folds, self.asks) {
                Some(Pressed::Action(n)) => self.run(ui, row, version, &actions[n]),
                Some(Pressed::Ticket(press)) => *self.pressed = Some(press),
                Some(Pressed::Watch(session)) => *self.watch = Some(session),
                Some(Pressed::Auto(on)) => {
                    *self.pressed = Some(CardAction::Ticket {
                        key: row.key.clone(),
                        version: version.to_string(),
                        press: TicketPress::Auto { on },
                    });
                }
                None => {}
            }
        }
        self.needed(ui, &row.key);
        for subtask in &row.subtasks {
            self.tree(ui, subtask, true);
        }
    }

    /// The asks for a ticket that stand under the row of `key` ("" for the top of the list).
    fn needed(&mut self, ui: &mut Ui, key: &str) {
        for ask in self.needs.get(key).into_iter().flatten() {
            NeededCard { ask }.show(ui, self.asks);
        }
    }

    /// What pressing a button does: sends its press, asks how far Start goes, or opens a page.
    fn run(&mut self, ui: &Ui, row: &TicketRow, version: &str, action: &RowAction) {
        match action.does() {
            Does::Send(press) => *self.pressed = Some(press),
            Does::AskStart => {
                *self.starting = Some(StartAsk::new(
                    &row.key,
                    &row.title,
                    version,
                    self.start_full,
                ));
            }
            Does::Open(url) => ui.ctx().open_url(egui::OpenUrl::new_tab(url)),
            Does::Watch(session) => *self.watch = Some(session),
            Does::Show(show) => *self.show = Some(show),
        }
    }

    /// A sprint's heading: its name and, muted, its dates and count. It does not fold.
    fn heading(ui: &mut Ui, group: &TicketGroup) {
        let t = theme::tokens(ui.ctx());
        let (rect, response) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), theme::HEAD_ROW),
            Sense::hover(),
        );
        response.widget_info(|| WidgetInfo::labeled(Role::Heading, true, group.title.as_str()));
        ui.painter().rect_filled(rect, 0.0, t.head);
        ui.painter().hline(
            rect.x_range(),
            rect.top(),
            Stroke::new(theme::KIT_STROKE, t.edge),
        );
        let mut words = LayoutJob::default();
        words.append(
            &group.title,
            0.0,
            TextFormat::simple(theme::semibold(theme::BODY), t.text),
        );
        if !group.note.is_empty() {
            words.append(
                &format!(" · {}", group.note),
                0.0,
                TextFormat::simple(theme::regular(theme::BODY), t.muted),
            );
        }
        words.wrap.max_width = (rect.width() - theme::PAD * 2.0).max(0.0);
        words.wrap.max_rows = 1;
        words.wrap.break_anywhere = true;
        let galley = ui.painter().layout_job(words);
        let at = Pos2::new(
            rect.left() + theme::PAD,
            rect.center().y - galley.size().y / 2.0,
        );
        ui.painter().galley(at, galley, t.text);
    }

    /// One row. A click picks it, and opens or closes what it holds (a story's subtasks, a started ticket's card). A press
    /// on one of its buttons is no click on the row.
    fn row(
        &mut self,
        ui: &mut Ui,
        row: &TicketRow,
        indent: bool,
        actions: &[RowAction],
        fold: &Fold<'_>,
    ) {
        crate::profile_fn!();
        let picked = self.picked.as_deref() == Some(row.key.as_str());
        let look = RowLook {
            indent,
            open: row.opens() && self.folds.open(fold, false),
            picked,
            stale: self.stale,
        };
        let painted = RowView { row, look, actions }.show(ui);
        if picked && self.scroll {
            painted.response.scroll_to_me(Some(egui::Align::Center));
        }
        if let Some(n) = painted.pressed {
            self.run(ui, row, row.version_in(self.versions), &actions[n]);
        }
        if painted.response.clicked() {
            *self.picked = Some(row.key.clone());
            if row.opens() {
                let open = self.folds.open(fold, false);
                self.folds.keep(fold, !open);
            }
        }
    }
}
