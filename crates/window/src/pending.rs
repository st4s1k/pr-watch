use crate::app::App;
use crate::ask::Ask;
use crate::busyask::{BusyAsk, BusyQuestion};
use crate::pane::Pane;
use crate::prw::{CardAction, Told};
use crate::raise::Raise;
use crate::reading::Reading;
use crate::reviewnow::Pressed;
use crate::said::{Press, Said};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::Receiver;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Control {
    Rebase,
    AutoFix,
    AutoPush,
    RepoAutoReview,
    AutoReview,
    PrAutoReview(Listed),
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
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
            Control::PrAutoReview(list) => *list,
            Control::Rebase
            | Control::AutoFix
            | Control::AutoPush
            | Control::RepoAutoReview
            | Control::AutoReview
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
    Words(String),
    Busy(Box<BusyQuestion>),
    Raise(Box<Raise>),
    Ask {
        title: String,
        sub: String,
        yes: String,
    },
}

impl Heard {
    pub fn words(&self) -> &str {
        match self {
            Heard::Words(words) => words,
            Heard::Busy(_) | Heard::Raise(_) | Heard::Ask { .. } => "",
        }
    }
}

impl From<String> for Heard {
    fn from(words: String) -> Self {
        Heard::Words(words)
    }
}

impl From<Pressed> for Heard {
    fn from(pressed: Pressed) -> Self {
        match pressed.busy {
            Some(question) => Heard::Busy(Box::new(question)),
            None => Heard::Words(pressed.message),
        }
    }
}

pub trait Flight {
    fn land(&self) -> Option<Result<Heard, String>>;
}

impl<T: Into<Heard>> Flight for Receiver<Result<T, String>> {
    fn land(&self) -> Option<Result<Heard, String>> {
        Reading::recv(self, "Card action").map(|result| result.map(Into::into))
    }
}

impl Flight for Receiver<Told> {
    fn land(&self) -> Option<Result<Heard, String>> {
        Reading::<Told>::recv_raw(self).map(|outcome| match outcome {
            Some(told) => match Raise::of(&told) {
                Some(ask) => Ok(Heard::Raise(Box::new(ask))),
                None if told.body["ask"].is_object() => {
                    let ask = &told.body["ask"];
                    Ok(Heard::Ask {
                        title: ask["title"].as_str().unwrap_or_default().into(),
                        sub: ask["sub"].as_str().unwrap_or_default().into(),
                        yes: ask["yes"].as_str().unwrap_or("Yes").into(),
                    })
                }
                None if told.ok => Ok(Heard::Words(told.message())),
                None => Err(told.message()),
            },
            None => Err("The press ended without an answer".to_string()),
        })
    }
}

pub struct Ended {
    pub action: CardAction,
    pub result: Result<Heard, String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Refresh {
    Repos,
    Sessions,
    Tickets,
    Queue,
    ReviewNow,
    Reviews,
    MyPrs,
}

#[derive(Default)]
pub struct PendingDone {
    pub refresh: BTreeSet<Refresh>,
    pub resends: Vec<CardAction>,
    pub busy: Option<BusyAsk>,
    pub raising: Option<Raise>,
    pub asking: Option<Ask>,
    pub review_now_refused: Vec<(String, String)>,
}

impl PendingDone {
    pub fn apply(self, app: &mut App) {
        for action in self.resends {
            app.send_card_action(action);
        }
        if let Some(busy) = self.busy {
            app.state.busy = Some(busy);
        }
        if let Some(ask) = self.raising {
            app.state.queue.raising = Some(ask);
        }
        if let Some(ask) = self.asking {
            app.state.asking = Some(ask);
        }
        for (key, why) in self.review_now_refused {
            app.state.reviews.now.refuse(&key, why);
        }
        for what in self.refresh {
            match what {
                Refresh::Repos => app.state.settings.tools.repos.refresh(&*app.prw),
                Refresh::Sessions => app.state.sessions.refresh(&*app.prw),
                Refresh::Tickets => app.state.tickets.read_after_press(&*app.prw),
                Refresh::Queue => app.state.queue.read_after_press(&*app.prw),
                Refresh::ReviewNow => app.state.reviews.read_after_press(&*app.prw),
                Refresh::Reviews if app.on_screen(Pane::Reviews) => {
                    app.state.reviews.refresh(&*app.prw);
                }
                Refresh::Reviews => {}
                Refresh::MyPrs => app.read_my_prs_fresh(),
            }
        }
    }
}

#[derive(Default)]
pub struct Pending {
    held: BTreeMap<String, BTreeMap<Control, Held>>,
    flying: Vec<(CardAction, Box<dyn Flight>)>,
    fresh: bool,
}

impl Pending {
    pub fn press(
        &mut self,
        action: CardAction,
        send: impl FnOnce(CardAction) -> Box<dyn Flight>,
    ) -> bool {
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
        let flight = send(action.clone());
        self.flying.push((action, flight));
        true
    }

    pub fn poll(&mut self) -> Vec<Ended> {
        let mut ended = Vec::new();
        for (action, flight) in std::mem::take(&mut self.flying) {
            let Some(result) = flight.land() else {
                self.flying.push((action, flight));
                continue;
            };
            match &result {
                Ok(heard) => self.answered(&action, heard.words()),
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

    pub fn poll_cards(&mut self, said: &mut Said) -> PendingDone {
        let mut done = PendingDone::default();
        for Ended { action, result } in self.poll() {
            done.refresh.insert(Refresh::MyPrs);
            if matches!(action, CardAction::Ticket { .. }) {
                done.refresh.insert(Refresh::Tickets);
            }
            if matches!(
                action,
                CardAction::Approve { .. }
                    | CardAction::Press { .. }
                    | CardAction::Busy { .. }
                    | CardAction::HeldMine { .. }
                    | CardAction::ReviewResume { .. }
            ) {
                done.refresh.insert(Refresh::Reviews);
            }
            if matches!(
                action,
                CardAction::Press { .. }
                    | CardAction::Busy { .. }
                    | CardAction::HeldMine { .. }
                    | CardAction::ReviewResume { .. }
                    | CardAction::Queue { .. }
            ) {
                done.refresh.insert(Refresh::Queue);
            }
            if matches!(action, CardAction::Session { .. }) {
                done.refresh.insert(Refresh::Sessions);
            }
            if matches!(
                action,
                CardAction::RepoAutoReview { .. } | CardAction::AutoReview { .. }
            ) && result.is_ok()
            {
                done.refresh.insert(Refresh::Repos);
            }
            if matches!(
                action,
                CardAction::ReviewNow { .. }
                    | CardAction::ReviewResume { .. }
                    | CardAction::PrAutoReview { .. }
            ) {
                done.refresh.insert(Refresh::ReviewNow);
            }
            self.finish_card(&mut done, said, action, result);
        }
        done
    }

    fn finish_card(
        &mut self,
        done: &mut PendingDone,
        said: &mut Said,
        action: CardAction,
        result: Result<Heard, String>,
    ) {
        if result.is_ok() {
            said.worked(&Press::Card(action.keys()));
        }
        match result {
            Ok(Heard::Words(_)) => {}
            Ok(Heard::Busy(question)) => match question.kept.clone() {
                Some(how) => {
                    if let Some(press) = question.answer(&how, false) {
                        done.resends.push(press);
                    }
                }
                None => done.busy = Some(BusyAsk::new(*question)),
            },
            Ok(Heard::Raise(ask)) => done.raising = Some(*ask),
            Ok(Heard::Ask { title, sub, yes }) => {
                if let CardAction::ReviewResume {
                    key, repo, number, ..
                } = action
                {
                    done.asking = Some(Ask::calm(
                        &title,
                        &sub,
                        &yes,
                        CardAction::ReviewResume {
                            key,
                            repo,
                            number,
                            force: true,
                        },
                    ));
                }
            }
            Err(why) => match &action {
                CardAction::ReviewNow { key, .. } => {
                    for (control, target) in action.keys() {
                        self.clear_reasons(&control, &[target]);
                    }
                    done.review_now_refused.push((key.clone(), why));
                }
                CardAction::Queue { .. } => {}
                CardAction::AutoFix { .. }
                | CardAction::AutoPush { .. }
                | CardAction::Press { .. }
                | CardAction::Start { .. }
                | CardAction::Approve { .. }
                | CardAction::Session { .. }
                | CardAction::Busy { .. }
                | CardAction::HeldMine { .. }
                | CardAction::ReviewResume { .. }
                | CardAction::Ticket { .. }
                | CardAction::Mine { .. }
                | CardAction::RepoAutoReview { .. }
                | CardAction::AutoReview { .. }
                | CardAction::PrAutoReview { .. } => {
                    said.failed(Press::Card(action.keys()), why);
                }
            },
        }
    }
}
