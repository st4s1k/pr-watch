// The search popup: one list of what can be found, shown in groups as you type. It is made from the key table's actions,
// the Settings sections, the PRs of the last My PRs read and your tickets (only while Jira is signed in). Enter, or a click,
// gives the pick to the window, which opens it. The popup reads the tickets once when it opens; the window checks nothing.
use crate::keys::{Act, KeyTable};
use crate::myprs::{null_default, Card};
use crate::pane::Pane;
use crate::prw::Prw;
use crate::settings::{Section, Settings};
use eframe::egui::{
    self, Align2, Id, Key, Modal, Modifiers, Pos2, Response, RichText, ScrollArea, Sense, TextEdit,
    Ui, Vec2, WidgetInfo,
};
use prw_ui::{theme, widgets};
use serde::Deserialize;
use std::sync::mpsc::{Receiver, TryRecvError};

/// A ticket of `GET /api/tickets`: its key, title and address in Jira.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct TicketLine {
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    #[serde(deserialize_with = "null_default")]
    pub url: String,
}

/// A row of a group on the wire: a ticket or a story, with the subtasks under it.
#[derive(Default, Deserialize)]
#[serde(default)]
struct TicketRow {
    #[serde(flatten)]
    line: TicketLine,
    #[serde(deserialize_with = "null_default")]
    subtasks: Vec<TicketRow>,
}

/// Why `GET /api/tickets` gave no tickets.
#[derive(Debug, thiserror::Error)]
pub enum TicketsError {
    /// The body is not the answer's JSON.
    #[error("{0}")]
    Unreadable(#[from] serde_json::Error),
    /// `prw serve` could not read its tickets: `{"ok": false, "message": ...}`.
    #[error("{0}")]
    Failed(String),
}

/// The parts of `GET /api/tickets` the popup reads. `ok` is only there when the read failed.
#[derive(Default, Deserialize)]
#[serde(default)]
struct TicketsAnswer {
    ok: Option<bool>,
    #[serde(deserialize_with = "null_default")]
    message: String,
    #[serde(deserialize_with = "null_default")]
    login: bool,
    #[serde(deserialize_with = "null_default")]
    groups: Vec<TicketGroup>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct TicketGroup {
    #[serde(deserialize_with = "null_default")]
    rows: Vec<TicketRow>,
}

impl TicketLine {
    /// The tickets of `/api/tickets`' answer: each row and each subtask under it, each key once, in the answer's order.
    /// None while Jira is signed out. A failed read (`ok` false) is an error with its message, never "signed out".
    pub fn parse(body: &str) -> Result<Vec<TicketLine>, TicketsError> {
        let answer: TicketsAnswer = serde_json::from_str(body)?;
        if answer.ok == Some(false) {
            let why = match answer.message.as_str() {
                "" => "the tickets could not be read",
                why => why,
            };
            return Err(TicketsError::Failed(why.into()));
        }
        let mut lines: Vec<TicketLine> = Vec::new();
        if answer.login {
            let rows = answer.groups.into_iter().flat_map(|group| group.rows);
            for row in rows {
                Self::collect(row, &mut lines);
            }
        }
        Ok(lines)
    }

    fn collect(row: TicketRow, lines: &mut Vec<TicketLine>) {
        if !row.line.key.is_empty() && lines.iter().all(|seen| seen.key != row.line.key) {
            lines.push(row.line);
        }
        for subtask in row.subtasks {
            Self::collect(subtask, lines);
        }
    }
}

/// What kind a find is: the groups of the list, in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FoundKind {
    Actions,
    Settings,
    Prs,
    Tickets,
}

impl FoundKind {
    pub const ALL: [FoundKind; 4] = [
        FoundKind::Actions,
        FoundKind::Settings,
        FoundKind::Prs,
        FoundKind::Tickets,
    ];

    pub fn title(self) -> &'static str {
        match self {
            FoundKind::Actions => "Actions",
            FoundKind::Settings => "Settings",
            FoundKind::Prs => "PRs",
            FoundKind::Tickets => "Tickets",
        }
    }
}

/// One thing that can be found, and what Enter does with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    /// Runs the action.
    Action(Act),
    /// Opens Settings on the section.
    Setting(Section),
    /// Opens the PR's card in the detail pane. `key` is the card's key ("repo#number").
    Pr {
        key: String,
        number: u32,
        title: String,
        repo: String,
    },
    /// Opens the ticket's page in Jira.
    Ticket(TicketLine),
}

impl Found {
    pub fn kind(&self) -> FoundKind {
        match self {
            Found::Action(_) => FoundKind::Actions,
            Found::Setting(_) => FoundKind::Settings,
            Found::Pr { .. } => FoundKind::Prs,
            Found::Ticket(_) => FoundKind::Tickets,
        }
    }

    /// The words the row shows, and its accessible label.
    pub fn name(&self) -> String {
        match self {
            Found::Action(act) => act.label(),
            Found::Setting(section) => section.label().into(),
            Found::Pr { number, title, .. } => format!("#{number} {title}"),
            Found::Ticket(line) => format!("{} {}", line.key, line.title),
        }
    }

    /// The words a typed word is looked for in, in lower case: the name, and a PR's repo.
    fn text(&self) -> String {
        let name = self.name();
        match self {
            Found::Pr { repo, .. } => format!("{name} {repo}").to_lowercase(),
            Found::Action(_) | Found::Setting(_) | Found::Ticket(_) => name.to_lowercase(),
        }
    }
}

/// What a search looks through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// Everything: actions, settings, PRs and tickets.
    All,
    /// PRs and tickets.
    Work,
    /// PRs.
    Prs,
    /// Settings.
    Settings,
}

impl Scope {
    /// What "Find in this pane" looks through for the pane last clicked: My PRs and its detail find PRs, Settings finds
    /// settings, any other pane (or none) finds everything.
    pub fn of_pane(pane: Option<Pane>) -> Scope {
        match pane {
            Some(Pane::List | Pane::Detail) => Scope::Prs,
            Some(Pane::Settings) => Scope::Settings,
            _ => Scope::All,
        }
    }

    pub fn holds(self, kind: FoundKind) -> bool {
        match self {
            Scope::All => true,
            Scope::Work => matches!(kind, FoundKind::Prs | FoundKind::Tickets),
            Scope::Prs => kind == FoundKind::Prs,
            Scope::Settings => kind == FoundKind::Settings,
        }
    }

    /// The field's hint: what is looked through (tickets only while Jira is signed in).
    fn hint(self, jira_signed_in: bool) -> &'static str {
        match (self, jira_signed_in) {
            (Scope::All, true) => "Search actions, settings, PRs and tickets",
            (Scope::All, false) => "Search actions, settings and PRs",
            (Scope::Work, true) => "Search PRs and tickets",
            (Scope::Work, false) | (Scope::Prs, _) => "Search PRs",
            (Scope::Settings, _) => "Search settings",
        }
    }
}

/// Everything that can be found right now, each with its words in lower case.
pub struct Findable {
    rows: Vec<(Found, String)>,
}

impl Findable {
    /// The actions of `table` (but the ones that open this popup), the Settings sections, the PRs of `cards`, and the
    /// tickets while Jira is signed in.
    pub fn of(
        table: &KeyTable,
        cards: &[Card],
        tickets: &[TicketLine],
        jira_signed_in: bool,
    ) -> Self {
        let actions = table
            .acts()
            .filter(|act| !act.opens_search())
            .map(Found::Action);
        let settings = Section::ALL.into_iter().map(Found::Setting);
        let prs = cards.iter().map(|card| Found::Pr {
            key: card.key.clone(),
            number: card.number,
            title: card.title.clone(),
            repo: card.repo.clone(),
        });
        let tickets = tickets.iter().filter(|_| jira_signed_in);
        let rows = actions
            .chain(settings)
            .chain(prs)
            .chain(tickets.cloned().map(Found::Ticket))
            .map(|found| {
                let text = found.text();
                (found, text)
            })
            .collect();
        Findable { rows }
    }

    /// The finds in `scope` whose words hold every word of `query`, case ignored, in groups: actions, settings, PRs, then
    /// tickets, each in its own order. A group with no find is left out; an empty query finds everything in scope.
    pub fn find(&self, query: &str, scope: Scope) -> Vec<(FoundKind, Vec<&Found>)> {
        let query = query.to_lowercase();
        let words: Vec<&str> = query.split_whitespace().collect();
        FoundKind::ALL
            .into_iter()
            .filter(|kind| scope.holds(*kind))
            .filter_map(|kind| {
                let found: Vec<&Found> = self
                    .rows
                    .iter()
                    .filter(|(found, text)| {
                        found.kind() == kind && words.iter().all(|word| text.contains(word))
                    })
                    .map(|(found, _)| found)
                    .collect();
                (!found.is_empty()).then_some((kind, found))
            })
            .collect()
    }
}

/// What the window gives the popup to look through.
pub struct Sources<'a> {
    pub table: &'a KeyTable,
    pub cards: &'a [Card],
    pub jira_signed_in: bool,
}

type TicketsRead = Result<Vec<TicketLine>, String>;

/// Where the read of the tickets stands.
enum Reading {
    /// Not asked: it is asked in the first frame that Jira is signed in and the scope holds tickets.
    Wanted,
    Waiting(Receiver<TicketsRead>),
    Done,
    Failed(String),
}

/// The keys the field must not see: read before it is drawn.
#[derive(Clone, Copy)]
struct Steps {
    up: bool,
    down: bool,
    enter: bool,
}

impl Steps {
    fn take(ctx: &egui::Context) -> Steps {
        ctx.input_mut(|input| Steps {
            up: input.consume_key(Modifiers::NONE, Key::ArrowUp),
            down: input.consume_key(Modifiers::NONE, Key::ArrowDown),
            enter: input.consume_key(Modifiers::NONE, Key::Enter),
        })
    }

    fn moved(self) -> bool {
        self.up || self.down
    }
}

/// The popup: what was typed, what it looks through, which find is picked, and the tickets read.
pub struct Search {
    pub query: String,
    pub scope: Scope,
    /// The find Enter gives, counted over the groups in the order they show.
    pub picked: usize,
    lines: Vec<TicketLine>,
    tickets: Reading,
    /// The field has not had the focus yet: it takes it once, when the popup opens.
    fresh: bool,
}

impl Search {
    pub fn new(scope: Scope) -> Self {
        Search {
            query: String::new(),
            scope,
            picked: 0,
            lines: Vec::new(),
            tickets: Reading::Wanted,
            fresh: true,
        }
    }

    /// Whether the tickets are still being read.
    pub fn is_reading(&self) -> bool {
        matches!(self.tickets, Reading::Waiting(_))
    }

    /// Draws the popup while one is open. Its answer is the find that was picked, by Enter or a click: the popup closes
    /// then. Escape and a click outside close it too.
    pub fn show(
        ctx: &egui::Context,
        slot: &mut Option<Search>,
        sources: &Sources,
        prw: &dyn Prw,
    ) -> Option<Found> {
        let search = slot.as_mut()?;
        search.poll(prw, sources.jira_signed_in);
        let findable = Findable::of(
            sources.table,
            sources.cards,
            &search.lines,
            sources.jira_signed_in,
        );
        let steps = Steps::take(ctx);
        let id = Id::unique("prw-search");
        let area =
            Modal::default_area(id).anchor(Align2::CENTER_TOP, Vec2::new(0.0, theme::SEARCH_TOP));
        let modal = Modal::new(id)
            .area(area)
            .show(ctx, |ui| search.body(ui, &findable, sources, steps));
        let close = modal.should_close();
        match modal.inner {
            Some(found) => {
                *slot = None;
                Some(found)
            }
            None => {
                if close {
                    *slot = None;
                }
                None
            }
        }
    }

    /// Asks for the tickets when they are wanted, and takes the answer when it has come.
    fn poll(&mut self, prw: &dyn Prw, jira_signed_in: bool) {
        let wanted = jira_signed_in && self.scope.holds(FoundKind::Tickets);
        if wanted && matches!(self.tickets, Reading::Wanted) {
            self.tickets = Reading::Waiting(prw.tickets());
        }
        let Reading::Waiting(answer) = &self.tickets else {
            return;
        };
        match answer.try_recv() {
            Ok(Ok(lines)) => {
                self.lines = lines;
                self.tickets = Reading::Done;
            }
            Ok(Err(why)) => self.tickets = Reading::Failed(why),
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                self.tickets = Reading::Failed("the read ended without an answer".into());
            }
        }
    }

    /// The field, then the groups. The find that was picked, when Enter or a click gave one.
    fn body(
        &mut self,
        ui: &mut Ui,
        findable: &Findable,
        sources: &Sources,
        steps: Steps,
    ) -> Option<Found> {
        let t = theme::tokens(ui.ctx());
        ui.set_width(theme::SEARCH_WIDTH);
        let field = ui.add(
            TextEdit::singleline(&mut self.query)
                .hint_text(self.scope.hint(sources.jira_signed_in))
                .desired_width(f32::INFINITY),
        );
        if std::mem::take(&mut self.fresh) {
            field.request_focus();
        }
        if field.changed() {
            self.picked = 0;
        }
        let groups = findable.find(&self.query, self.scope);
        let finds: Vec<&Found> = groups
            .iter()
            .flat_map(|(_, found)| found.iter().copied())
            .collect();
        self.step(steps, finds.len());
        ui.add_space(theme::SECTION_GAP);
        let mut pick = None;
        if finds.is_empty() && !self.is_reading() {
            ui.label(RichText::new("Nothing found.").color(t.muted));
        }
        ScrollArea::vertical()
            .max_height(theme::DIALOG_LIST)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                let mut at = 0;
                for (kind, found) in &groups {
                    ui.label(
                        RichText::new(kind.title())
                            .font(theme::semibold(theme::SMALL))
                            .color(t.muted),
                    );
                    for one in found {
                        let row = Self::row(ui, one, sources.table, at == self.picked);
                        if steps.moved() && at == self.picked {
                            row.scroll_to_me(None);
                        }
                        if row.clicked() {
                            pick = Some((*one).clone());
                        }
                        at += 1;
                    }
                    ui.add_space(theme::ROW_GAP);
                }
            });
        self.say_tickets(ui);
        if steps.enter && pick.is_none() {
            pick = finds.get(self.picked).map(|found| (*found).clone());
        }
        pick
    }

    /// Moves the pick with Up and Down over `count` finds, round the ends, and keeps it among them.
    fn step(&mut self, steps: Steps, count: usize) {
        if count == 0 {
            self.picked = 0;
        } else if steps.down {
            self.picked = (self.picked + 1) % count;
        } else if steps.up {
            self.picked = (self.picked + count - 1) % count;
        } else {
            self.picked = self.picked.min(count - 1);
        }
    }

    /// The line under the list while the tickets are read, or when they could not be.
    fn say_tickets(&self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        match &self.tickets {
            Reading::Waiting(_) => Settings::busy(ui, "Reading your tickets…"),
            Reading::Failed(why) => {
                ui.label(RichText::new(format!("Tickets: {why}")).color(t.red));
            }
            Reading::Wanted | Reading::Done => {}
        }
    }

    /// One find: its name at the left, its note (an action's key, a PR's repo) at the right. The picked one is marked.
    fn row(ui: &mut Ui, found: &Found, table: &KeyTable, picked: bool) -> Response {
        let t = theme::tokens(ui.ctx());
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), theme::ROW), Sense::click());
        let name = found.name();
        response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, name.as_str()));
        if picked {
            ui.painter().rect_filled(rect, theme::corner(), t.selected);
        } else if response.hovered() {
            ui.painter().rect_filled(rect, theme::corner(), t.hover);
        }
        let note = Self::note(ui, found, table);
        let note = ui
            .painter()
            .layout_no_wrap(note, theme::regular(theme::SMALL), t.muted);
        let room = rect.width() - note.size().x - theme::PAD - theme::PAD - theme::ROW_GAP;
        let words = widgets::truncated(ui, &name, theme::regular(theme::BODY), t.text, room);
        let left = Pos2::new(rect.left() + theme::PAD, rect.center().y);
        let left = Align2::LEFT_CENTER.anchor_size(left, words.size()).min;
        ui.painter().galley(left, words, t.text);
        let right = Pos2::new(rect.right() - theme::PAD, rect.center().y);
        let right = Align2::RIGHT_CENTER.anchor_size(right, note.size()).min;
        ui.painter().galley(right, note, t.muted);
        response
    }

    /// What stands at the right of a find: an action's key as the system writes it, a PR's repo, else nothing.
    fn note(ui: &Ui, found: &Found, table: &KeyTable) -> String {
        match found {
            Found::Action(act) => table
                .key_of(*act)
                .map(|key| ui.ctx().format_shortcut(&key))
                .unwrap_or_default(),
            Found::Pr { repo, .. } => repo.clone(),
            Found::Setting(_) | Found::Ticket(_) => String::new(),
        }
    }
}
