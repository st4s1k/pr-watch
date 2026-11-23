// How the tiles look and what each pane draws: the egui_tiles behaviour, over the window's state and the installed palette.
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
use crate::state::{SidebarView, State};
use crate::ticketlist::MyTickets;
use crate::tickets::TicketsRead;
use crate::uikit::UiKit;
use crate::usagepane::{UsageGo, UsagePane};
use crate::welcome::{Go, WelcomePane};
use eframe::egui::{self, Ui, WidgetText};
use egui_tiles::{SimplificationOptions, Tile, TileId, Tiles, UiResponse};
use prw_ui::theme::{self, Palette};
use prw_ui::widgets;

pub struct Look<'a> {
    pub state: &'a mut State,
    /// The pane last clicked, its tab or anywhere inside it: the tab group Ctrl+Tab steps in, and the pane Find looks in
    pub focused: &'a mut Option<Pane>,
    pub t: &'static Palette,
    /// An action pressed in a pane during this frame, handled by `App` after `tree.ui`
    pub action: Option<ListAction>,
    /// A press on a card in the Detail pane or on a My tickets row or card during this frame, handled by `App` after
    /// `tree.ui`
    pub card_action: Option<CardAction>,
    /// The Settings asks from this frame, handled by `App` after `tree.ui`
    pub settings_asks: Vec<SettingsAsk>,
    /// A button of the Welcome pane pressed during this frame, handled by `App` after `tree.ui`
    pub go: Option<Go>,
    /// A read the My tickets pane asked for during this frame (its refresh icon), handled by `App` after `tree.ui`
    pub tickets_read: Option<TicketsRead>,
    /// A press in the Errors pane during this frame, handled by `App` after `tree.ui`
    pub errors_ask: Option<ErrorsAsk>,
    /// A press in the Activity pane during this frame, handled by `App` after `tree.ui`
    pub activity_go: Option<ActivityGo>,
    /// A press in the Logs pane during this frame, handled by `App` after `tree.ui`
    pub logs_go: Option<LogsGo>,
    /// A press in the Sessions pane during this frame, handled by `App` after `tree.ui`
    pub sessions_go: Option<SessionsGo>,
    /// A press in the PR reviews pane during this frame, handled by `App` after `tree.ui`
    pub reviews_go: Option<ReviewsGo>,
    /// A press in the Review queue pane during this frame, handled by `App` after `tree.ui`
    pub queue_go: Option<QueueGo>,
    /// A press in the Usage pane during this frame, handled by `App` after `tree.ui`
    pub usage_go: Option<UsageGo>,
    /// A press in the Recent pane during this frame, handled by `App` after `tree.ui`
    pub recent_go: Option<RecentGo>,
    /// A press in the Chat pane or the Draft pane during this frame, handled by `App` after `tree.ui`
    pub chat_go: Option<ChatGo>,
    /// A pane the sidebar asked to show during this frame, handled by `App` after `tree.ui`
    pub show: Option<Pane>,
}

impl egui_tiles::Behavior<Pane> for Look<'_> {
    fn pane_ui(&mut self, ui: &mut Ui, _tile: TileId, pane: &mut Pane) -> UiResponse {
        let fill = if *pane == Pane::Sidebar {
            self.t.side
        } else {
            self.t.bg
        };
        ui.painter().rect_filled(ui.max_rect(), 0.0, fill);
        if ui.input(|input| input.pointer.any_pressed()) && ui.rect_contains_pointer(ui.max_rect())
        {
            *self.focused = Some(*pane);
        }
        match pane {
            Pane::Sidebar => {
                if let Some(pane) = (Sidebar { state: self.state }).ui(ui) {
                    self.show = Some(pane);
                }
            }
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
                })
                .ui(ui)
                {
                    self.reviews_go = Some(go);
                }
            }
            Pane::Queue => {
                if let Some(go) = (QueuePane {
                    state: &self.state.queue,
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
                })
                .ui(ui)
                {
                    self.sessions_go = Some(go);
                }
            }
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
        UiResponse::None
    }

    fn tab_title_for_pane(&mut self, pane: &Pane) -> WidgetText {
        match pane {
            Pane::Sidebar => {
                let view =
                    if self.state.sidebar == SidebarView::MyTickets && !self.state.jira_signed_in {
                        SidebarView::Repos
                    } else {
                        self.state.sidebar
                    };
                view.title().into()
            }
            Pane::Tickets => match self.state.tickets.answer.as_ref() {
                Some(answer) if answer.waiting > 0 => {
                    widgets::badge_job(self.t, pane.title(), &answer.waiting.to_string()).into()
                }
                _ => pane.title().into(),
            },
            Pane::List
            | Pane::Reviews
            | Pane::Queue
            | Pane::Detail
            | Pane::Recent
            | Pane::Logs
            | Pane::Sessions
            | Pane::Errors
            | Pane::Activity
            | Pane::Usage
            | Pane::Chat
            | Pane::Draft
            | Pane::UiKit
            | Pane::Settings
            | Pane::Welcome => pane.title().into(),
        }
    }

    fn on_tab_button(
        &mut self,
        tiles: &mut Tiles<Pane>,
        tile: TileId,
        button: egui::Response,
    ) -> egui::Response {
        if let (true, Some(Tile::Pane(pane))) = (button.clicked(), tiles.get(tile)) {
            *self.focused = Some(*pane);
        }
        button
    }

    fn is_tab_closable(&self, _tiles: &Tiles<Pane>, _tile: TileId) -> bool {
        true
    }

    fn simplification_options(&self) -> SimplificationOptions {
        SimplificationOptions {
            all_panes_must_have_tabs: true,
            ..Default::default()
        }
    }

    fn tab_bar_height(&self, _style: &egui::Style) -> f32 {
        theme::TAB_BAR
    }

    fn gap_width(&self, _style: &egui::Style) -> f32 {
        1.0
    }

    fn tab_bar_color(&self, _visuals: &egui::Visuals) -> egui::Color32 {
        self.t.bg
    }

    fn tab_bg_color(
        &self,
        _v: &egui::Visuals,
        _t: &Tiles<Pane>,
        _id: TileId,
        state: &egui_tiles::TabState,
    ) -> egui::Color32 {
        if state.active {
            self.t.raised
        } else {
            egui::Color32::TRANSPARENT
        }
    }

    fn tab_outline_stroke(
        &self,
        _v: &egui::Visuals,
        _t: &Tiles<Pane>,
        _id: TileId,
        _s: &egui_tiles::TabState,
    ) -> egui::Stroke {
        egui::Stroke::NONE
    }

    fn tab_bar_hline_stroke(&self, _visuals: &egui::Visuals) -> egui::Stroke {
        egui::Stroke::new(1.0, self.t.edge)
    }

    fn tab_text_color(
        &self,
        _v: &egui::Visuals,
        _t: &Tiles<Pane>,
        _id: TileId,
        state: &egui_tiles::TabState,
    ) -> egui::Color32 {
        if state.active {
            self.t.text
        } else {
            self.t.muted
        }
    }

    fn resize_stroke(&self, _style: &egui::Style, state: egui_tiles::ResizeState) -> egui::Stroke {
        match state {
            egui_tiles::ResizeState::Idle => egui::Stroke::new(1.0, self.t.edge),
            egui_tiles::ResizeState::Hovering | egui_tiles::ResizeState::Dragging => {
                egui::Stroke::new(2.0, self.t.green)
            }
        }
    }
}
