use prw_action::action::FixButton;
use prw_core::table::{TableDef, Who};
use prw_pr::engine::PR;
use prw_pr::event::PrEvent;
use prw_pr::jobs::Job;
use prw_pr::pr::Pr;
use prw_push::checkout::Press as CheckoutPress;
use prw_store::checkouts::{FIX_STOPPED, REBASE_STOPPED, UNSAVED};
use prw_store::decision::{Change, Decision, Move};
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;

use crate::press::{Said, PUSH_SWITCH};
use crate::Error;

pub(crate) const FINDINGS_UNREAD: &str =
    "PR Watch cannot read this PR's findings now; press again in a moment";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwitchKind {
    AutoFix,
    AutoPush,
}

impl SwitchKind {
    pub fn parse(name: &str) -> Option<Self> {
        if name == prw_pr::autofix::SWITCH {
            Some(Self::AutoFix)
        } else if name == PUSH_SWITCH {
            Some(Self::AutoPush)
        } else {
            None
        }
    }
}

pub struct CardSwitchSnap {
    pub exists_and_mine: bool,
    pub pr: PrKey,
    pub switch: Option<SwitchKind>,
    pub on: bool,
}

pub struct PushSwitchSnap {
    pub auto_push_enabled: bool,
    pub auto_fix_on: bool,
    pub on: bool,
    pub toast: String,
}

pub struct SentOnSnap {
    pub key: String,
    pub pr_state: Pr,
    pub pr_version: i64,
    pub pr_why: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UnsavedPressAction {
    FinishKeep { done: String, held: Option<String> },
    FinishThrow { done: String, held: Option<String> },
    StartSession,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendRefusal {
    PrGone,
    Unreadable,
    NothingOpen,
    NoSession,
    Stopped,
}

impl SendRefusal {
    pub(crate) fn of(why: &Error) -> Self {
        if why.pr_gone() {
            Self::PrGone
        } else {
            Self::Unreadable
        }
    }

    pub fn passes(self) -> bool {
        !matches!(self, Self::PrGone | Self::NothingOpen)
    }
}

pub struct Refused {
    pub kind: SendRefusal,
    pub said: Said,
}

impl Refused {
    pub fn of(kind: SendRefusal, line: String) -> Self {
        Self {
            kind,
            said: (false, line),
        }
    }
}

pub struct SendOpenSnap {
    pub picture_readable: bool,
    pub items_readable: bool,
    pub empty: bool,
}

pub struct SendPlanSnap {
    pub toast: String,
    pub open: SendOpenSnap,
    pub holder_id: Option<String>,
    pub waiting_on: String,
    pub telling_stopped: bool,
}

pub struct CheckedPr {
    pub key: String,
    pub toast: String,
}

pub struct PressRule;

impl PressRule {
    pub fn check_pr(
        has_repo: bool,
        number: u64,
        key: String,
        toast: String,
        is_open: bool,
        mine: bool,
    ) -> Result<CheckedPr, Error> {
        if !has_repo || number == 0 {
            return Err(Error::NoPr);
        }
        if is_open && mine {
            Ok(CheckedPr { key, toast })
        } else {
            Err(Error::NotYours(toast))
        }
    }

    pub fn decide_card_switch(snap: CardSwitchSnap) -> Option<FixButton<'static>> {
        if !snap.exists_and_mine {
            return None;
        }
        match snap.switch? {
            SwitchKind::AutoFix => Some(FixButton::AutoFix {
                pr: snap.pr,
                on: snap.on,
            }),
            SwitchKind::AutoPush => Some(FixButton::AutoPush {
                pr: snap.pr,
                on: snap.on,
            }),
        }
    }

    pub fn decide_switch(global_on: bool, on: bool, toast: &str) -> Result<String, Said> {
        if !global_on {
            return Err((false, format!("{toast}: Auto-fix is off in Settings")));
        }
        if on {
            Ok(format!(
                "{toast}: Auto-fix on: its open work goes to a session by itself"
            ))
        } else {
            Ok(format!(
                "{toast}: Auto-fix off: nothing goes to a session by itself"
            ))
        }
    }

    pub fn decide_push_switch(snap: &PushSwitchSnap) -> Result<String, Said> {
        let toast = &snap.toast;
        if !snap.auto_push_enabled {
            return Err((false, format!("{toast}: Auto-push is off in Settings")));
        }
        if !snap.auto_fix_on {
            return Err((
                false,
                format!("{toast}: its Auto-fix is off: nothing is pushed by itself"),
            ));
        }
        if snap.on {
            Ok(format!(
                "{toast}: Auto-push on: PR Watch pushes at its next turn once every finding is settled and your session said its fixes are staged"
            ))
        } else {
            Ok(format!(
                "{toast}: Auto-push off: the settled fixes stay staged for your push"
            ))
        }
    }

    pub fn decide_unsaved_press(
        how: CheckoutPress,
        held: Option<&str>,
        toast: &str,
    ) -> UnsavedPressAction {
        match (how, held) {
            (CheckoutPress::Keep, None) => UnsavedPressAction::StartSession,
            (CheckoutPress::Keep, Some(claim)) => UnsavedPressAction::FinishKeep {
                done: format!("{toast}: changes kept"),
                held: Some(claim.to_string()),
            },
            (CheckoutPress::Throw, held_claim) => UnsavedPressAction::FinishThrow {
                done: format!("{toast}: leftover files set aside, its copy is at the PR's head"),
                held: held_claim.map(str::to_string),
            },
        }
    }

    pub fn decide_sent_on(snap: &SentOnSnap, table: &TableDef) -> Option<(Decision<()>, bool)> {
        if snap.pr_state != Pr::YourCall || !snap.pr_why.contains(UNSAVED) {
            return None;
        }
        let rebase = if snap.pr_why.starts_with(FIX_STOPPED) {
            false
        } else if snap.pr_why.starts_with(REBASE_STOPPED) {
            true
        } else {
            return None;
        };
        let to = if rebase { Pr::BehindMain } else { Pr::Fixing };
        let fallback = if rebase {
            PrEvent::MainMoved
        } else {
            PrEvent::FixAgain
        };
        let event =
            PrEvent::between(table, snap.pr_state.id(), to.id(), Who::You).unwrap_or(fallback);
        let decision = Decision {
            changes: vec![Change::Move(Move {
                tbl: PR,
                key: snap.key.clone(),
                event: event.as_str(),
                by: Who::You,
                why: "Leftover files set aside".into(),
                job_kind: Job::kind_in(to),
                read: snap.pr_version,
            })],
            actions: Vec::new(),
        };
        Some((decision, rebase))
    }

    pub fn decide_send_gate(snap: &SendPlanSnap) -> Result<(), Refused> {
        let toast = &snap.toast;
        if !snap.open.picture_readable {
            return Err(Refused::of(
                SendRefusal::Unreadable,
                Error::Unreadable(toast.clone()).to_string(),
            ));
        }
        if !snap.open.items_readable {
            return Err(Refused::of(
                SendRefusal::Unreadable,
                format!("{toast}: {FINDINGS_UNREAD}"),
            ));
        }
        if snap.open.empty {
            return Err(Refused::of(
                SendRefusal::NothingOpen,
                format!("{toast}: no open findings to send"),
            ));
        }
        let Some(id) = &snap.holder_id else {
            return Err(Refused::of(
                SendRefusal::NoSession,
                format!("{toast}: no session on {} to tell", snap.waiting_on),
            ));
        };
        if snap.telling_stopped {
            return Err(Refused::of(
                SendRefusal::Stopped,
                format!("{toast}: you stopped telling {id}: Tell again first"),
            ));
        }
        Ok(())
    }

    pub fn decide_push_button_outcome(
        result: Result<prw_push::push::Outcome, Failure>,
        toast: &str,
    ) -> Said {
        match result {
            Ok(prw_push::push::Outcome::Pushed) => (true, format!("{toast}: pushed")),
            Ok(prw_push::push::Outcome::LeaseLost) => (
                false,
                format!("{toast}: not pushed, the branch moved meanwhile"),
            ),
            Ok(prw_push::push::Outcome::Refused(why)) => {
                (false, format!("{toast}: push refused: {why}"))
            }
            Err(why) => (false, format!("{toast}: {}", why.line)),
        }
    }
}

#[cfg(test)]
#[path = "tests/press.rs"]
mod tests;
