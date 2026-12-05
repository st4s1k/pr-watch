use crate::ask::Ask;
use crate::expand::ExpandView;
use crate::fold::Fold;
use crate::folds::Folds;
use crate::neededcard::NeededCard;
use crate::pending::Pending;
use crate::prw::{CardAction, Prw, TicketPress};
use crate::questionsband::QuestionsBand;
use crate::rowactions::{Does, RowAction, RowActions, Show};
use crate::sessions::Watch;
use crate::startask::StartAsk;
use crate::ticketasks::{NeededAsk, TicketAsks};
use crate::ticketbranch::{Branch, Kid};
use crate::ticketcard::{Pressed, TicketCardView};
use crate::ticketchats::TicketChats;
use crate::ticketcolumns::Columns;
use crate::ticketrow::{PrRow, RowFlags, RowLook, RowView};
use crate::tickets::{TicketGroup, TicketRow, Tickets, TicketsRead};
use eframe::egui::{
    self, containers::Sides, text::LayoutJob, Frame, Margin, Pos2, Rect, RichText, Role,
    ScrollArea, Sense, Stroke, TextFormat, Ui, WidgetInfo,
};
use prw_ui::icons::Icon;
use prw_ui::spin::Spin;
use prw_ui::theme::{self, Palette};
use prw_ui::widgets::{self, FoldNote};
use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, TryRecvError};

const TICKETS_EVERY: f64 = 60.0;

const DID_NOT_ANSWER: &str = "Jira did not answer";

type Reading = (TicketsRead, Receiver<Result<Tickets, String>>);

#[derive(Default)]
pub struct TicketsState {
    pub answer: Option<Tickets>,
    chat_keys: String,
    pub asks: TicketAsks,
    pub failed: Option<String>,
    pub chats: TicketChats,
    pub picked: Option<String>,
    read_at: Option<f64>,
    jira_asked: bool,
    reading: Option<Reading>,
    again: Option<TicketsRead>,
    to_show: Option<String>,
    pub shown: Option<ExpandView>,
}

impl TicketsState {
    pub fn new() -> Self {
        Self::default()
    }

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

    pub fn poll(&mut self, prw: &dyn Prw, now: f64) -> bool {
        if self.asks.poll(prw) {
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

    pub fn signed_in(&mut self) {
        if self.answer.as_ref().is_some_and(|answer| !answer.login) {
            self.keep(None);
            self.read_at = None;
            self.jira_asked = false;
        }
    }

    pub fn follow_pick(&mut self, prw: &dyn Prw) {
        let picked = self
            .answer
            .as_ref()
            .zip(self.picked.as_deref())
            .and_then(|(answer, key)| answer.row(key))
            .map(|row| row.key.as_str());
        let Some(key) = picked else {
            self.shown = None;
            return;
        };
        if self.shown.as_ref().is_none_or(|view| view.key != key) {
            self.shown = Some(ExpandView::open(prw, key.to_string()));
        }
        if let Some(view) = &mut self.shown {
            view.poll();
        }
    }

    pub fn show_row(&mut self, key: String) {
        self.picked = Some(key.clone());
        self.to_show = Some(key);
    }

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

fn shows(group: &TicketGroup, folds: &Folds) -> bool {
    folds.open(&Folds::status(&group.id), group.open)
}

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
                    stale: answer.read.stale,
                    columns: Columns::of(ui, &answer.groups),
                    scroll,
                    chats,
                    pending,
                };
                let asked = QuestionsBand {
                    questions: &answer.questions,
                }
                .show(ui);
                if asked.is_some() {
                    *opening.show = asked;
                }
                opening.needed(ui, "");
                for group in &answer.groups {
                    opening.group(ui, group);
                }
            });
        refresh.then_some(TicketsRead::Now)
    }

    fn header(&self, ui: &mut Ui) -> bool {
        let t = theme::tokens(ui.ctx());
        let mut refresh = false;
        let bar = Frame::new()
            .fill(t.head)
            .inner_margin(Margin::symmetric(theme::COVER_PAD_X, theme::NO_MARGIN))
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

struct Opening<'a> {
    folds: &'a mut Folds,
    asks: &'a mut TicketAsks,
    needs: &'a BTreeMap<&'a str, Vec<&'a NeededAsk>>,
    picked: &'a mut Option<String>,
    versions: &'a BTreeMap<String, String>,
    asking: &'a mut Option<Ask>,
    starting: &'a mut Option<StartAsk>,
    pressed: &'a mut Option<CardAction>,
    watch: &'a mut Option<Watch>,
    show: &'a mut Option<Show>,
    start_full: bool,
    stale: bool,
    columns: Columns,
    scroll: bool,
    chats: &'a mut TicketChats,
    pending: &'a Pending,
}

impl Opening<'_> {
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

    fn tree(&mut self, ui: &mut Ui, row: &TicketRow, indent: bool) -> Rect {
        let key = Folds::ticket(&row.key);
        let version = row.version_in(self.versions);
        let mut actions = RowActions::of(row, version);
        self.chats.mark(&mut actions, &row.key);
        let head = self.row(ui, row, indent, &actions, &key);
        if !(row.opens() && self.folds.open(&key, false)) {
            self.needed(ui, &row.key);
            return head;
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
                Some(Pressed::Show(show)) => *self.show = Some(show),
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
        let kid_level = if indent { 2 } else { 1 };
        let mut kids: Vec<Kid> = row
            .prs
            .iter()
            .map(|line| {
                Kid::ticket(
                    PrRow {
                        line,
                        indent,
                        key: &row.key,
                    }
                    .show(ui),
                    kid_level,
                    false,
                )
            })
            .collect();
        for subtask in &row.subtasks {
            kids.push(Kid::ticket(
                self.tree(ui, subtask, true),
                kid_level,
                subtask.opens(),
            ));
        }
        let head_cy = if indent {
            head.top() + theme::ROW_PAD + theme::ROW / 2.0
        } else {
            head.top() + theme::STORY_HEAD / 2.0
        };
        Branch::from_head(head.left(), head_cy, u8::from(indent), &kids).paint(ui);
        head
    }

    fn needed(&mut self, ui: &mut Ui, key: &str) {
        for ask in self.needs.get(key).into_iter().flatten() {
            NeededCard { ask }.show(ui, self.asks);
        }
    }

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

    fn row(
        &mut self,
        ui: &mut Ui,
        row: &TicketRow,
        indent: bool,
        actions: &[RowAction],
        fold: &Fold<'_>,
    ) -> Rect {
        crate::profile_fn!();
        let picked = self.picked.as_deref() == Some(row.key.as_str());
        let look = RowLook {
            columns: self.columns,
            indent,
            flags: RowFlags {
                open: row.opens() && self.folds.open(fold, false),
                picked,
            },
            stale: self.stale,
        };
        let painted = RowView {
            row,
            look,
            actions,
            pending: self.pending,
        }
        .show(ui);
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
                if !open {
                    self.chats.look(&row.key);
                }
            }
        }
        painted.response.rect
    }
}
