use crate::ask::Ask;
use crate::claimask::ClaimTarget;
use crate::did::DidPanel;
use crate::folds::Folds;
use crate::myprs::Card;
use crate::pending::Pending;
use crate::rebaseask::RebaseState;
use crate::reviewask::ReviewAsk;
use crate::rowactions::Show;
use crate::sessions::Watch;
use crate::state::State;
use crate::waitform::WaitForm;

pub struct Outs<'a> {
    pub folds: &'a mut Folds,
    pub asking: &'a mut Option<Ask>,
    pub watch: &'a mut Option<Watch>,
    pub show: &'a mut Option<Show>,
    pub did_wanted: &'a mut Option<(String, prw_types::PrNumber, DidPanel)>,
    pub rebase: &'a mut Option<Vec<String>>,
    pub claim_wanted: &'a mut Option<ClaimTarget>,
    pub wait: &'a mut Option<WaitForm>,
    pub review_ask: &'a mut Option<ReviewAsk>,
    pub pending: &'a Pending,
    pub rebase_reading: &'a RebaseState,
}

impl<'a> Outs<'a> {
    pub fn of(state: &'a mut State) -> (Option<&'a Card>, Self) {
        let State {
            my_prs,
            selected,
            folds,
            asking,
            watch,
            show,
            did_wanted,
            rebase_wanted,
            claim_wanted,
            wait_form,
            review_ask,
            pending,
            rebase,
            ..
        } = state;
        let card = selected
            .as_deref()
            .and_then(|key| my_prs.as_ref()?.band.card(key));
        let outs = Outs {
            folds,
            asking,
            watch,
            show,
            did_wanted,
            rebase: rebase_wanted,
            claim_wanted,
            wait: wait_form,
            review_ask,
            pending,
            rebase_reading: rebase,
        };
        (card, outs)
    }
}
