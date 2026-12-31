use crate::app::App;
use crate::ask::Ask;
use crate::chatstate::ChatUse;
use crate::expand::ExpandView;
use crate::inplace::InPlace;
use crate::pane::Pane;
use crate::pending::Pending;
use crate::prw::{CardAction, TicketPress};
use crate::sessions::Watch;
use crate::stages::{StagesView, TICKET};
use crate::ticketpress::TicketPressUi;
use crate::tickets::{MoveAsk, RowButton, TicketRow};
use eframe::egui::{self, Response, RichText, Sense, Ui};
use prw_types::StateVersion;
use prw_ui::chatbutton::ChatButton;
use prw_ui::controls;
use prw_ui::icons::Icon;
use prw_ui::parts::text_width;
use prw_ui::splitrow::SplitRow;
use prw_ui::theme;
use prw_ui::widgets::{self, IconSlot};

pub fn stop_confirm(row: &TicketRow, version: StateVersion) -> Option<Ask> {
    let ask = row.stop_ask.as_ref()?;
    let action = CardAction::Ticket {
        key: row.key.clone(),
        version: Some(version),
        press: TicketPress::Stop,
    };
    Some(Ask::new(&ask.title, &ask.sub, "Stop", action))
}

pub fn stages_button(ui: &mut Ui, tip: &str) -> Response {
    let t = theme::tokens(ui.ctx());
    let response = controls::hand_button(ui, RichText::new("Stages").color(t.text));
    widgets::tooltip(response, tip)
}

pub fn detail_button(ui: &mut Ui, key: &str) -> Response {
    let slot = allocate_detail(ui, key);
    paint_detail(ui, slot, key, true)
}

pub fn allocate_detail(ui: &mut Ui, key: &str) -> IconSlot {
    let name = format!("Open Detail for {key}");
    IconSlot::allocate(ui, &name, theme::ICON_BUTTON)
}

pub fn paint_detail(ui: &mut Ui, slot: IconSlot, key: &str, shown: bool) -> Response {
    let name = format!("Open Detail for {key}");
    slot.paint(ui, Icon::Detail, &name, false, shown)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    Main,
    Word,
    Danger,
    Chat { words: bool, unread: bool },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Show {
    Stages(String),
    Pr(String),
    Expand(String),
    Chat(ChatUse),
    Ask(ChatUse, String),
    Mine(String),
    OpenPr(String),
    Detail,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Does {
    Show(Show),
    Send(CardAction),
    AskStart,
    AskClaim,
    AskStop,
    Open(String),
    Watch(Watch),
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Act<'a> {
    Chat,
    Send(TicketPress),
    AskStart,
    AskClaim,
    AskStop,
    Open(&'a str),
    Watch(&'a Watch),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowAction<'a> {
    pub label: &'a str,
    pub hover: &'a str,
    pub weight: Weight,
    key: &'a str,
    version: StateVersion,
    act: Act<'a>,
    promote: bool,
}

impl RowAction<'_> {
    pub fn show(&self, ui: &mut Ui, pending: &Pending) -> bool {
        let place = self.place(pending);
        if place.as_ref().is_some_and(|place| place.draw(ui)) {
            return false;
        }
        let response = match self.weight {
            Weight::Main => widgets::main_button(ui, self.label),
            Weight::Word => widgets::link(ui, self.label, false),
            Weight::Danger => widgets::stop_link(ui, self.label),
            Weight::Chat { words, unread } => ChatButton {
                about: self.key,
                words,
                unread,
            }
            .show(ui),
        };
        let response = if self.hover.is_empty() {
            response
        } else {
            widgets::tooltip(response, self.hover)
        };
        if let Some(place) = place {
            place.reason(ui);
        }
        response.clicked()
    }

    pub fn is_chat(&self) -> bool {
        matches!(self.weight, Weight::Chat { .. })
    }

    pub fn bare_chat(&self) -> Option<ChatButton<'_>> {
        match self.weight {
            Weight::Chat {
                words: false,
                unread,
            } => Some(ChatButton {
                about: self.key,
                words: false,
                unread,
            }),
            Weight::Main | Weight::Word | Weight::Danger | Weight::Chat { words: true, .. } => None,
        }
    }

    pub fn width(&self, ui: &Ui) -> f32 {
        match self.weight {
            Weight::Main => SplitRow::main_button_w(ui, self.label),
            Weight::Word | Weight::Danger => SplitRow::link_w(ui, self.label, false),
            Weight::Chat { words: false, .. } => SplitRow::icon_button_w(),
            Weight::Chat { words: true, .. } => SplitRow::button_w(ui, "Chat", true),
        }
    }

    fn place<'p>(&self, pending: &'p Pending) -> Option<InPlace<'p>> {
        let press = match &self.act {
            Act::Send(press) => press.clone(),
            Act::AskStart => TicketPress::Start { full: None },
            Act::AskClaim => TicketPress::Unclaim,
            Act::AskStop => TicketPress::Stop,
            Act::Chat | Act::Open(_) | Act::Watch(_) => return None,
        };
        Some(InPlace::at(
            pending,
            TicketPressUi::control(&press),
            self.key.to_string(),
        ))
    }

    pub fn is_stop(&self) -> bool {
        matches!(self.act, Act::AskStop)
    }

    pub fn does(&self) -> Does {
        match &self.act {
            Act::Chat => Does::Show(Show::Chat(ChatUse::ticket(self.key))),
            Act::Send(press) => self.sent(press.clone()),
            Act::AskStart => Does::AskStart,
            Act::AskClaim => Does::AskClaim,
            Act::AskStop => Does::AskStop,
            Act::Open(url) => Does::Open(url.to_string()),
            Act::Watch(session) => Does::Watch((*session).clone()),
        }
    }

    #[must_use]
    pub fn worded(&self) -> Self {
        let mut action = self.clone();
        if action.promote {
            action.weight = Weight::Main;
        }
        if let Weight::Chat { unread, .. } = action.weight {
            action.weight = Weight::Chat {
                words: true,
                unread,
            };
        }
        action
    }

    pub fn unread(&mut self) {
        if let Weight::Chat { words, .. } = self.weight {
            self.weight = Weight::Chat {
                words,
                unread: true,
            };
        }
    }

    fn sent(&self, press: TicketPress) -> Does {
        Does::Send(CardAction::Ticket {
            key: self.key.to_string(),
            version: Some(self.version),
            press,
        })
    }

    pub fn chip(ui: &mut Ui, label: &str) -> Response {
        let width = Self::chip_width(ui, label);
        Self::chip_in(ui, label, width)
    }

    pub fn chip_width(ui: &Ui, label: &str) -> f32 {
        let font = theme::regular(theme::CHIP_TEXT);
        text_width(ui.ctx(), label, font) + theme::WIDE_GAP * 2.0
    }

    pub fn chip_in(ui: &mut Ui, label: &str, width: f32) -> Response {
        let size = egui::vec2(width, theme::KIT_CHIP_SIZE.y);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        widgets::chip(ui, rect, label)
    }
}

struct Of<'a> {
    key: &'a str,
    version: StateVersion,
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
            promote: false,
        }
    }

    fn moves(&self, ask: &'a MoveAsk, href: &'a str, stuck: bool) -> [RowAction<'a>; 2] {
        let answer = |yes| {
            Act::Send(TicketPress::JiraMove {
                point: ask.point.clone(),
                yes,
            })
        };
        if ask.note {
            [
                self.action("Write the note", Weight::Main, Act::Open(href)),
                self.action("Skip the note", Weight::Word, answer(true)),
            ]
        } else if stuck {
            [
                self.action("Open in Jira", Weight::Main, Act::Open(href)),
                self.action("Not now", Weight::Word, answer(false)),
            ]
        } else {
            [
                self.action(
                    if ask.carry { "Close" } else { "Move" },
                    Weight::Main,
                    answer(true),
                ),
                self.action("Not now", Weight::Word, answer(false)),
            ]
        }
    }

    fn chat(&self) -> RowAction<'a> {
        let weight = Weight::Chat {
            words: false,
            unread: false,
        };
        self.action("Chat", weight, Act::Chat)
    }

    fn act(&self, button: &'a RowButton) -> Option<RowAction<'a>> {
        let (_, weight, act) = ACTS.iter().find(|(act, ..)| *act == button.act)?;
        let demoted = button.act == "start" && button.primary == Some(false);
        let weight = if demoted { Weight::Word } else { *weight };
        let mut action = self.hovering(&button.label, &button.title, weight, act(button)?);
        action.promote = demoted;
        Some(action)
    }
}

type Doing = for<'a> fn(&'a RowButton) -> Option<Act<'a>>;

const ACTS: [(&str, Weight, Doing); 6] = [
    ("build", Weight::Main, |_| {
        Some(Act::Send(TicketPress::Build))
    }),
    ("start", Weight::Main, |button| {
        Some(if button.label.starts_with("Start") {
            Act::AskStart
        } else {
            Act::Send(TicketPress::Start { full: None })
        })
    }),
    ("unblock", Weight::Main, |_| {
        Some(Act::Send(TicketPress::Unblock))
    }),
    ("unclaim", Weight::Danger, |_| Some(Act::AskClaim)),
    ("mine", Weight::Word, |_| Some(Act::Send(TicketPress::Mine))),
    ("term", Weight::Word, |button| {
        button.session.as_ref().map(Act::Watch)
    }),
];

pub struct RowActions;

impl RowActions {
    pub fn of(row: &TicketRow, version: StateVersion) -> Vec<RowAction<'_>> {
        let of = Of {
            key: &row.key,
            version,
        };
        let mut actions = Vec::new();
        if let Some(line) = &row.jira {
            if let Some(ask) = &line.ask {
                actions.extend(of.moves(ask, line.href.as_deref().unwrap_or_default(), line.stuck));
            }
        }
        actions.extend(row.button.iter().chain(&row.menu).filter_map(|b| of.act(b)));
        let show_stop = row.stop
            && row.stop_ask.is_some()
            && (row.now.as_ref().is_some_and(|now| now.kind == "ended")
                || row.stage.as_ref().is_some_and(|stage| stage.parked));
        if show_stop {
            actions.push(of.action("Stop", Weight::Danger, Act::AskStop));
        }
        actions.push(of.chat());
        let mut boxed = false;
        for action in &mut actions {
            if action.weight == Weight::Main {
                if boxed {
                    action.weight = Weight::Word;
                }
                boxed = true;
            }
        }
        let mut promoted = boxed;
        for action in &mut actions {
            if action.promote {
                if promoted {
                    action.promote = false;
                }
                promoted = true;
            }
        }
        actions
    }
}

impl Show {
    pub fn follow(self, app: &mut App) {
        match self {
            Show::Stages(key) => {
                app.state.expand = None;
                app.state.stages = Some(StagesView::open(&*app.prw, format!("{TICKET}{key}")));
            }
            Show::Pr(key) => {
                app.state.expand = None;
                app.state.stages = Some(StagesView::open(&*app.prw, key));
            }
            Show::Expand(key) => {
                app.state.stages = None;
                app.state.expand = Some(ExpandView::open(&*app.prw, key));
            }
            Show::Chat(using) => Self::open_ticket_chat(app, using, None),
            Show::Ask(using, row) => Self::open_ticket_chat(app, using, Some(row)),
            Show::Mine(key) => app.show_mine(key),
            Show::OpenPr(key) => app.open_pr(key),
            Show::Detail => app.focus_pane(Pane::Detail),
        }
    }

    fn open_ticket_chat(app: &mut App, using: ChatUse, quote: Option<String>) {
        if let Some(key) = using.args["key"].as_str() {
            app.state.tickets.chats.look(key);
        }
        app.state.tickets.chats.refresh();
        app.open_chat(using);
        if let (Some(row), Some(chat)) = (quote, app.state.chats.current_mut()) {
            chat.input.quote(&row);
        }
    }
}
