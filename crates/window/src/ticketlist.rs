use crate::ask::Ask;
use crate::claimask::ClaimTarget;
use crate::expand::ExpandView;
use crate::fold::Fold;
use crate::folds::Folds;
use crate::freelater::FreeLater;
use crate::longlist::LongList;
use crate::neededcard::NeededCard;
use crate::panehead::PaneHead;
use crate::pending::Pending;
use crate::prw::{CardAction, Prw, TicketPress};
use crate::questionsband::{QuestionAction, QuestionsBand};
use crate::reading::Reading as PollReading;
use crate::rowactions::{stop_confirm, Does, RowAction, RowActions, Show};
use crate::sessions::Watch;
use crate::startask::StartAsk;
use crate::ticketasks::{NeededAsk, TicketAsks};
use crate::ticketbranch::{Branch, Kid};
use crate::ticketcard::{Pressed, TicketCardView};
use crate::ticketchats::TicketChats;
use crate::ticketcolumns::Columns;
use crate::ticketrow::{PrRow, RowFlags, RowLook, RowView};
use crate::tickets::{TicketGroup, TicketRow, Tickets, TicketsRead};
use eframe::egui::{self, text::LayoutJob, IdSalt, Rect, Stroke, TextFormat, Ui};
use prw_types::StateVersion;
use prw_ui::theme::{self, Palette};
use prw_ui::weburl::WebUrl;
use prw_ui::widgets::{self, FoldNote};
use std::collections::BTreeMap;
use std::sync::mpsc::Receiver;

const TICKETS_EVERY: f64 = 60.0;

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
    version: u64,
}

impl TicketsState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn read(&mut self, prw: &dyn Prw, read: TicketsRead) {
        match &self.reading {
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
        self.read(prw, TicketsRead::Kept);
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    fn keep(&mut self, answer: Option<Tickets>) {
        self.chat_keys = answer
            .as_ref()
            .map(|answer| answer.keys().join(","))
            .unwrap_or_default();
        if let Some(old) = std::mem::replace(&mut self.answer, answer) {
            FreeLater::hand(old);
        }
        self.version = self.version.wrapping_add(1);
    }

    pub fn poll_chats(&mut self, prw: &dyn Prw, now: f64, shown: bool) {
        self.chats.poll(prw, now, shown, &self.chat_keys);
    }

    pub fn poll_pane(&mut self, prw: &dyn Prw, now: f64, signed_in: bool, shown: bool) -> bool {
        let landed = self.poll(prw, now);
        self.follow_pick(prw);
        let settled = landed && !self.is_reading();
        if signed_in {
            self.read_when_due(prw, now);
        }
        self.poll_chats(prw, now, shown);
        settled
    }

    pub fn poll(&mut self, prw: &dyn Prw, now: f64) -> bool {
        if self.asks.poll(prw) {
            self.chats.refresh();
            self.read(prw, TicketsRead::Kept);
        }
        let Some((_, receiver)) = &self.reading else {
            return false;
        };
        let Some(result) = PollReading::recv(receiver, "Reading My tickets") else {
            return false;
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
        if self.reading.is_some() {
            self.again.get_or_insert(TicketsRead::Kept);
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
            view.poll(prw);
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
        if let Some(fold) = place.fold {
            folds.keep(&Folds::status(fold), true);
        }
        let hidden = answer
            .groups
            .iter()
            .flat_map(|group| std::iter::once(group).chain(&group.sprints))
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
    pub claim_wanted: &'a mut Option<ClaimTarget>,
    pub pressed: &'a mut Option<CardAction>,
    pub watch: &'a mut Option<Watch>,
    pub show: &'a mut Option<Show>,
    pub pending: &'a Pending,
}

impl MyTickets<'_> {
    pub fn ui(&mut self, ui: &mut Ui) -> Option<TicketsRead> {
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
        let (folds, asking, starting, claim_wanted, pressed, watch, show) = (
            &mut *self.folds,
            &mut *self.asking,
            &mut *self.starting,
            &mut *self.claim_wanted,
            &mut *self.pressed,
            &mut *self.watch,
            &mut *self.show,
        );
        LongList::area()
            .id_salt("tickets_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = theme::NO_GAP;
                let Some(answer) = answer.as_ref() else {
                    return;
                };
                match (QuestionsBand {
                    questions: &answer.questions,
                    folds: &mut *folds,
                })
                .show(ui)
                {
                    Some(QuestionAction::Chat(using)) => *show = Some(Show::Chat(using)),
                    Some(QuestionAction::Dismiss { key, id }) => {
                        let version = answer.versions.get(&key).copied();
                        *pressed = Some(CardAction::Ticket {
                            key,
                            version,
                            press: TicketPress::QuestionDismiss { id },
                        });
                    }
                    None => {}
                }
                let wanted = asks.needed.answer.clone();
                let listed = wanted.as_deref().map_or(&[][..], |needed| &needed.asks);
                let needs = NeededCard::placed(listed, answer);
                if let Some(why) = &asks.needed.failed {
                    PaneHead::line(ui, why, theme::tokens(ui.ctx()).red);
                }
                let columns = Columns::of(ui, &answer.groups, folds);
                let mut opening = Opening {
                    folds,
                    asks,
                    needs: &needs,
                    picked,
                    versions: &answer.versions,
                    asking,
                    starting,
                    claim_wanted,
                    pressed,
                    watch,
                    show,
                    start_full: answer.start_full,
                    stale: answer.read.stale,
                    columns,
                    scroll,
                    chats,
                    pending,
                };
                let _ = opening.needed(ui, "", 0);
                for group in &answer.groups {
                    opening.group(ui, group);
                }
            });
        refresh.then_some(TicketsRead::Now)
    }

    fn header(&self, ui: &mut Ui) -> bool {
        let t = theme::tokens(ui.ctx());
        PaneHead {
            title: self.header_job(t),
            refresh: "Refresh My tickets",
            reading: self.state.is_reading(),
        }
        .show(ui)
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
                let colour = if answer.failed_read().is_some() {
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
            PaneHead::line(ui, why, t.red);
        }
        match &self.state.answer {
            Some(answer) if !answer.note.is_empty() => PaneHead::line(ui, &answer.note, t.muted),
            None if self.state.failed.is_none() => {
                PaneHead::line(ui, "Reading My tickets…", t.muted);
            }
            _ => {}
        }
    }
}

struct Opening<'a> {
    folds: &'a mut Folds,
    asks: &'a mut TicketAsks,
    needs: &'a BTreeMap<&'a str, Vec<&'a NeededAsk>>,
    picked: &'a mut Option<String>,
    versions: &'a BTreeMap<String, StateVersion>,
    asking: &'a mut Option<Ask>,
    starting: &'a mut Option<StartAsk>,
    claim_wanted: &'a mut Option<ClaimTarget>,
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
            let note = FoldNote {
                rest: &group.note,
                ..FoldNote::default()
            };
            widgets::fold_header(ui, &group.title, &group.count, note, None, &mut open);
            if open != was {
                self.folds.keep(&Folds::status(&group.id), open);
            }
            if !open {
                return;
            }
        }
        self.trees(ui, group, 1);
        for inner in &group.sprints {
            self.inner(ui, inner);
        }
    }

    fn inner(&mut self, ui: &mut Ui, group: &TicketGroup) {
        let was = shows(group, self.folds);
        let mut open = was;
        let head = widgets::group_fold(ui, &group.title, &group.count, &group.note, &mut open);
        if open != was {
            self.folds.keep(&Folds::status(&group.id), open);
        }
        if !open {
            return;
        }
        let kids = self.trees(ui, group, 2);
        Branch::from_head(head.left(), head.center().y, 1, &kids).paint(ui);
    }

    fn trees(&mut self, ui: &mut Ui, group: &TicketGroup, depth: u8) -> Vec<Kid> {
        let picked = self.picked.as_deref().filter(|_| self.scroll);
        let wanted = picked.and_then(|key| group.rows.iter().position(|row| row.holds(key)));
        let drawn = LongList::new(("tickets", &group.id), &group.title, "ticket")
            .reveal(wanted)
            .show(
                ui,
                group.rows.len(),
                |at| IdSalt::new(&group.rows[at].key),
                |ui, at| {
                    let row = &group.rows[at];
                    Kid::ticket(self.tree(ui, row, depth), depth, row.opens())
                },
            );
        let mut kids = drawn.rows;
        kids.extend(drawn.end.map(|end| Kid::ticket(end, depth, false)));
        kids
    }

    fn tree(&mut self, ui: &mut Ui, row: &TicketRow, depth: u8) -> Rect {
        let key = Folds::ticket(&row.key);
        let version = row.version_in(self.versions);
        let mut actions = RowActions::of(row, version);
        self.chats.mark(&mut actions, &row.key);
        let (head, mut kids) = self.row(ui, row, depth, &actions, &key);
        let head_cy = head.top() + theme::TICKET_ROW / 2.0;
        if row.opens() && self.folds.open(&key, false) {
            if row.has_card() {
                let card = TicketCardView {
                    row,
                    version,
                    depth,
                    actions: &actions,
                    pending: self.pending,
                };
                let drawn = card.show(ui, self.asking, self.folds, self.asks);
                if let Some(plan_rect) = drawn.plan_rect {
                    kids.push(Kid {
                        cy: plan_rect.center().y,
                        end: plan_rect.left(),
                    });
                }
                match drawn.pressed {
                    Some(Pressed::Action(n)) => self.run(ui, row, version, &actions[n]),
                    Some(Pressed::Ticket(press)) => *self.pressed = Some(press),
                    Some(Pressed::Watch(session)) => *self.watch = Some(session),
                    Some(Pressed::Show(show)) => *self.show = Some(show),
                    Some(Pressed::Auto(on)) => {
                        *self.pressed = Some(CardAction::Ticket {
                            key: row.key.clone(),
                            version: Some(version),
                            press: TicketPress::Auto { on },
                        });
                    }
                    None => {}
                }
            }
            let kid_level = depth + 1;
            for line in &row.prs {
                let (pr_rect, open_pr) = PrRow {
                    line,
                    depth: kid_level,
                    key: &row.key,
                }
                .show(ui);
                if let Some(key) = open_pr {
                    *self.show = Some(Show::OpenPr(key));
                }
                kids.push(Kid::sub_line(pr_rect, kid_level, pr_rect.center().y));
            }
            for subtask in &row.subtasks {
                kids.push(Kid::ticket(
                    self.tree(ui, subtask, kid_level),
                    kid_level,
                    subtask.opens(),
                ));
            }
        }
        kids.extend(self.needed(ui, &row.key, depth));
        Branch::from_head(head.left(), head_cy, depth, &kids).paint(ui);
        if depth <= 1 {
            let hair = Stroke::new(theme::KIT_STROKE, theme::tokens(ui.ctx()).hair);
            ui.painter().hline(head.x_range(), ui.cursor().top(), hair);
        }
        head
    }

    fn needed(&mut self, ui: &mut Ui, key: &str, depth: u8) -> Vec<Kid> {
        let mut kids = Vec::new();
        for ask in self.needs.get(key).into_iter().flatten() {
            let rect = NeededCard { ask, depth }.show(ui, self.asks);
            let cy = rect.top() + f32::from(theme::PAD_MARGIN) + theme::ROW / 2.0;
            kids.push(Kid::sub_line(rect, depth + 1, cy));
        }
        kids
    }

    fn run(&mut self, ui: &Ui, row: &TicketRow, version: StateVersion, action: &RowAction) {
        match action.does() {
            Does::Send(press) => *self.pressed = Some(press),
            Does::AskStart => {
                *self.starting = Some(StartAsk::new(
                    &row.key,
                    &row.title,
                    Some(version),
                    self.start_full,
                ));
            }
            Does::AskClaim => {
                *self.claim_wanted = Some(ClaimTarget {
                    key: row.key.clone(),
                    version: Some(version),
                });
            }
            Does::AskStop => {
                if let Some(ask) = stop_confirm(row, version) {
                    *self.asking = Some(ask);
                }
            }
            Does::Open(url) => {
                WebUrl::open(ui.ctx(), &url);
            }
            Does::Watch(session) => *self.watch = Some(session),
            Does::Show(show) => *self.show = Some(show),
        }
    }

    fn row(
        &mut self,
        ui: &mut Ui,
        row: &TicketRow,
        depth: u8,
        actions: &[RowAction],
        fold: &Fold<'_>,
    ) -> (Rect, Vec<Kid>) {
        let picked = self.picked.as_deref() == Some(row.key.as_str());
        let open = row.opens() && self.folds.open(fold, false);
        let plan_open = self
            .folds
            .open(&Folds::ticket_part(&row.key, "plan"), false);
        let foot_shown = open && row.has_card() && (row.card.is_none() || plan_open);
        let look = RowLook {
            columns: self.columns,
            depth,
            flags: RowFlags {
                open,
                picked,
                foot_shown,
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
        if painted.detail {
            *self.picked = Some(row.key.clone());
            *self.show = Some(Show::Detail);
        }
        if let Some(key) = painted.open_pr {
            *self.show = Some(Show::OpenPr(key));
        } else if painted.response.clicked() {
            *self.picked = Some(row.key.clone());
            if row.opens() {
                let open = self.folds.open(fold, false);
                self.folds.keep(fold, !open);
                if !open && !painted.response.double_clicked() {
                    self.chats.look(&row.key);
                }
            }
        }
        if painted.response.double_clicked() {
            *self.picked = Some(row.key.clone());
            *self.show = Some(Show::Detail);
        }
        (painted.response.rect, painted.sub_kids)
    }
}
