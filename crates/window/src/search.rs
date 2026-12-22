use crate::keys::{Act, KeyTable, TabNames};
use crate::longlist::LongList;
use crate::myprs::{Card, MyPrs};
use crate::pane::Pane;
use crate::prw::Prw;
use crate::settings::{Section, Settings};
use crate::ticketlist::TicketsState;
use crate::tickets::{TicketLine, Tickets, TicketsRead};
use eframe::egui::{
    self, Align2, Galley, Id, IdSalt, Key, Modal, Modifiers, Pos2, Response, RichText, Sense,
    TextEdit, TextStyle, Ui, Vec2, WidgetInfo,
};
use prw_ui::dialog::Dialog;
use prw_ui::nameandnote::NameAndNote;
use prw_ui::{theme, widgets};
use std::sync::Arc;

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

    fn place(self) -> &'static str {
        match self {
            FoundKind::Actions => "actions",
            FoundKind::Settings => "settings",
            FoundKind::Prs => "your PRs",
            FoundKind::Tickets => "your tickets",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            FoundKind::Actions => "Actions",
            FoundKind::Settings => "Settings",
            FoundKind::Prs => "PRs",
            FoundKind::Tickets => "Tickets",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    Action(Act),
    Setting(Section),
    Pr {
        key: String,
        number: prw_types::PrNumber,
        title: String,
        repo: String,
    },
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

    fn name(&self, tabs: &TabNames) -> String {
        match self {
            Found::Action(act) => act.label(tabs),
            Found::Setting(section) => section.label().into(),
            Found::Pr { number, title, .. } => format!("#{number} {title}"),
            Found::Ticket(line) => format!("{} {}", line.key, line.title),
        }
    }
}

#[derive(Debug)]
pub struct Find {
    found: Found,
    name: String,
    text: String,
}

impl Find {
    fn of(found: Found, tabs: &TabNames) -> Self {
        let name = found.name(tabs);
        let text = match &found {
            Found::Pr { repo, .. } => format!("{name} {repo}").to_lowercase(),
            Found::Setting(section) => {
                let extra = section.search_words();
                if extra.is_empty() {
                    name.to_lowercase()
                } else {
                    format!("{name} {extra}").to_lowercase()
                }
            }
            Found::Action(_) | Found::Ticket(_) => name.to_lowercase(),
        };
        Find { found, name, text }
    }

    pub fn name(&self) -> &str {
        &self.name
    }
}

impl PartialEq<Found> for Find {
    fn eq(&self, other: &Found) -> bool {
        self.found == *other
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    All,
    Work,
    Prs,
    Settings,
}

impl Scope {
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

pub struct Findable {
    rows: Vec<Find>,
}

impl Findable {
    pub fn of(
        table: &KeyTable,
        tabs: &TabNames,
        cards: &[Card],
        tickets: &[TicketLine],
        jira_signed_in: bool,
    ) -> Self {
        let actions = table
            .acts()
            .filter(|act| !act.opens_search())
            .chain(std::iter::once(Act::Ask))
            .map(Found::Action);
        let settings = Section::visible().iter().copied().map(Found::Setting);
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
            .map(|found| Find::of(found, tabs))
            .collect();
        Findable { rows }
    }

    pub fn find(&self, query: &str, scope: Scope) -> Vec<(FoundKind, Vec<&Find>)> {
        let query = query.to_lowercase();
        let words: Vec<&str> = query.split_whitespace().collect();
        FoundKind::ALL
            .into_iter()
            .filter(|kind| scope.holds(*kind))
            .filter_map(|kind| {
                let found: Vec<&Find> = self
                    .rows
                    .iter()
                    .filter(|find| {
                        find.found.kind() == kind
                            && words.iter().all(|word| find.text.contains(word))
                    })
                    .collect();
                (!found.is_empty()).then_some((kind, found))
            })
            .collect()
    }
}

pub struct Sources<'a> {
    pub table: &'a KeyTable,
    pub tabs: TabNames,
    pub cards: Option<&'a [Card]>,
    pub cards_version: Option<f64>,
    pub jira_signed_in: bool,
}

impl<'a> Sources<'a> {
    pub fn new(
        table: &'a KeyTable,
        tabs: TabNames,
        my_prs: Option<&'a MyPrs>,
        cards_version: Option<f64>,
        jira_signed_in: bool,
    ) -> Self {
        Sources {
            table,
            tabs,
            cards: my_prs.map(|data| &data.band.cards[..]),
            cards_version,
            jira_signed_in,
        }
    }

    fn has_read(&self, kind: FoundKind, tickets: &TicketsState) -> bool {
        match kind {
            FoundKind::Actions | FoundKind::Settings => true,
            FoundKind::Prs => self.cards.is_some(),
            FoundKind::Tickets => self.jira_signed_in && tickets.answer.is_some(),
        }
    }

    fn nothing_found(&self, scope: Scope, tickets: &TicketsState) -> String {
        let places: Vec<&str> = FoundKind::ALL
            .into_iter()
            .filter(|kind| scope.holds(*kind) && self.has_read(*kind, tickets))
            .map(FoundKind::place)
            .collect();
        match places.split_last() {
            None => "Your PRs are not read yet.".into(),
            Some((only, [])) => format!("Nothing found in {only}."),
            Some((last, rest)) => format!("Nothing found in {} and {last}.", rest.join(", ")),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
struct FindableKey {
    cards: Option<f64>,
    jira_signed_in: bool,
    tickets_version: u64,
    has_tickets: bool,
    tabs: TabNames,
}

impl FindableKey {
    fn of(sources: &Sources, tickets: &TicketsState) -> Self {
        FindableKey {
            cards: sources.cards_version,
            jira_signed_in: sources.jira_signed_in,
            tickets_version: tickets.version(),
            has_tickets: tickets.answer.is_some(),
            tabs: sources.tabs,
        }
    }
}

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

enum TicketsLine {
    Nothing,
    Reading,
    Failed(Arc<Galley>),
}

impl TicketsLine {
    fn of(ui: &Ui, wanted: bool, tickets: &TicketsState) -> Self {
        if !wanted || tickets.answer.is_some() {
            return TicketsLine::Nothing;
        }
        if tickets.is_reading() {
            return TicketsLine::Reading;
        }
        tickets
            .failed
            .as_deref()
            .map_or(TicketsLine::Nothing, |why| {
                TicketsLine::Failed(ui.painter().layout(
                    format!("Tickets: {why}"),
                    TextStyle::Body.resolve(ui.style()),
                    theme::tokens(ui.ctx()).red,
                    ui.available_width(),
                ))
            })
    }

    fn height(&self, ui: &Ui) -> f32 {
        let line = match self {
            TicketsLine::Nothing => return 0.0,
            TicketsLine::Reading => ui.spacing().interact_size.y,
            TicketsLine::Failed(words) => words.size().y,
        };
        ui.spacing().item_spacing.y + line
    }

    fn show(self, ui: &mut Ui) {
        match self {
            TicketsLine::Nothing => {}
            TicketsLine::Reading => Settings::busy(ui, "Reading your tickets…"),
            TicketsLine::Failed(words) => {
                ui.label(words);
            }
        }
    }
}

pub struct Search {
    pub query: String,
    pub scope: Scope,
    pub picked: usize,
    findable: Option<(FindableKey, Findable)>,
    fresh: bool,
}

impl Search {
    pub fn new(scope: Scope) -> Self {
        Search {
            query: String::new(),
            scope,
            picked: 0,
            findable: None,
            fresh: true,
        }
    }

    pub fn show(
        ctx: &egui::Context,
        slot: &mut Option<Search>,
        sources: &Sources,
        tickets: &mut TicketsState,
        prw: &dyn Prw,
    ) -> Option<Found> {
        crate::profile_fn!();
        let search = slot.as_mut()?;
        search.ensure_tickets(tickets, prw, sources.jira_signed_in);
        let key = FindableKey::of(sources, tickets);
        let findable = match search.findable.take() {
            Some((kept, findable)) if kept == key => findable,
            _ => {
                let lines = tickets
                    .answer
                    .as_ref()
                    .map(Tickets::lines)
                    .unwrap_or_default();
                Findable::of(
                    sources.table,
                    &sources.tabs,
                    sources.cards.unwrap_or_default(),
                    &lines,
                    sources.jira_signed_in,
                )
            }
        };
        let steps = Steps::take(ctx);
        let id = Id::unique("prw-search");
        let area =
            Modal::default_area(id).anchor(Align2::CENTER_TOP, Vec2::new(0.0, theme::SEARCH_TOP));
        let modal = Dialog::modal(ctx, id).area(area).show(ctx, |ui| {
            search.body(ui, &findable, sources, tickets, steps)
        });
        let close = modal.should_close();
        if let Some(found) = modal.inner {
            *slot = None;
            Some(found)
        } else {
            if close {
                *slot = None;
            } else {
                search.findable = Some((key, findable));
            }
            None
        }
    }

    fn ensure_tickets(&self, tickets: &mut TicketsState, prw: &dyn Prw, jira_signed_in: bool) {
        let wanted = jira_signed_in && self.scope.holds(FoundKind::Tickets);
        if wanted && tickets.answer.is_none() && !tickets.is_reading() && tickets.failed.is_none() {
            tickets.read(prw, TicketsRead::Kept);
        }
    }

    fn body(
        &mut self,
        ui: &mut Ui,
        findable: &Findable,
        sources: &Sources,
        tickets: &TicketsState,
        steps: Steps,
    ) -> Option<Found> {
        let t = theme::tokens(ui.ctx());
        let max_w = Dialog::room(ui.ctx()).x.max(theme::MIN_DIALOG_WIDTH);
        ui.set_width(theme::SEARCH_WIDTH.min(max_w));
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
        let finds: Vec<&Find> = groups
            .iter()
            .flat_map(|(_, found)| found.iter().copied())
            .collect();
        self.step(steps, finds.len());
        ui.add_space(theme::SECTION_GAP);
        let wanted = sources.jira_signed_in && self.scope.holds(FoundKind::Tickets);
        let line = TicketsLine::of(ui, wanted, tickets);
        if finds.is_empty() && !matches!(line, TicketsLine::Reading) {
            ui.label(RichText::new(sources.nothing_found(self.scope, tickets)).color(t.muted));
        }
        let room = Self::list_room(ui, line.height(ui));
        let mut pick = self.list(ui, &groups, sources.table, steps, room);
        line.show(ui);
        if steps.enter && pick.is_none() {
            pick = finds.get(self.picked).map(|find| find.found.clone());
        }
        pick
    }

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

    fn list(
        &self,
        ui: &mut Ui,
        groups: &[(FoundKind, Vec<&Find>)],
        table: &KeyTable,
        steps: Steps,
        room: f32,
    ) -> Option<Found> {
        let t = theme::tokens(ui.ctx());
        let mut pick = None;
        LongList::area()
            .max_height(room)
            .min_scrolled_height(room)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                let mut first = 0;
                for (kind, found) in groups {
                    if first > 0 {
                        ui.add_space(theme::KIT_SECTION_GAP);
                    }
                    ui.label(
                        RichText::new(format!("{} · {}", kind.title(), found.len()))
                            .font(theme::semibold(theme::SMALL))
                            .color(t.muted),
                    );
                    let picked = self.picked.checked_sub(first);
                    let moved_to = picked.filter(|at| steps.moved() && *at < found.len());
                    LongList::new(("search", kind.title()), kind.title(), "hit")
                        .reveal(moved_to)
                        .show(ui, found.len(), IdSalt::new, |ui, at| {
                            let row = Self::row(ui, found[at], table, picked == Some(at));
                            if moved_to == Some(at) {
                                row.scroll_to_me(None);
                            }
                            if row.clicked() {
                                pick = Some(found[at].found.clone());
                            }
                        });
                    first += found.len();
                }
            });
        pick
    }

    fn list_room(ui: &Ui, under_it: f32) -> f32 {
        let foot = theme::dialog_frame(ui.style()).total_margin().bottom;
        let window = ui.ctx().content_rect().bottom();
        let to_the_edge = window - foot - under_it - ui.cursor().top();
        (to_the_edge - theme::SEARCH_TOP)
            .max(theme::DIALOG_LIST)
            .min(to_the_edge)
            .max(theme::NO_GAP)
    }

    fn row(ui: &mut Ui, find: &Find, table: &KeyTable, picked: bool) -> Response {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), theme::ROW), Sense::click());
        let name = find.name();
        response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, name));
        if picked {
            ui.painter()
                .add(prw_ui::widgets::picked_shape(t, rect, theme::corner()));
        } else if response.hovered() {
            ui.painter().rect_filled(rect, theme::corner(), t.hover);
        }
        let place = Self::note(ui, &find.found, table);
        let room = rect.width() - theme::PAD - theme::PAD - theme::ROW_GAP;
        let NameAndNote { name: words, note } = NameAndNote::fit(
            room,
            room / 3.0,
            |width| widgets::truncated(ui, name, theme::regular(theme::BODY), t.text, width),
            |width| {
                let font = theme::regular(theme::SMALL);
                widgets::truncated(ui, place.as_str(), font, t.muted, width)
            },
        );
        let cut = words.elided || note.elided;
        let left = Pos2::new(rect.left() + theme::PAD, rect.center().y);
        let left = Align2::LEFT_CENTER.anchor_size(left, words.size()).min;
        ui.painter().galley(left, words, t.text);
        let right = Pos2::new(rect.right() - theme::PAD, rect.center().y);
        let right = Align2::RIGHT_CENTER.anchor_size(right, note.size()).min;
        ui.painter().galley(right, note, t.muted);
        if cut {
            widgets::tooltip(response, format!("{name}\n{place}").trim_end())
        } else {
            response
        }
    }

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
