// What the window keeps while it runs, apart from the layout: the last My PRs read,
// which rows are opened, which PR the detail pane shows. The panes read and change it; only `folds` is saved, with the layout.
use crate::activity::ActivityState;
use crate::addrepo::AddRepo;
use crate::ask::Ask;
use crate::busyask::BusyAsk;
use crate::chatstate::ChatState;
use crate::did::{DidPanel, DidView};
use crate::errors::ErrorsState;
use crate::expand::ExpandView;
use crate::folds::Folds;
use crate::logs::LogsState;
use crate::mergedstate::MergedState;
use crate::myprs::MyPrs;
use crate::pane::Pane;
use crate::panelstate::PanelState;
use crate::prw::CardAction;
use crate::queue::QueueState;
use crate::rebaseask::RebaseState;
use crate::recent::RecentState;
use crate::reviews::ReviewsState;
use crate::rowactions::Show;
use crate::search::Search;
use crate::sessions::{SessionsState, Watch};
use crate::settings::SettingsState;
use crate::stages::StagesView;
use crate::startask::StartAsk;
use crate::ticketlist::TicketsState;
#[cfg(feature = "dev")]
use crate::uikit::UiKitState;
use crate::updateline::UpdateState;
use crate::usage::UsageState;
use crate::waitform::WaitForm;
use crate::welcome::WelcomeState;
use crate::whatsnew::WhatsNewState;
use prw_ui::icons::Icon;
use std::collections::HashSet;

/// A button of the icon bar: it shows the pane it names, or focuses it when it is open.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IconButton {
    Repos,
    MyPrs,
    MyTickets,
    Activity,
    Errors,
}

impl IconButton {
    pub const ALL: [IconButton; 5] = [
        IconButton::Repos,
        IconButton::MyPrs,
        IconButton::MyTickets,
        IconButton::Activity,
        IconButton::Errors,
    ];
    pub const WITHOUT_JIRA: [IconButton; 4] = [
        IconButton::Repos,
        IconButton::MyPrs,
        IconButton::Activity,
        IconButton::Errors,
    ];

    pub fn shown(jira_signed_in: bool) -> &'static [IconButton] {
        if jira_signed_in {
            &Self::ALL
        } else {
            &Self::WITHOUT_JIRA
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            IconButton::Repos => "Repos",
            IconButton::MyPrs => "My PRs",
            IconButton::MyTickets => "My tickets",
            IconButton::Activity => "Activity",
            IconButton::Errors => "Errors",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            IconButton::Repos => Icon::Repos,
            IconButton::MyPrs => Icon::PullRequest,
            IconButton::MyTickets => Icon::Tickets,
            IconButton::Activity => Icon::Activity,
            IconButton::Errors => Icon::Warning,
        }
    }

    /// The pane the button shows: the sidebar for Repos, the tab of the other four.
    pub fn pane(self) -> Pane {
        match self {
            IconButton::Repos => Pane::Sidebar,
            IconButton::MyPrs => Pane::List,
            IconButton::MyTickets => Pane::Tickets,
            IconButton::Activity => Pane::Activity,
            IconButton::Errors => Pane::Errors,
        }
    }
}

pub struct State {
    pub jira_signed_in: bool,
    pub repo_filter: Option<String>, // the repo picked in the Repos list by its name, None: all repos
    pub auto_review: bool,           // the switch of all repos
    pub my_prs: Option<MyPrs>,       // the last /api/my-prs answer
    pub read_failed: Option<String>, // why the last /api/my-prs read failed
    pub read_at: Option<f64>,        // egui input time of the last /api/my-prs answer
    pub opened: HashSet<String>,     // rows opened in place, by card key ("repo#num")
    pub folds: Folds,                // what is open or closed, kept with the layout
    pub selected: Option<String>,    // the card the detail pane shows, by card key
    pub asking: Option<Ask>, // a question over the window, answered before its press is sent
    pub watch: Option<Watch>, // an Open terminal pressed this frame: the session whose screen the Sessions pane shows
    pub show: Option<Show>, // a Stages or an Expand pressed this frame: the map or the ticket to open in its dialog
    pub stages: Option<StagesView>, // the Stages map open in its dialog
    pub did: Option<DidView>, // What the review did, open in its dialog
    pub expand: Option<ExpandView>, // the ticket open whole in its dialog
    pub did_wanted: Option<(String, u32, DidPanel)>, // What it did pressed on a My PRs card this frame: its PR and the pass's panel
    pub rebase_wanted: Option<Vec<String>>, // Rebase now or Rebase all behind pressed this frame: the PRs to ask about
    pub repo_switch: Option<CardAction>, // a repo's Auto review switch flipped in the sidebar this frame: the press to send
    pub rebase: RebaseState,             // the ask of what the rebase would do, in flight
    pub wait_form: Option<WaitForm>, // the form of Waits for someone over the window, while it is open
    pub starting: Option<StartAsk>,  // Start's question over the window: how far PR Watch goes
    pub busy: Option<BusyAsk>, // the question over the window when every worker is busy: how to start a review now
    pub add_repo: Option<AddRepo>, // the Add repo dialog over the window, while it is open
    pub search: Option<Search>, // the search popup over the window, while it is open
    #[cfg(feature = "dev")]
    pub ui_kit: UiKitState,
    pub settings: SettingsState, // in-memory state of the Settings pane; never saved
    pub welcome: WelcomeState,   // the last /api/welcome answer, and the one read in flight
    pub tickets: TicketsState, // the last /api/tickets answer, the read in flight, and what you opened
    pub errors: ErrorsState, // the last /api/errors answer, the filters, the checks of Health and the press in flight
    pub activity: ActivityState, // the last /api/activity answer, what it was asked, and the read in flight
    pub logs: LogsState, // the rows of the events and errors logs, the filters and where the list is scrolled
    pub sessions: SessionsState, // the last /api/sessions answer, the read in flight, and the screen open in its dialog
    pub reviews: ReviewsState,   // the last /api/reviews answer, and the read in flight
    pub queue: QueueState,       // the last /api/queue answer, and the read in flight
    pub panel: PanelState,       // the last /api/panel answer: the menu-bar icon and its panel
    pub usage: UsageState, // the last /api/usage answer, the read in flight, the limits being saved and the chart's view
    pub update: UpdateState, // the last /api/update/line answer, its dialog and Update now
    pub whats_new: Option<WhatsNewState>, // the What's new dialog over the window, while it is open
    pub merged: MergedState, // the last /api/merged answer, the lines taken off at once, the presses and the question
    pub recent: RecentState, // the last /api/recent answer, its page and repo, and the read in flight
    pub chat: ChatState, // the chat open, its thread, the box, the draft of a New ticket chat and the calls in flight
}

impl State {
    pub fn new() -> Self {
        State {
            jira_signed_in: false,
            repo_filter: None,
            auto_review: true,
            my_prs: None,
            read_failed: None,
            read_at: None,
            opened: HashSet::new(),
            folds: Folds::default(),
            selected: None,
            asking: None,
            watch: None,
            show: None,
            stages: None,
            did: None,
            expand: None,
            did_wanted: None,
            rebase_wanted: None,
            repo_switch: None,
            rebase: RebaseState::default(),
            wait_form: None,
            starting: None,
            busy: None,
            add_repo: None,
            search: None,
            #[cfg(feature = "dev")]
            ui_kit: UiKitState::new(),
            settings: SettingsState::new(),
            welcome: WelcomeState::new(),
            tickets: TicketsState::new(),
            errors: ErrorsState::default(),
            activity: ActivityState::default(),
            logs: LogsState::default(),
            sessions: SessionsState::default(),
            reviews: ReviewsState::default(),
            queue: QueueState::default(),
            panel: PanelState::default(),
            usage: UsageState::default(),
            update: UpdateState::default(),
            whats_new: None,
            merged: MergedState::default(),
            recent: RecentState::default(),
            chat: ChatState::default(),
        }
    }

    /// Updates whether Jira is signed in, and returns whether it changed. A sign-in
    /// makes the tickets read again what they answered while signed out.
    pub fn set_jira_signed_in(&mut self, signed_in: bool) -> bool {
        let changed = self.jira_signed_in != signed_in;
        self.jira_signed_in = signed_in;
        if changed && signed_in {
            self.tickets.signed_in();
        }
        changed
    }
}

impl Default for State {
    fn default() -> Self {
        State::new()
    }
}
