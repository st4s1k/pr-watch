// What an opened My PRs card can ask of the window besides a press for `prw`: a fold kept, a question over the window, the
// screen of a session, a Stages map, What it did, a Rebase question, the form of a wait. The card draws; the window does these
// once a frame, after the panes (`App`). These are the window's own state borrowed for the frame the card is drawn in.
use crate::ask::Ask;
use crate::did::DidPanel;
use crate::folds::Folds;
use crate::myprs::Card;
use crate::pending::Pending;
use crate::rebaseask::RebaseState;
use crate::rowactions::Show;
use crate::sessions::Watch;
use crate::state::State;
use crate::waitform::WaitForm;

pub struct Outs<'a> {
    pub folds: &'a mut Folds,
    pub asking: &'a mut Option<Ask>,
    pub watch: &'a mut Option<Watch>,
    pub show: &'a mut Option<Show>,
    /// What it did pressed: the PR and the pass's panel `prw` worded.
    pub did_wanted: &'a mut Option<(String, u32, DidPanel)>,
    /// The PRs Rebase now or Rebase all behind was pressed for.
    pub rebase: &'a mut Option<Vec<String>>,
    pub wait: &'a mut Option<WaitForm>,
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
            wait_form,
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
            wait: wait_form,
            pending,
            rebase_reading: rebase,
        };
        (card, outs)
    }
}
