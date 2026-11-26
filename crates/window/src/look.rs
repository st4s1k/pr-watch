use crate::activity::ActivityGo;
use crate::activitypane::ActivityPane;
use crate::chatpane::{ChatGo, ChatPane};
use crate::detail::Detail;
use crate::draftpane::DraftPane;
use crate::errors::ErrorsAsk;
use crate::errorspane::ErrorsPane;
use crate::list::{List, ListAction};
use crate::logspane::{LogsGo, LogsPane};
use crate::pane::Pane;
use crate::prw::CardAction;
use crate::queuepane::{QueueGo, QueuePane};
use crate::recentpane::{RecentGo, RecentPane};
use crate::reviewspane::{ReviewsGo, ReviewsPane};
use crate::sessionspane::{SessionsGo, SessionsPane};
use crate::settings::{Settings, SettingsAsk};
use crate::sidebar::Sidebar;
use crate::state::State;
use crate::ticketlist::MyTickets;
use crate::tickets::TicketsRead;
use crate::tool::Tool;
#[cfg(feature = "dev")]
use crate::uikit::UiKit;
use crate::usagepane::{UsageGo, UsagePane};
use crate::welcome::{Go, WelcomePane};
use eframe::egui::{containers::Sides, Frame, Margin, Rect, RichText, Stroke, Ui};
use prw_ui::theme;
use std::borrow::Cow;
use std::collections::HashMap;

pub struct Look<'a> {
    pub state: &'a mut State,
    pub focused: &'a mut Option<Pane>,
    pub pane_rects: &'a mut HashMap<Pane, Rect>,
    pub action: Option<ListAction>,
    pub card_action: Option<CardAction>,
    pub settings_asks: Vec<SettingsAsk>,
    pub go: Option<Go>,
    pub tickets_read: Option<TicketsRead>,
    pub errors_ask: Option<ErrorsAsk>,
    pub activity_go: Option<ActivityGo>,
    pub logs_go: Option<LogsGo>,
    pub sessions_go: Option<SessionsGo>,
    pub reviews_go: Option<ReviewsGo>,
    pub queue_go: Option<QueueGo>,
    pub usage_go: Option<UsageGo>,
    pub recent_go: Option<RecentGo>,
    pub chat_go: Option<ChatGo>,
}

impl Look<'_> {
    pub fn tool_slot(&mut self, ui: &mut Ui, tool: Tool) {
        crate::profile_fn!();
        let pane = tool.pane();
        let title = match tool {
            Tool::Chat => Cow::Owned(self.state.chat.title()),
            Tool::Repos
            | Tool::Detail
            | Tool::ReviewQueue
            | Tool::Sessions
            | Tool::Logs
            | Tool::Activity
            | Tool::Errors
            | Tool::Recent => Cow::Borrowed(pane.title()),
        };
        Self::panel_title(ui, &title, |ui| self.title_controls(ui, tool));
        self.draw(ui, pane);
    }

    fn title_controls(&mut self, ui: &mut Ui, tool: Tool) {
        match tool {
            Tool::ReviewQueue => {
                let go = (QueuePane {
                    state: &self.state.queue,
                    pending: &self.state.pending,
                })
                .controls(ui);
                self.queue_go = go.or(self.queue_go.take());
            }
            Tool::Sessions => {
                let go = (SessionsPane {
                    state: &mut self.state.sessions,
                    pending: &self.state.pending,
                })
                .controls(ui);
                self.sessions_go = go.or(self.sessions_go.take());
            }
            Tool::Activity => {
                let go = (ActivityPane {
                    state: &mut self.state.activity,
                })
                .controls(ui);
                self.activity_go = go.or(self.activity_go.take());
            }
            Tool::Chat => {
                let go = (ChatPane {
                    state: &mut self.state.chat,
                })
                .controls(ui);
                self.chat_go = go.or(self.chat_go.take());
            }
            Tool::Repos | Tool::Detail | Tool::Logs | Tool::Errors | Tool::Recent => {}
        }
    }

    fn panel_title(ui: &mut Ui, title: &str, controls: impl FnOnce(&mut Ui)) {
        let t = theme::tokens(ui.ctx());
        let bar = Frame::new()
            .fill(t.head)
            .inner_margin(Margin::symmetric(theme::COVER_PAD_X, theme::NO_MARGIN))
            .show(ui, |ui| {
                ui.set_height(theme::HEAD_ROW);
                ui.set_width(ui.available_width());
                Sides::new().shrink_left().truncate().show(
                    ui,
                    |ui| {
                        ui.horizontal_centered(|ui| {
                            ui.label(
                                RichText::new(title)
                                    .font(theme::semibold(theme::BODY))
                                    .color(t.text),
                            );
                        });
                    },
                    controls,
                );
            });
        let rect = bar.response.rect;
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(theme::KIT_STROKE, t.edge),
        );
    }

    pub fn draw(&mut self, ui: &mut Ui, pane: Pane) {
        let rect = ui.max_rect();
        self.pane_rects.insert(pane, rect);
        if ui.input(|input| input.pointer.any_pressed()) && ui.rect_contains_pointer(rect) {
            *self.focused = Some(pane);
        }
        match pane {
            Pane::Sidebar => (Sidebar { state: self.state }).ui(ui),
            Pane::List => {
                if let Some(action) = (List { state: self.state }).ui(ui) {
                    self.action = Some(action);
                }
            }
            Pane::Reviews => {
                if let Some(go) = (ReviewsPane {
                    state: &self.state.reviews,
                    folds: &mut self.state.folds,
                    merged: &self.state.merged,
                    pending: &self.state.pending,
                })
                .ui(ui)
                {
                    self.reviews_go = Some(go);
                }
            }
            Pane::Queue => {
                if let Some(go) = (QueuePane {
                    state: &self.state.queue,
                    pending: &self.state.pending,
                })
                .ui(ui)
                {
                    self.queue_go = Some(go);
                }
            }
            Pane::Detail => {
                if let Some(action) = (Detail { state: self.state }).ui(ui) {
                    self.card_action = Some(action);
                }
            }
            Pane::Recent => {
                if let Some(go) = (RecentPane {
                    state: &self.state.recent,
                })
                .ui(ui)
                {
                    self.recent_go = Some(go);
                }
            }
            Pane::Logs => {
                let errors_open = self.state.errors.open();
                if let Some(go) = (LogsPane {
                    state: &mut self.state.logs,
                    errors_open,
                })
                .ui(ui)
                {
                    self.logs_go = Some(go);
                }
            }
            Pane::Activity => {
                if let Some(go) = (ActivityPane {
                    state: &mut self.state.activity,
                })
                .ui(ui)
                {
                    self.activity_go = Some(go);
                }
            }
            Pane::Usage => {
                if let Some(go) = (UsagePane {
                    state: &self.state.usage,
                    folds: &mut self.state.folds,
                })
                .ui(ui)
                {
                    self.usage_go = Some(go);
                }
            }
            Pane::Sessions => {
                if let Some(go) = (SessionsPane {
                    state: &mut self.state.sessions,
                    pending: &self.state.pending,
                })
                .ui(ui)
                {
                    self.sessions_go = Some(go);
                }
            }
            #[cfg(feature = "dev")]
            Pane::UiKit => UiKit {
                state: &mut self.state.ui_kit,
            }
            .ui(ui),
            Pane::Settings => {
                self.settings_asks.extend(
                    (Settings {
                        state: &mut self.state.settings,
                        folds: &mut self.state.folds,
                    })
                    .ui(ui),
                );
            }
            Pane::Welcome => {
                if let Some(go) = (WelcomePane {
                    state: &self.state.welcome,
                })
                .ui(ui)
                {
                    self.go = Some(go);
                }
            }
            Pane::Errors => {
                if let Some(ask) = (ErrorsPane {
                    state: &mut self.state.errors,
                })
                .ui(ui)
                {
                    self.errors_ask = Some(ask);
                }
            }
            Pane::Tickets => {
                if let Some(read) = (MyTickets {
                    state: &mut self.state.tickets,
                    folds: &mut self.state.folds,
                    asking: &mut self.state.asking,
                    starting: &mut self.state.starting,
                    pressed: &mut self.card_action,
                    watch: &mut self.state.watch,
                    show: &mut self.state.show,
                    pending: &self.state.pending,
                })
                .ui(ui)
                {
                    self.tickets_read = Some(read);
                }
            }
            Pane::Chat => {
                if let Some(go) = (ChatPane {
                    state: &mut self.state.chat,
                })
                .ui(ui)
                {
                    self.chat_go = Some(go);
                }
            }
            Pane::Draft => {
                if let Some(go) = (DraftPane {
                    state: &mut self.state.chat.draft,
                })
                .ui(ui)
                {
                    self.chat_go = Some(ChatGo::Draft(go));
                }
            }
        }
    }
}
