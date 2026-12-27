use crate::pane::Pane;
use crate::tool::Tool;
use prw_ui::icons::Icon;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum MainView {
    Reviews,
    MyPrs,
    MyTickets,
}

impl MainView {
    pub const ALL: [MainView; 3] = [MainView::Reviews, MainView::MyPrs, MainView::MyTickets];
    pub const WITHOUT_JIRA: [MainView; 2] = [MainView::Reviews, MainView::MyPrs];
    pub const REVIEWS_ONLY: [MainView; 1] = [MainView::Reviews];

    pub fn shown(jira_signed_in: bool, _dev_tools: bool) -> &'static [MainView] {
        #[cfg(not(feature = "plus"))]
        {
            let _ = jira_signed_in;
            &Self::REVIEWS_ONLY
        }
        #[cfg(feature = "plus")]
        {
            if jira_signed_in {
                &Self::ALL
            } else {
                &Self::WITHOUT_JIRA
            }
        }
    }

    pub fn is_dev(self) -> bool {
        false
    }

    pub fn pane(self) -> Pane {
        match self {
            MainView::Reviews => Pane::Reviews,
            MainView::MyPrs => Pane::List,
            MainView::MyTickets => Pane::Tickets,
        }
    }

    pub fn panel(self) -> Option<Tool> {
        match self {
            MainView::Reviews => Some(Tool::ReviewQueue),
            MainView::MyPrs | MainView::MyTickets => Some(Tool::Detail),
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            MainView::Reviews => Icon::Review,
            MainView::MyPrs => Icon::PullRequest,
            MainView::MyTickets => Icon::Tickets,
        }
    }
}
