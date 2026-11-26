use crate::data::Group;
use crate::icons::Icon;
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SidebarView {
    Repos,
    MyPrs,
    MyTickets,
    Activity,
    Errors,
}

impl SidebarView {
    pub const ALL: [SidebarView; 5] = [
        SidebarView::Repos,
        SidebarView::MyPrs,
        SidebarView::MyTickets,
        SidebarView::Activity,
        SidebarView::Errors,
    ];

    pub fn title(self) -> &'static str {
        match self {
            SidebarView::Repos => "Repos",
            SidebarView::MyPrs => "My PRs",
            SidebarView::MyTickets => "My tickets",
            SidebarView::Activity => "Activity",
            SidebarView::Errors => "Errors",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            SidebarView::Repos => Icon::Repos,
            SidebarView::MyPrs => Icon::PullRequest,
            SidebarView::MyTickets => Icon::Tickets,
            SidebarView::Activity => Icon::Activity,
            SidebarView::Errors => Icon::Warning,
        }
    }
}

pub struct State {
    pub sidebar: SidebarView,
    pub repo_filter: Option<usize>,
    pub repo_auto: [bool; 2],
    pub auto_review: bool,
    pub group_open: [bool; 4],
    pub opened: HashSet<u32>,
    pub selected: Option<u32>,
    pub detail_open: [bool; 4],
    pub every: &'static str,
}

impl State {
    pub fn new() -> Self {
        State {
            sidebar: SidebarView::Repos,
            repo_filter: None,
            repo_auto: [true, false],
            auto_review: true,
            group_open: [true; 4],
            opened: HashSet::from([209, 215]),
            selected: Some(80),
            detail_open: [true; 4],
            every: "1m",
        }
    }

    pub fn group_index(group: Group) -> usize {
        Group::ALL.iter().position(|g| *g == group).unwrap_or(0)
    }
}

impl Default for State {
    fn default() -> Self {
        State::new()
    }
}
