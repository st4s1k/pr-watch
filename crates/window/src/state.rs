use crate::activity::ActivityState;
use crate::addrepo::AddRepo;
use crate::ask::Ask;
use crate::busyask::BusyAsk;
use crate::chattabs::ChatTabs;
use crate::claimask::{ClaimAskState, ClaimTarget};
#[cfg(feature = "dev")]
use crate::devpanes::DevPanes;
use crate::did::{DidPanel, DidView};
use crate::drawlag::DrawLag;
use crate::errors::ErrorsState;
use crate::expand::ExpandView;
use crate::folds::Folds;
use crate::historystate::HistoryState;
use crate::logs::LogsState;
use crate::mergedstate::MergedState;
use crate::myprs::MyPrs;
use crate::panelstate::PanelState;
use crate::pending::Pending;
use crate::prw::CardAction;
use crate::queue::QueueState;
use crate::rebaseask::RebaseState;
use crate::recent::RecentState;
use crate::reviewask::ReviewAsk;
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

pub struct State {
    pub jira_signed_in: bool,
    pub repo_filter: Option<String>,
    pub my_prs: Option<MyPrs>,
    pub read_failed: Option<String>,
    pub read_at: Option<f64>,
    pub folds: Folds,
    pub selected: Option<String>,
    pub asking: Option<Ask>,
    pub watch: Option<Watch>,
    pub show: Option<Show>,
    pub stages: Option<StagesView>,
    pub did: Option<DidView>,
    pub expand: Option<ExpandView>,
    pub did_wanted: Option<(String, prw_types::PrNumber, DidPanel)>,
    pub pending: Pending,
    pub rebase_wanted: Option<Vec<String>>,
    pub repo_switch: Option<CardAction>,
    pub rebase: RebaseState,
    pub claim_wanted: Option<ClaimTarget>,
    pub claim: ClaimAskState,
    pub wait_form: Option<WaitForm>,
    pub starting: Option<StartAsk>,
    pub busy: Option<BusyAsk>,
    pub review_ask: Option<ReviewAsk>,
    pub add_repo: Option<AddRepo>,
    pub search: Option<Search>,
    #[cfg(feature = "dev")]
    pub ui_kit: UiKitState,
    #[cfg(feature = "dev")]
    pub dev_panes: DevPanes,
    pub settings: SettingsState,
    pub welcome: WelcomeState,
    pub tickets: TicketsState,
    pub errors: ErrorsState,
    pub activity: ActivityState,
    pub logs: LogsState,
    pub sessions: SessionsState,
    pub reviews: ReviewsState,
    pub queue: QueueState,
    pub panel: PanelState,
    pub usage: UsageState,
    pub update: UpdateState,
    pub whats_new: Option<WhatsNewState>,
    pub merged: MergedState,
    pub history: HistoryState,
    pub recent: RecentState,
    pub chats: ChatTabs,
    pub draw_lag: DrawLag,
}

impl State {
    pub fn new() -> Self {
        State {
            jira_signed_in: false,
            repo_filter: None,
            my_prs: None,
            read_failed: None,
            read_at: None,
            folds: Folds::default(),
            selected: None,
            asking: None,
            watch: None,
            show: None,
            stages: None,
            did: None,
            expand: None,
            did_wanted: None,
            pending: Pending::default(),
            rebase_wanted: None,
            repo_switch: None,
            rebase: RebaseState::default(),
            claim_wanted: None,
            claim: ClaimAskState::default(),
            wait_form: None,
            starting: None,
            busy: None,
            review_ask: None,
            add_repo: None,
            search: None,
            #[cfg(feature = "dev")]
            ui_kit: UiKitState::new(),
            #[cfg(feature = "dev")]
            dev_panes: DevPanes::new(),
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
            history: HistoryState::default(),
            recent: RecentState::default(),
            chats: ChatTabs::default(),
            draw_lag: DrawLag::default(),
        }
    }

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
