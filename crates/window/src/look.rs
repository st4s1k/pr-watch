use crate::activitypane::ActivityPane;
use crate::asked::Asked;
use crate::chatpane::{ChatGo, ChatPane};
use crate::detail::Detail;
use crate::draftpane::DraftPane;
use crate::errorspane::ErrorsPane;
use crate::list::List;
use crate::logspane::LogsPane;
use crate::mainview::MainView;
use crate::pane::Pane;
use crate::queuepane::QueuePane;
use crate::recentpane::RecentPane;
use crate::reviewdetail::ReviewDetail;
use crate::reviewspane::ReviewsPane;
use crate::sessionspane::SessionsPane;
use crate::settings::Settings;
use crate::sidebar::Sidebar;
use crate::state::State;
use crate::ticketlist::MyTickets;
use crate::tool::Tool;
#[cfg(feature = "dev")]
use crate::uikit::UiKit;
use crate::usagepane::UsagePane;
use crate::welcome::WelcomePane;
use eframe::egui::{self, containers::Sides, Frame, Margin, Rect, RichText, Stroke, Ui};
use prw_ui::theme;
use std::borrow::Cow;
use std::collections::HashMap;

pub struct Look<'a> {
    pub state: &'a mut State,
    pub focused: &'a mut Option<Pane>,
    pub pane_rects: &'a mut HashMap<Pane, Rect>,
    pub asked: Asked,
    pub view: MainView,
}

impl Look<'_> {
    pub fn tool_slot(&mut self, ui: &mut Ui, tool: Tool) {
        crate::profile_fn!();
        let pane = tool.pane();
        let title = match tool {
            Tool::Chat => Cow::Owned(self.state.chats.title()),
            Tool::Repos
            | Tool::Detail
            | Tool::ReviewQueue
            | Tool::Sessions
            | Tool::Logs
            | Tool::Activity
            | Tool::Errors
            | Tool::Recent => Cow::Borrowed(pane.title()),
            #[cfg(feature = "dev")]
            Tool::BuildUsage
            | Tool::Runners
            | Tool::BuildSettings
            | Tool::Jobs
            | Tool::Sources
            | Tool::BuildNotifications
            | Tool::BuildErrors
            | Tool::BuildSessions
            | Tool::Released
            | Tool::Topics
            | Tool::Digs => Cow::Borrowed(pane.title()),
        };
        if Self::panel_title(ui, pane, &title, |ui| self.title_controls(ui, tool)) {
            self.asked.close_tool = Some(tool);
        }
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
                self.asked.queue_go = go.or(self.asked.queue_go.take());
            }
            Tool::Sessions => {
                let go = (SessionsPane {
                    state: &mut self.state.sessions,
                    pending: &self.state.pending,
                })
                .controls(ui);
                self.asked.sessions_go = go.or(self.asked.sessions_go.take());
            }
            Tool::Activity => {
                let go = (ActivityPane {
                    state: &mut self.state.activity,
                })
                .controls(ui);
                self.asked.activity_go = go.or(self.asked.activity_go.take());
            }
            Tool::Chat => {
                let go = (ChatPane {
                    tabs: &mut self.state.chats,
                })
                .controls(ui);
                self.asked.chat_go = go.or(self.asked.chat_go.take());
            }
            Tool::Repos | Tool::Detail | Tool::Logs | Tool::Errors | Tool::Recent => {}
            #[cfg(feature = "dev")]
            Tool::BuildUsage
            | Tool::Runners
            | Tool::BuildSettings
            | Tool::Jobs
            | Tool::Sources
            | Tool::BuildNotifications
            | Tool::BuildErrors
            | Tool::BuildSessions
            | Tool::Released
            | Tool::Topics
            | Tool::Digs => {}
        }
    }

    pub fn title_need(ctx: &egui::Context, pane: Pane) -> f32 {
        ctx.data(|data| data.get_temp(egui::Id::NULL.with(("title_need", pane))))
            .unwrap_or(0.0)
    }

    fn panel_title(ui: &mut Ui, pane: Pane, title: &str, controls: impl FnOnce(&mut Ui)) -> bool {
        let t = theme::tokens(ui.ctx());
        let mut close = false;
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
                    |ui| {
                        let width = ui
                            .scope(|ui| {
                                close = prw_ui::widgets::icon_button(
                                    ui,
                                    prw_ui::icons::Icon::Cross,
                                    &format!("Close {title}"),
                                    false,
                                )
                                .clicked();
                                controls(ui);
                            })
                            .response
                            .rect
                            .width();
                        let need = width + 2.0 * f32::from(theme::COVER_PAD_X) + theme::HEAD_ROW;
                        ui.ctx().data_mut(|data| {
                            data.insert_temp(egui::Id::NULL.with(("title_need", pane)), need)
                        });
                    },
                );
            });
        let rect = bar.response.rect;
        prw_ui::widgets::record_header(ui.ctx(), rect);
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(theme::KIT_STROKE, t.edge),
        );
        close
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
                    self.asked.action = Some(action);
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
                    self.asked.reviews_go = Some(go);
                }
            }
            Pane::Queue => {
                if let Some(go) = (QueuePane {
                    state: &self.state.queue,
                    pending: &self.state.pending,
                })
                .ui(ui)
                {
                    self.asked.queue_go = Some(go);
                }
            }
            Pane::Detail if self.view == MainView::Reviews => self.review_detail(ui),
            Pane::Detail => {
                if let Some(action) = (Detail {
                    state: self.state,
                    view: self.view,
                })
                .ui(ui)
                {
                    self.asked.card_action = Some(action);
                }
            }
            Pane::Recent => {
                if let Some(go) = (RecentPane {
                    state: &self.state.recent,
                })
                .ui(ui)
                {
                    self.asked.recent_go = Some(go);
                }
            }
            Pane::Logs => {
                if let Some(go) = (LogsPane {
                    state: &mut self.state.logs,
                })
                .ui(ui)
                {
                    self.asked.logs_go = Some(go);
                }
            }
            Pane::Activity => {
                if let Some(go) = (ActivityPane {
                    state: &mut self.state.activity,
                })
                .ui(ui)
                {
                    self.asked.activity_go = Some(go);
                }
            }
            Pane::Usage => {
                if let Some(go) = (UsagePane {
                    state: &self.state.usage,
                    folds: &mut self.state.folds,
                })
                .ui(ui)
                {
                    self.asked.usage_go = Some(go);
                }
            }
            Pane::Sessions => {
                if let Some(go) = (SessionsPane {
                    state: &mut self.state.sessions,
                    pending: &self.state.pending,
                })
                .ui(ui)
                {
                    self.asked.sessions_go = Some(go);
                }
            }
            #[cfg(feature = "dev")]
            Pane::UiKit => UiKit {
                state: &mut self.state.ui_kit,
            }
            .ui(ui),
            #[cfg(feature = "dev")]
            Pane::BuildUsage
            | Pane::Runners
            | Pane::BuildSettings
            | Pane::Jobs
            | Pane::Sources
            | Pane::BuildNotifications
            | Pane::BuildErrors
            | Pane::BuildSessions
            | Pane::Released
            | Pane::Lanes
            | Pane::Topics
            | Pane::Digs => {
                if let Some(card) = pane.dev_card() {
                    self.state.dev_panes.draw(ui, card);
                }
            }
            Pane::Settings => {
                self.asked.settings_asks.extend(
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
                    self.asked.go = Some(go);
                }
            }
            Pane::Errors => {
                if let Some(ask) = (ErrorsPane {
                    state: &mut self.state.errors,
                })
                .ui(ui)
                {
                    self.asked.errors_ask = Some(ask);
                }
            }
            Pane::Tickets => {
                if let Some(read) = (MyTickets {
                    state: &mut self.state.tickets,
                    folds: &mut self.state.folds,
                    asking: &mut self.state.asking,
                    starting: &mut self.state.starting,
                    claim_wanted: &mut self.state.claim_wanted,
                    pressed: &mut self.asked.card_action,
                    watch: &mut self.state.watch,
                    show: &mut self.state.show,
                    pending: &self.state.pending,
                })
                .ui(ui)
                {
                    self.asked.tickets_read = Some(read);
                }
            }
            Pane::Chat => {
                if let Some(go) = (ChatPane {
                    tabs: &mut self.state.chats,
                })
                .ui(ui)
                {
                    self.asked.chat_go = Some(go);
                }
            }
            Pane::Draft => {
                let Some(chat) = self.state.chats.current_mut() else {
                    return;
                };
                if let Some(go) = (DraftPane {
                    state: &mut chat.draft,
                })
                .ui(ui)
                {
                    self.asked.chat_go = Some(ChatGo::Draft(go));
                }
            }
        }
    }

    fn review_detail(&mut self, ui: &mut Ui) {
        let reviews = &self.state.reviews;
        let Some(row) = reviews.picked_row() else {
            return ReviewDetail::empty(ui);
        };
        let card = row.card.as_ref();
        let detail = ReviewDetail {
            row,
            card,
            all_checks: reviews.shows_all_checks(&row.key),
            refused: card.and_then(|card| reviews.now.refused(&row.key, &card.stamp)),
            pending: &self.state.pending,
        };
        if let Some(go) = detail.show(ui) {
            self.asked.reviews_go = Some(go);
        }
    }
}
