// The buttons of a My tickets row, by weight. `prw` gives a row its button (Start, Resume or Give back), its ⋯ menu (Start in
// my session, Open terminal) and the Jira move it asks of you; this turns them into the list the window draws, in the order
// they stand. A view has one main action, a green box; the lesser ones are blue words. The window never decides what a
// button is for: `prw` names the act, and the table below says how heavy it is and what pressing it does.
use crate::prw::{CardAction, TicketPress};
use crate::sessions::Watch;
use crate::tickets::{MoveAsk, RowButton, TicketRow};
use eframe::egui::{self, Response, Sense, Ui};
use prw_ui::icons::Icon;
use prw_ui::theme;
use prw_ui::widgets;

/// How a button looks: the one green box of a row, blue words, the tinted chip of Stages, or an icon alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    Main,
    Word,
    /// Blue words on a blue wash: Stages (DECISIONS "The state map's button is called "Stages" everywhere").
    Chip,
    /// A known symbol with its name for hover text and a screen reader: Expand (DECISIONS "A known symbol replaces a button's
    /// word only with a hover text and an aria-label").
    Icon(Icon),
}

/// A view the window opens over itself for a ticket.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Show {
    /// The ticket's Stages map (for a story, its subtasks'), by the ticket's key.
    Stages(String),
    /// A PR's Stages map, by the PR's key (`repo#number`): the chip of its card on My PRs.
    Pr(String),
    /// The whole ticket in a dialog, by its key.
    Expand(String),
    /// The ticket's own chat, in the Chat pane, by its key.
    Chat(String),
}

/// What pressing a button does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Does {
    /// Opens a view of the ticket over the window.
    Show(Show),
    /// Sends the press to `prw`.
    Send(CardAction),
    /// Start asks how far PR Watch goes first, in its dialog.
    AskStart,
    /// Opens a page in the browser (the For QA note in Jira).
    Open(String),
    /// Open terminal: shows the screen of your session on the ticket in the Sessions pane.
    Watch(Watch),
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Act<'a> {
    View(View),
    Send(TicketPress),
    Move { point: &'a str, yes: bool },
    AskStart,
    Open(&'a str),
    Watch(&'a Watch),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum View {
    Stages,
    Chat,
    Expand,
}

/// One button of a row: its words, what it says under the pointer, its weight and what it does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowAction<'a> {
    pub label: &'a str,
    pub hover: &'a str,
    pub weight: Weight,
    key: &'a str,
    version: &'a str,
    act: Act<'a>,
}

impl RowAction<'_> {
    /// Draws the button in its weight: the green box or the blue words, with its hover text. The response is its click.
    pub fn show(&self, ui: &mut Ui) -> Response {
        let response = match self.weight {
            Weight::Main => widgets::main_button(ui, self.label),
            Weight::Word => widgets::link(ui, self.label, false),
            Weight::Chip => Self::chip(ui, self.label),
            Weight::Icon(icon) => widgets::icon_button(ui, icon, self.label, false),
        };
        if self.hover.is_empty() {
            response
        } else {
            response.on_hover_text(self.hover)
        }
    }

    pub fn does(&self) -> Does {
        let key = || self.key.to_string();
        match &self.act {
            Act::View(View::Stages) => Does::Show(Show::Stages(key())),
            Act::View(View::Chat) => Does::Show(Show::Chat(key())),
            Act::View(View::Expand) => Does::Show(Show::Expand(key())),
            Act::Send(press) => self.sent(press.clone()),
            Act::Move { point, yes } => self.sent(TicketPress::JiraMove {
                point: point.to_string(),
                yes: *yes,
            }),
            Act::AskStart => Does::AskStart,
            Act::Open(url) => Does::Open(url.to_string()),
            Act::Watch(session) => Does::Watch((*session).clone()),
        }
    }

    pub fn is_chat(&self) -> bool {
        self.act == Act::View(View::Chat)
    }

    fn sent(&self, press: TicketPress) -> Does {
        Does::Send(CardAction::Ticket {
            key: self.key.to_string(),
            version: self.version.to_string(),
            press,
        })
    }

    /// The tinted chip as wide as its words: blue on a blue wash.
    pub fn chip(ui: &mut Ui, label: &str) -> Response {
        let t = theme::tokens(ui.ctx());
        let words = ui.painter().layout_no_wrap(
            label.to_string(),
            theme::regular(theme::CHIP_TEXT),
            t.blue,
        );
        let size = egui::vec2(
            words.size().x + theme::WIDE_GAP * 2.0,
            theme::KIT_CHIP_SIZE.y,
        );
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        widgets::chip(ui, rect, label)
    }
}

/// The ticket a press is for: the row's key and its kept step's version.
struct Of<'a> {
    key: &'a str,
    version: &'a str,
}

impl<'a> Of<'a> {
    fn action(&self, label: &'a str, weight: Weight, act: Act<'a>) -> RowAction<'a> {
        self.hovering(label, "", weight, act)
    }

    fn hovering(
        &self,
        label: &'a str,
        hover: &'a str,
        weight: Weight,
        act: Act<'a>,
    ) -> RowAction<'a> {
        RowAction {
            label,
            hover,
            weight,
            key: self.key,
            version: self.version,
            act,
        }
    }

    /// The two buttons that answer the Jira move `prw` asks: Move and Not now, or, with the For QA note still empty, a
    /// link to write it and "It needs none".
    fn moves(&self, ask: &'a MoveAsk, href: &'a str) -> [RowAction<'a>; 2] {
        let answer = |yes| Act::Move {
            point: &ask.point,
            yes,
        };
        if ask.note {
            [
                self.action("Write the note", Weight::Main, Act::Open(href)),
                self.action("It needs none", Weight::Word, answer(true)),
            ]
        } else {
            [
                self.action("Move", Weight::Main, answer(true)),
                self.action("Not now", Weight::Word, answer(false)),
            ]
        }
    }

    /// The views of the ticket, which every row has: Stages while `prw` keeps a step for it (`mapped`), the chip of the
    /// row's right end, then Chat (the ticket's own chat, for every ticket) and Expand, the icon at its very end.
    fn views(&self, mapped: bool) -> Vec<RowAction<'a>> {
        let show =
            |label, hover, weight, view| self.hovering(label, hover, weight, Act::View(view));
        let mut views = Vec::new();
        if mapped {
            views.push(show(
                "Stages",
                "Where this ticket is: its steps, Reading to Done",
                Weight::Chip,
                View::Stages,
            ));
        }
        views.push(show(
            "Chat",
            "Chat about this ticket",
            Weight::Word,
            View::Chat,
        ));
        views.push(show(
            "Expand ticket",
            "",
            Weight::Icon(Icon::Expand),
            View::Expand,
        ));
        views
    }

    /// The button of a row's `button` or `menu`, none for an act the window does not draw, or one with nothing to do.
    fn act(&self, button: &'a RowButton) -> Option<RowAction<'a>> {
        let (_, weight, act) = ACTS.iter().find(|(act, ..)| *act == button.act)?;
        Some(self.hovering(&button.label, &button.title, *weight, act(button)?))
    }
}

type Doing = for<'a> fn(&'a RowButton) -> Option<Act<'a>>;

/// The acts `prw` gives a row's button or menu: how heavy each is and what pressing it does. Start asks first, and
/// Resume, its counterpart on a stopped ticket, presses at once. Open terminal (`term`) shows the session `prw` names, and
/// is left out when it names none. An act that is not here is left out.
const ACTS: [(&str, Weight, Doing); 5] = [
    ("build", Weight::Main, |_| {
        Some(Act::Send(TicketPress::Build))
    }),
    ("start", Weight::Main, |button| {
        Some(if button.label == "Start" {
            Act::AskStart
        } else {
            Act::Send(TicketPress::Start { full: None })
        })
    }),
    ("unclaim", Weight::Word, |_| {
        Some(Act::Send(TicketPress::Unclaim))
    }),
    ("mine", Weight::Word, |_| Some(Act::Send(TicketPress::Mine))),
    ("term", Weight::Word, |button| {
        button.session.as_ref().map(Act::Watch)
    }),
];

/// The buttons of one row.
pub struct RowActions;

impl RowActions {
    /// The buttons of `row`, in the order they stand: the Jira move asked of you, then its button, then its menu.
    /// `version` is the row's kept step's, which a press sends. A row has one green box at most: the first keeps it and
    /// each later one is blue words.
    pub fn of<'a>(row: &'a TicketRow, version: &'a str) -> Vec<RowAction<'a>> {
        let of = Of {
            key: &row.key,
            version,
        };
        let mut actions = Vec::new();
        if let Some(line) = &row.jira {
            if let Some(ask) = &line.ask {
                actions.extend(of.moves(ask, &line.href));
            }
        }
        actions.extend(row.button.iter().chain(&row.menu).filter_map(|b| of.act(b)));
        actions.extend(of.views(row.map));
        let mut boxed = false;
        for action in &mut actions {
            if action.weight == Weight::Main {
                if boxed {
                    action.weight = Weight::Word;
                }
                boxed = true;
            }
        }
        actions
    }
}
