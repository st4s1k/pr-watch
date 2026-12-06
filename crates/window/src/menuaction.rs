use crate::pane::Pane;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    Settings,
    ResetLayout,
    Show(Pane),
    #[cfg(feature = "dev")]
    DevChat,
    Welcome,
}

impl MenuAction {
    pub fn id(self) -> &'static str {
        match self {
            MenuAction::Settings => "app:settings",
            MenuAction::ResetLayout => "view:reset-layout",
            MenuAction::Show(pane) => Self::pane_id(pane),
            #[cfg(feature = "dev")]
            MenuAction::DevChat => "view:dev-chat",
            MenuAction::Welcome => "help:welcome",
        }
    }

    pub fn from_id(id: &str) -> Option<MenuAction> {
        match id {
            "app:settings" => Some(MenuAction::Settings),
            "view:reset-layout" => Some(MenuAction::ResetLayout),
            #[cfg(feature = "dev")]
            "view:dev-chat" => Some(MenuAction::DevChat),
            "help:welcome" => Some(MenuAction::Welcome),
            other => Pane::ALL
                .iter()
                .copied()
                .find(|pane| Self::pane_id(*pane) == other)
                .map(MenuAction::Show),
        }
    }

    fn pane_id(pane: Pane) -> &'static str {
        match pane {
            Pane::Sidebar => "view:show:sidebar",
            Pane::List => "view:show:list",
            Pane::Reviews => "view:show:reviews",
            Pane::Queue => "view:show:queue",
            Pane::Detail => "view:show:detail",
            Pane::Recent => "view:show:recent",
            Pane::Logs => "view:show:logs",
            Pane::Sessions => "view:show:sessions",
            #[cfg(feature = "dev")]
            Pane::UiKit => "view:show:ui-kit",
            #[cfg(feature = "dev")]
            Pane::BuildUsage => "view:show:build-usage",
            #[cfg(feature = "dev")]
            Pane::Runners => "view:show:runners",
            #[cfg(feature = "dev")]
            Pane::BuildSettings => "view:show:build-settings",
            #[cfg(feature = "dev")]
            Pane::Jobs => "view:show:jobs",
            #[cfg(feature = "dev")]
            Pane::Sources => "view:show:sources",
            #[cfg(feature = "dev")]
            Pane::BuildNotifications => "view:show:build-notifications",
            #[cfg(feature = "dev")]
            Pane::BuildErrors => "view:show:build-errors",
            #[cfg(feature = "dev")]
            Pane::BuildSessions => "view:show:build-sessions",
            #[cfg(feature = "dev")]
            Pane::Released => "view:show:released",
            #[cfg(feature = "dev")]
            Pane::Lanes => "view:show:lanes",
            #[cfg(feature = "dev")]
            Pane::Topics => "view:show:topics",
            #[cfg(feature = "dev")]
            Pane::Digs => "view:show:digs",
            Pane::Settings => "view:show:settings",
            Pane::Welcome => "view:show:welcome",
            Pane::Tickets => "view:show:tickets",
            Pane::Errors => "view:show:errors",
            Pane::Activity => "view:show:activity",
            Pane::Usage => "view:show:usage",
            Pane::Chat => "view:show:chat",
            Pane::Draft => "view:show:draft",
        }
    }
}
