use crate::activity::ActivityState;
use crate::addrepo::AddRepo;
use crate::ask::Ask;
use crate::busyask::BusyAsk;
use crate::chatstate::{ChatEvent, ChatUse};
use crate::chattabs::ChatTabs;
use crate::claimask::{ClaimAskState, ClaimTarget};
use crate::clickedpr::{ClickedPr, PrPlace, UnlistedPr};
#[cfg(feature = "dev")]
use crate::devpanes::DevPanes;
use crate::did::{DidPanel, DidView};
use crate::drawlag::DrawLag;
use crate::errors::ErrorsState;
use crate::expand::ExpandView;
use crate::folds::Folds;
use crate::framelayout::FrameLayout;
use crate::historystate::HistoryState;
use crate::logs::LogsState;
use crate::mergedstate::{MergedSpot, MergedState};
use crate::myprs::MyPrs;
use crate::pane::Pane;
use crate::panelstate::PanelState;
use crate::pending::Pending;
use crate::prw::{CardAction, Prw};
use crate::queue::QueueState;
use crate::rebaseask::RebaseState;
use crate::recent::RecentState;
use crate::reviewask::ReviewAsk;
use crate::reviews::ReviewsState;
use crate::rowactions::Show;
use crate::search::Search;
use crate::sessions::{SessionsState, Watch};
use crate::settings::{Section, SettingsAsk, SettingsState};
use crate::stages::StagesView;
use crate::startask::StartAsk;
use crate::terminal::TerminalState;
use crate::ticketlist::TicketsState;
use crate::tools::ToolAsk;
#[cfg(feature = "dev")]
use crate::uikit::UiKitState;
use crate::updateline::UpdateState;
use crate::updatenews::UpdateNews;
use crate::usage::UsageState;
use crate::waitform::WaitForm;
use crate::welcome::WelcomeState;
use crate::whatsnew::WhatsNewState;
use eframe::egui::Context;

pub struct State {
    pub jira_signed_in: bool,
    pub repo_filter: Option<String>,
    pub my_prs: Option<MyPrs>,
    pub read_failed: Option<String>,
    pub read_at: Option<f64>,
    pub folds: Folds,
    pub selected: Option<String>,
    pub clicked: Option<ClickedPr>,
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
    pub update_news: UpdateNews,
    pub merged: MergedState,
    pub history: HistoryState,
    pub recent: RecentState,
    pub terminal: TerminalState,
    pub chats: ChatTabs,
    pub draw_lag: DrawLag,
}

impl Default for State {
    fn default() -> Self {
        Self::new()
    }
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
            clicked: None,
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
            update_news: UpdateNews::default(),
            merged: MergedState::default(),
            history: HistoryState::default(),
            recent: RecentState::default(),
            terminal: TerminalState::default(),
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

    pub fn open_setting(&mut self, section: Section) {
        self.settings.section = section;
        self.settings.narrow = crate::settings::NarrowView::Section;
    }

    pub fn place_of(&self, key: &str) -> PrPlace {
        let mine = self.my_prs.as_ref();
        if mine.is_some_and(|prs| prs.band.card(key).is_some()) {
            return PrPlace::Mine;
        }
        if self.reviews.lists(key) {
            return PrPlace::Reviews;
        }
        if let Some(spot) = self.merged.mine_spot(key) {
            let watched = mine.map_or(&[][..], |prs| &prs.watched);
            return PrPlace::Merged {
                older: matches!(spot, MergedSpot::Older),
                pr: UnlistedPr::gone(key, watched),
            };
        }
        match self.read_failed.as_deref() {
            Some(_) if cfg!(feature = "plus") => PrPlace::Mine,
            _ if self.reviews.is_unknown() => PrPlace::Reviews,
            Some(why) => PrPlace::Unlisted(UnlistedPr::unread(key, why)),
            None => {
                let watched = mine.map_or(&[][..], |prs| &prs.watched);
                PrPlace::Unlisted(UnlistedPr::gone(key, watched))
            }
        }
    }

    pub fn unlisted_pr(&self) -> Option<&UnlistedPr> {
        self.clicked.as_ref()?.unlisted_pr()
    }

    pub fn open_add_reference(&mut self) {
        let listed = self
            .settings
            .tools
            .repos
            .feed
            .answer
            .iter()
            .flat_map(|view| &view.refs.rows)
            .map(|row| row.path.clone())
            .collect();
        self.add_repo
            .get_or_insert_with(|| AddRepo::reference(listed));
    }

    pub fn settings_ask(&mut self, ask: SettingsAsk, prw: &dyn Prw) {
        match ask {
            SettingsAsk::Tool(tool) if matches!(*tool, ToolAsk::OpenAddRepo) => {
                self.add_repo.get_or_insert_with(AddRepo::new);
            }
            SettingsAsk::Tool(tool) if matches!(*tool, ToolAsk::OpenAddReference) => {
                self.open_add_reference();
            }
            ask => self.settings.send(ask, prw),
        }
    }

    pub fn record_draw_lag(&mut self, prw: &dyn Prw) {
        if let Some(reviews) = self.reviews.answer() {
            self.draw_lag
                .record(reviews, prw_types::clock::now(), |key, state, gap| {
                    prw.draw_lag(key, state, gap);
                });
        }
    }

    pub fn poll_chat(
        &mut self,
        ctx: &Context,
        prw: &dyn Prw,
        now: f64,
        chat: bool,
        draft: bool,
    ) -> bool {
        match self.chats.poll(prw, now, chat, draft) {
            Some(ChatEvent::Needed(ask)) => self.tickets.asks.open_chat(ask),
            Some(ChatEvent::Seen) => self.tickets.chats.refresh(),
            None => {}
        }
        let mut opened = false;
        for ask in self.tickets.asks.take_opened() {
            self.chats.open(prw, ChatUse::needed(&ask));
            opened = true;
        }
        #[cfg(not(feature = "dev"))]
        let _ = ctx;
        #[cfg(feature = "dev")]
        self.dev_panes
            .check_settle(ctx, &mut self.chats, prw, prw_types::clock::now());
        opened
    }

    pub fn next_wait(
        &self,
        now: f64,
        frame: &FrameLayout,
        my_prs_wait: Option<f64>,
    ) -> Option<f64> {
        let waits = [
            self.panel.next_wait(now),
            self.settings.next_sign_in_wait(now),
            self.errors.next_wait(now),
            self.logs.next_wait(now, frame.on_screen(Pane::Logs)),
            self.sessions
                .next_wait(now, frame.on_screen(Pane::Sessions)),
            self.reviews.next_wait(now, frame.on_screen(Pane::Reviews)),
            self.usage.next_wait(now, frame.on_screen(Pane::Usage)),
            self.chats.next_wait(
                now,
                frame.on_screen(Pane::Chat),
                frame.on_screen(Pane::Draft),
            ),
            my_prs_wait,
        ];
        waits.into_iter().flatten().reduce(f64::min)
    }
}
