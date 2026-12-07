use crate::pane::Pane;
use crate::tool::Tool;
use prw_ui::icons::Icon;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum MainView {
    #[cfg(feature = "dev")]
    Lanes,
    #[cfg(feature = "dev")]
    UiKit,
    Reviews,
    MyPrs,
    MyTickets,
}

impl MainView {
    pub const ALL: [MainView; 3] = [MainView::Reviews, MainView::MyPrs, MainView::MyTickets];
    pub const WITHOUT_JIRA: [MainView; 2] = [MainView::Reviews, MainView::MyPrs];
    #[cfg(feature = "dev")]
    pub const WITH_DEV: [MainView; 5] = [
        MainView::Lanes,
        MainView::UiKit,
        MainView::Reviews,
        MainView::MyPrs,
        MainView::MyTickets,
    ];
    #[cfg(feature = "dev")]
    pub const WITH_DEV_WITHOUT_JIRA: [MainView; 4] = [
        MainView::Lanes,
        MainView::UiKit,
        MainView::Reviews,
        MainView::MyPrs,
    ];

    pub fn shown(jira_signed_in: bool, dev_tools: bool) -> &'static [MainView] {
        #[cfg(feature = "dev")]
        if dev_tools {
            return if jira_signed_in {
                &Self::WITH_DEV
            } else {
                &Self::WITH_DEV_WITHOUT_JIRA
            };
        }
        let _ = dev_tools;
        if jira_signed_in {
            &Self::ALL
        } else {
            &Self::WITHOUT_JIRA
        }
    }

    pub fn is_dev(self) -> bool {
        match self {
            MainView::Reviews | MainView::MyPrs | MainView::MyTickets => false,
            #[cfg(feature = "dev")]
            MainView::Lanes | MainView::UiKit => true,
        }
    }

    pub fn pane(self) -> Pane {
        match self {
            #[cfg(feature = "dev")]
            MainView::Lanes => Pane::Lanes,
            #[cfg(feature = "dev")]
            MainView::UiKit => Pane::UiKit,
            MainView::Reviews => Pane::Reviews,
            MainView::MyPrs => Pane::List,
            MainView::MyTickets => Pane::Tickets,
        }
    }

    pub fn panel(self) -> Option<Tool> {
        match self {
            #[cfg(feature = "dev")]
            MainView::Lanes | MainView::UiKit => None,
            MainView::Reviews => Some(Tool::ReviewQueue),
            MainView::MyPrs | MainView::MyTickets => Some(Tool::Detail),
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            #[cfg(feature = "dev")]
            MainView::Lanes => Icon::Repos,
            #[cfg(feature = "dev")]
            MainView::UiKit => Icon::UiKit,
            MainView::Reviews => Icon::Review,
            MainView::MyPrs => Icon::PullRequest,
            MainView::MyTickets => Icon::Tickets,
        }
    }
}
