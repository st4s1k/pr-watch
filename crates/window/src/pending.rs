use crate::prw::CardAction;
use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, TryRecvError};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Control {
    Rebase,
    AutoFix,
    AutoPush,
    RepoAutoReview,
    TicketAuto,
    Ticket(String),
    Review(String),
    Session(String),
    Word(String),
    Queue(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Intent {
    On(bool),
    Words(&'static str),
    Picked(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Listed {
    MyPrs,
    Tickets,
    Reviews,
    Sessions,
    Queue,
}

impl Control {
    pub fn list(&self) -> Listed {
        match self {
            Control::TicketAuto | Control::Ticket(_) => Listed::Tickets,
            Control::Review(_) => Listed::Reviews,
            Control::Session(_) => Listed::Sessions,
            Control::Queue(_) => Listed::Queue,
            Control::Rebase
            | Control::AutoFix
            | Control::AutoPush
            | Control::RepoAutoReview
            | Control::Word(_) => Listed::MyPrs,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Stage {
    Waits,
    Answered,
    Failed(String, u8),
}

const READS_A_REASON_STAYS: u8 = 1;

#[derive(Clone, Debug)]
struct Held {
    intent: Option<Intent>,
    stage: Stage,
}

pub struct Ended {
    pub action: CardAction,
    pub result: Result<String, String>,
}

type Answer = Receiver<Result<String, String>>;

#[derive(Default)]
pub struct Pending {
    held: BTreeMap<String, BTreeMap<Control, Held>>,
    flying: Vec<(CardAction, Answer)>,
    fresh: bool,
}

impl Pending {
    pub fn press(&mut self, action: CardAction, send: impl FnOnce(CardAction) -> Answer) -> bool {
        let keys = action.keys();
        if keys
            .iter()
            .any(|(control, target)| self.waits(control, target))
        {
            return false;
        }
        let intent = action.intent();
        for (control, target) in keys {
            let held = Held {
                intent: intent.clone(),
                stage: Stage::Waits,
            };
            self.held.entry(target).or_default().insert(control, held);
        }
        self.fresh = true;
        let receiver = send(action.clone());
        self.flying.push((action, receiver));
        true
    }

    pub fn poll(&mut self) -> Vec<Ended> {
        let mut ended = Vec::new();
        for (action, receiver) in std::mem::take(&mut self.flying) {
            let result = match receiver.try_recv() {
                Ok(result) => result,
                Err(TryRecvError::Empty) => {
                    self.flying.push((action, receiver));
                    continue;
                }
                Err(TryRecvError::Disconnected) => {
                    Err("Card action ended without an answer".to_string())
                }
            };
            match &result {
                Ok(words) => self.answered(&action, words),
                Err(why) => self.fail(&action.keys(), why),
            }
            ended.push(Ended { action, result });
        }
        ended
    }

    fn answered(&mut self, action: &CardAction, words: &str) {
        for (control, target) in action.keys() {
            if control == Control::Rebase {
                let own = format!("{}: ", target.replacen('#', " #", 1));
                if let Some(line) = words.split("; ").find(|line| line.starts_with(&own)) {
                    self.fail(&[(control, target)], line);
                    continue;
                }
            }
            let Some(controls) = self.held.get_mut(&target) else {
                continue;
            };
            if controls
                .get(&control)
                .is_some_and(|held| held.intent.is_some())
            {
                if let Some(held) = controls.get_mut(&control) {
                    held.stage = Stage::Answered;
                }
            } else {
                controls.remove(&control);
            }
            if controls.is_empty() {
                self.held.remove(&target);
            }
        }
    }

    pub fn fail(&mut self, keys: &[(Control, String)], why: &str) {
        for (control, target) in keys {
            let held = Held {
                intent: None,
                stage: Stage::Failed(why.to_string(), 0),
            };
            self.held
                .entry(target.clone())
                .or_default()
                .insert(control.clone(), held);
        }
        self.fresh = true;
    }

    pub fn listed(&mut self, list: Listed) {
        for controls in self.held.values_mut() {
            controls.retain(|control, held| {
                if control.list() != list {
                    return true;
                }
                match &mut held.stage {
                    Stage::Answered => false,
                    Stage::Failed(_, reads) => {
                        *reads += 1;
                        *reads <= READS_A_REASON_STAYS
                    }
                    Stage::Waits => true,
                }
            });
        }
        self.held.retain(|_, controls| !controls.is_empty());
    }

    fn held(&self, control: &Control, target: &str) -> Option<&Held> {
        self.held.get(target)?.get(control)
    }

    pub fn intent(&self, control: &Control, target: &str) -> Option<Intent> {
        self.held(control, target)?.intent.clone()
    }

    pub fn waits(&self, control: &Control, target: &str) -> bool {
        self.held(control, target)
            .is_some_and(|held| held.stage == Stage::Waits)
    }

    pub fn reason(&self, control: &Control, target: &str) -> Option<&str> {
        match &self.held(control, target)?.stage {
            Stage::Failed(why, _) => Some(why),
            Stage::Waits | Stage::Answered => None,
        }
    }

    pub fn clear_reasons(&mut self, control: &Control, targets: &[String]) {
        for target in targets {
            if let Some(controls) = self.held.get_mut(target) {
                if controls
                    .get(control)
                    .is_some_and(|held| matches!(held.stage, Stage::Failed(..)))
                {
                    controls.remove(control);
                }
                if controls.is_empty() {
                    self.held.remove(target);
                }
            }
        }
    }

    pub fn is_waiting(&self) -> bool {
        !self.flying.is_empty()
    }

    pub fn take_fresh(&mut self) -> bool {
        std::mem::take(&mut self.fresh)
    }
}
