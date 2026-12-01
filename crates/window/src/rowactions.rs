use crate::chatstate::ChatUse;
use crate::inplace::InPlace;
use crate::pending::Pending;
use crate::prw::{CardAction, TicketPress};
use crate::sessions::Watch;
use crate::tickets::{MoveAsk, RowButton, TicketRow};
use eframe::egui::{self, Response, Sense, Ui};
use prw_ui::chatbutton::ChatButton;
use prw_ui::icons::Icon;
use prw_ui::theme;
use prw_ui::widgets;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    Main,
    Word,
    Chip,
    Icon(Icon),
    Chat { words: bool, unread: bool },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Show {
    Stages(String),
    Pr(String),
    Expand(String),
    Chat(ChatUse),
    Ask(ChatUse, String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Does {
    Show(Show),
    Send(CardAction),
    AskStart,
    Open(String),
    Watch(Watch),
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Act<'a> {
    View(View),
    Send(TicketPress),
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
    pub fn show(&self, ui: &mut Ui, pending: &Pending) -> bool {
        let place = self.place(pending);
        if place.as_ref().is_some_and(|place| place.draw(ui)) {
            return false;
        }
        let response = match self.weight {
            Weight::Main => widgets::main_button(ui, self.label),
            Weight::Word => widgets::link(ui, self.label, false),
            Weight::Chip => Self::chip(ui, self.label),
            Weight::Icon(icon) => widgets::icon_button(ui, icon, self.label, false),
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
            response.on_hover_text(self.hover)
        };
        if let Some(place) = place {
            place.reason(ui);
        }
        response.clicked()
    }

    fn place<'p>(&self, pending: &'p Pending) -> Option<InPlace<'p>> {
        let press = match &self.act {
            Act::Send(press) => press.clone(),
            Act::AskStart => TicketPress::Start { full: None },
            Act::View(_) | Act::Open(_) | Act::Watch(_) => return None,
        };
        Some(InPlace::at(pending, press.control(), self.key.to_string()))
    }

    pub fn does(&self) -> Does {
        let key = || self.key.to_string();
        match &self.act {
            Act::View(View::Stages) => Does::Show(Show::Stages(key())),
            Act::View(View::Chat) => Does::Show(Show::Chat(ChatUse::ticket(self.key))),
            Act::View(View::Expand) => Does::Show(Show::Expand(key())),
            Act::Send(press) => self.sent(press.clone()),
            Act::AskStart => Does::AskStart,
            Act::Open(url) => Does::Open(url.to_string()),
            Act::Watch(session) => Does::Watch((*session).clone()),
        }
    }

    #[must_use]
    pub fn worded(&self) -> Self {
        let mut action = self.clone();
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
            version: self.version.to_string(),
            press,
        })
    }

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

    fn moves(&self, ask: &'a MoveAsk, href: &'a str) -> [RowAction<'a>; 2] {
        let answer = |yes| {
            Act::Send(TicketPress::JiraMove {
                point: ask.point.clone(),
                yes,
            })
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
            "",
            Weight::Chat {
                words: false,
                unread: false,
            },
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

    fn act(&self, button: &'a RowButton) -> Option<RowAction<'a>> {
        let (_, weight, act) = ACTS.iter().find(|(act, ..)| *act == button.act)?;
        Some(self.hovering(&button.label, &button.title, *weight, act(button)?))
    }
}

type Doing = for<'a> fn(&'a RowButton) -> Option<Act<'a>>;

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

pub struct RowActions;

impl RowActions {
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
