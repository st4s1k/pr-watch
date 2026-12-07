use crate::activity::ActivityGo;
use crate::chatpane::ChatGo;
use crate::errors::ErrorsAsk;
use crate::list::ListAction;
use crate::logspane::LogsGo;
use crate::prw::CardAction;
use crate::queuepane::QueueGo;
use crate::recentpane::RecentGo;
use crate::reviewspane::ReviewsGo;
use crate::sessionspane::SessionsGo;
use crate::settings::SettingsAsk;
use crate::tickets::TicketsRead;
use crate::tool::Tool;
use crate::usagepane::UsageGo;
use crate::welcome::Go;

#[derive(Default)]
pub struct Asked {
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
    pub close_tool: Option<Tool>,
}
