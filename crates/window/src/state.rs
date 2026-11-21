// What the window keeps while it runs, apart from the layout: which sidebar view is picked, which groups are folded,
// which rows are opened, which PR the detail pane shows. The panes read and change it; nothing here is saved.
use crate::data::Group;
use crate::uikit::UiKitState;
use prw_ui::icons::Icon;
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
    pub repo_filter: Option<usize>, // None: all repos
    pub repo_auto: [bool; 2],       // each repo's Auto review switch
    pub auto_review: bool,          // the switch of all repos
    pub group_open: [bool; 4],      // by `Group::ALL`
    pub opened: HashSet<u32>,       // rows opened in place, by PR number
    pub selected: Option<u32>,      // the PR the detail pane shows
    pub detail_open: [bool; 4],     // the detail pane's folds: Stages, Findings, Checks, Events
    pub every: &'static str,        // the check interval picked in the status menu
    pub ui_kit: UiKitState,         // in-memory state of the UI kit pane; never saved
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
            ui_kit: UiKitState::new(),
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
