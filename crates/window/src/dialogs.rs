use crate::addrepo::{AddRepo, Picked};
use crate::ask::Ask;
use crate::busyask::BusyAsk;
use crate::did::DidView;
use crate::diddialog::DidDialog;
use crate::expanddialog::ExpandDialog;
use crate::mergedask::MergedAsk;
use crate::panelstate::PanelGo;
use crate::prw::{CardAction, Prw};
use crate::raisedialog::RaiseDialog;
use crate::reviewask::ReviewAsk;
use crate::screendialog::ScreenDialog;
use crate::search::{Found, Search, Sources};
use crate::settings::SettingsAsk;
use crate::shutdownask::ShutdownAsk;
use crate::stagesdialog::StagesDialog;
use crate::startask::StartAsk;
use crate::state::State;
use crate::tools::ToolAsk;
use crate::updateline::UpdateDialog;
use crate::waitform::WaitForm;
use crate::whatsnew::WhatsNewDialog;
use eframe::egui::Context;

pub struct Dialogs;

impl Dialogs {
    pub fn show(
        state: &mut State,
        ctx: &Context,
        prw: &dyn Prw,
    ) -> (Option<CardAction>, Option<PanelGo>, Vec<CardAction>) {
        let answered = Ask::show(ctx, &mut state.asking);
        let waited = WaitForm::show(ctx, &mut state.wait_form);
        ScreenDialog::show(ctx, &mut state.sessions.screen, prw);
        StagesDialog::show(ctx, &mut state.stages, prw);
        DidView::follow_reviews(&mut state.did, state.reviews.answer(), prw);
        DidDialog::show(ctx, &mut state.did, prw);
        ExpandDialog::show(ctx, &mut state.expand, state.tickets.answer.as_ref(), prw);
        state.tickets.asks.flush(prw);
        let started = StartAsk::show(ctx, &mut state.starting);
        let busy = BusyAsk::show(ctx, &mut state.busy);
        let mut resends = ReviewAsk::show(ctx, &mut state.review_ask);
        let panel_go = ShutdownAsk::show(ctx, &state.panel);
        UpdateDialog::show(ctx, &mut state.update, prw);
        WhatsNewDialog::show(ctx, &mut state.whats_new, &mut state.update_news, prw);
        if let Some(action) = RaiseDialog::show(ctx, &mut state.queue.raising) {
            resends.push(action);
        }
        MergedAsk::show(ctx, &mut state.merged, prw);
        #[cfg(feature = "dev")]
        state.dev_panes.show_dialogs(ctx);
        (answered.or(waited).or(started).or(busy), panel_go, resends)
    }

    pub fn show_add_repo(state: &mut State, ctx: &Context, prw: &dyn Prw) -> bool {
        match AddRepo::show(ctx, &mut state.add_repo, prw) {
            Some(Picked::Watched(_)) => {
                state.settings.tools.repos.refresh(prw);
                true
            }
            Some(Picked::Reference(folder)) => {
                state.settings_ask(
                    SettingsAsk::Tool(Box::new(ToolAsk::reference("refs.add", &folder))),
                    prw,
                );
                false
            }
            None => false,
        }
    }

    pub fn show_search(
        state: &mut State,
        tabs: crate::keys::TabNames,
        ctx: &Context,
        prw: &dyn Prw,
    ) -> Option<Found> {
        let sources = Sources::new(
            &state.settings.keys.table,
            tabs,
            if cfg!(feature = "plus") {
                state.my_prs.as_ref()
            } else {
                None
            },
            state.read_at,
            cfg!(feature = "plus") && state.jira_signed_in,
        );
        Search::show(ctx, &mut state.search, &sources, &mut state.tickets, prw)
    }
}
