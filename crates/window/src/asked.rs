use crate::activity::{ActivityGo, ActivityOut};
use crate::addrepo::AddRepo;
use crate::app::App;
use crate::chatpane::ChatGo;
use crate::chattabs::ChatOut;
use crate::did::DidView;
use crate::errors::ErrorsAsk;
use crate::folds::Folds;
use crate::framelayout::ChatTabSide;
use crate::frames::Step;
use crate::keys::Act;
use crate::list::ListAction;
use crate::logspane::LogsGo;
use crate::mentions::MentionsGo;
use crate::pane::Pane;
use crate::prw::CardAction;
use crate::queue::{QueueOpens, QueueOut};
use crate::queuepane::QueueGo;
use crate::recentpane::RecentGo;
use crate::reviews::ReviewsOut;
use crate::reviewspane::ReviewsGo;
use crate::sessions::SessionsOut;
use crate::sessionspane::SessionsGo;
use crate::settings::{Section, SettingsAsk};
use crate::stages::{StagesView, REVIEW};
use crate::terminal::TerminalGo;
use crate::tickets::TicketsRead;
use crate::tool::Tool;
use crate::usagepane::UsageGo;
use crate::welcome::{Go, WelcomeOut};
use eframe::egui::Context;
use prw_ui::weburl::WebUrl;

#[derive(Default)]
pub struct Asked {
    pub action: Option<ListAction>,
    pub card_action: Option<CardAction>,
    pub settings_asks: Vec<SettingsAsk>,
    pub go: Option<Go>,
    pub slowest: Option<Step>,
    pub tickets_read: Option<TicketsRead>,
    pub mentions_go: Option<MentionsGo>,
    pub errors_ask: Option<ErrorsAsk>,
    pub activity_go: Option<ActivityGo>,
    pub logs_go: Option<LogsGo>,
    pub sessions_go: Option<SessionsGo>,
    pub reviews_go: Option<ReviewsGo>,
    pub queue_go: Option<QueueGo>,
    pub usage_go: Option<UsageGo>,
    pub recent_go: Option<RecentGo>,
    pub terminal_go: Vec<TerminalGo>,
    pub chat_go: Option<ChatGo>,
    pub close_tool: Option<Tool>,
}

impl Asked {
    pub fn answer(mut self, app: &mut App, ctx: &Context) {
        if let Some(go) = self.go.take() {
            Self::welcome(go, app);
        }
        if let Some(target) = self
            .errors_ask
            .take()
            .and_then(|a| app.state.errors.go(a, &*app.prw))
        {
            app.open_setting(Section::Claude);
            app.state
                .settings
                .send(SettingsAsk::SignIn(target), &*app.prw);
        }
        match self
            .activity_go
            .take()
            .and_then(|g| app.state.activity.go(g, &*app.prw))
        {
            Some(ActivityOut::Open(url)) => {
                WebUrl::open(ctx, &url);
            }
            Some(ActivityOut::Settings) => app.focus_pane(Pane::Settings),
            None => {}
        }
        if let Some(reveal) = self
            .logs_go
            .take()
            .and_then(|g| app.state.logs.go(g, &*app.prw))
        {
            app.state.errors.ask(&*app.prw, ErrorsAsk::Reveal(reveal));
        }
        match self
            .sessions_go
            .take()
            .and_then(|g| app.state.sessions.go(g, &*app.prw))
        {
            Some(SessionsOut::Press(action)) => app.send_card_action(action),
            Some(SessionsOut::Ask(ask)) => app.state.asking = Some(ask),
            None => {}
        }
        if let Some(go) = self.reviews_go.take() {
            Self::reviews(go, app, ctx);
        }
        if let Some(go) = self.queue_go.take() {
            Self::queue(go, app, ctx);
        }
        if self
            .usage_go
            .take()
            .is_some_and(|g| app.state.usage.go(g, &*app.prw))
        {
            app.state
                .folds
                .keep(&Folds::named("claude", "Model per kind"), true);
            app.open_setting(Section::Claude);
        }
        if self
            .recent_go
            .take()
            .is_some_and(|g| app.state.recent.go(g, &*app.prw))
        {
            app.state.update.open();
        }
        if let Some(go) = self.chat_go.take() {
            Self::chat(go, app, ctx);
        }
        for go in std::mem::take(&mut self.terminal_go) {
            let fallback = app.preferred_terminal_cwd();
            if let Some(copied) = app.state.terminal.go(go, &*app.prw, fallback) {
                ctx.copy_text(copied);
            }
        }
        if let Some(tool) = self.close_tool.take() {
            app.toggle_tool(tool);
        }
        if let Some(read) = self.tickets_read.take() {
            app.state.tickets.read(&*app.prw, read);
        }
        if let Some(go) = self.mentions_go.take() {
            app.state.mentions.go(go, &*app.prw);
        }
        app.state.settings.finish_frame(&mut self.settings_asks);
        for ask in self.settings_asks {
            if let SettingsAsk::ChatTabs(side) = ask {
                app.frame.chat_tabs = side;
            } else {
                app.state.settings_ask(ask, &*app.prw);
            }
        }
    }

    fn welcome(go: Go, app: &mut App) {
        match app.state.welcome.go(go) {
            WelcomeOut::Settings(section) => app.open_setting(section),
            WelcomeOut::SignIn(cli) => {
                app.open_setting(Section::Claude);
                app.state.settings.send(SettingsAsk::SignIn(cli), &*app.prw);
            }
            WelcomeOut::AddRepo => {
                app.state.add_repo.get_or_insert_with(AddRepo::new);
            }
            WelcomeOut::SettingsAsk(ask) => app.state.settings.send(ask, &*app.prw),
            WelcomeOut::PickProvider(cli) => {
                app.state.settings.send(
                    SettingsAsk::Set {
                        key: "sessions.cli".into(),
                        value: cli,
                    },
                    &*app.prw,
                );
                app.state.welcome.wait_for_setting_save();
            }
            WelcomeOut::Retry => app.state.welcome.read(&*app.prw),
        }
    }

    fn reviews(go: ReviewsGo, app: &mut App, ctx: &Context) {
        if go.picks_a_pr() {
            app.state.clicked = None;
        }
        match app.state.reviews.go(go, &*app.prw) {
            Some(ReviewsOut::CheckNow) => app.act(Act::CheckNow),
            Some(ReviewsOut::OpenDetail) => app.focus_pane(Pane::Detail),
            Some(ReviewsOut::Card(action)) => app.send_card_action(action),
            Some(ReviewsOut::AskNow(ask)) => app.state.review_ask = Some(ask),
            Some(ReviewsOut::Copy(prompt)) => ctx.copy_text(prompt),
            Some(ReviewsOut::Ask(ask)) => app.state.asking = Some(ask),
            Some(ReviewsOut::Watch(watch)) => {
                app.state.sessions.open(&*app.prw, watch.id, watch.name);
                app.focus_pane(Pane::Sessions);
            }
            Some(ReviewsOut::Stages(key)) => {
                app.state.expand = None;
                app.state.stages = Some(StagesView::open(&*app.prw, format!("{REVIEW}{key}")));
            }
            Some(ReviewsOut::Did {
                repo,
                number,
                panel,
            }) => {
                app.state.did = Some(DidView::open_key(&*app.prw, &repo, number, *panel));
            }
            Some(ReviewsOut::Merged(go)) => app.state.merged.go(go, &*app.prw),
            None => {}
        }
    }

    fn queue(go: QueueGo, app: &mut App, ctx: &Context) {
        match app.state.queue.go(go, &*app.prw) {
            Some(QueueOut::Open {
                key,
                opens: QueueOpens::Reviews,
            }) => {
                app.show_review(&key);
            }
            Some(QueueOut::Open {
                key,
                opens: QueueOpens::Mine,
            }) => {
                app.show_mine(key);
            }
            Some(QueueOut::Card(action)) => app.send_card_action(action),
            Some(QueueOut::Copy(prompt)) => ctx.copy_text(prompt),
            Some(QueueOut::Ask(ask)) => app.state.asking = Some(ask),
            None => {}
        }
    }

    fn chat(go: ChatGo, app: &mut App, ctx: &Context) {
        if let ChatGo::TabSide(side) = go {
            app.frame.chat_tabs = side;
            return;
        }
        if let ChatGo::TabWidth(width) = go {
            app.frame.chat_tab_width = ChatTabSide::clamp_width(width);
            return;
        }
        let draft_on = app.on_screen(Pane::Draft);
        match app.state.chats.go(go, &*app.prw, &*app.desk, draft_on) {
            Some(ChatOut::Open(using)) => app.open_chat(using),
            Some(ChatOut::Terminal(watch)) => {
                app.state.sessions.open(&*app.prw, watch.id, watch.name);
                app.focus_pane(Pane::Sessions);
            }
            Some(ChatOut::FocusDraft) => app.focus_pane(Pane::Draft),
            Some(ChatOut::CloseDraft) => app.close_pane(Pane::Draft),
            Some(ChatOut::Url(url)) => {
                WebUrl::open(ctx, &url);
            }
            Some(ChatOut::Ask(ask)) => app.state.asking = Some(ask),
            None => {}
        }
    }
}
