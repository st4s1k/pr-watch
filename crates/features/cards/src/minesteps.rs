use std::fmt::Write as _;

use crate::cardthread::{TellState, ThreadOwner, ThreadOwnerKind};
use crate::mergeline::MergeLineKind;
use prw_answers::cardsessions::LiveSession;
use prw_answers::myprs::CardStep;
use prw_pr::pr::Pr;

use crate::mineentry::{already_there, said_str, short, span, Entry};
use crate::mineitems::MineItems;
use crate::minetell::MineTell;
use crate::owncard::OwnCard;
use crate::ready::{ReadyKind, ReadyOwner, ReadyPoint};
use crate::tag::Tag;
use crate::teammate::{CiState, ReviewDecision};

const CHECK: &str = "check:";

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Done,
    Stuck,
    Run,
    You,
    Waits,
    Wait,
}

impl State {
    fn name(self) -> &'static str {
        match self {
            State::Done => "done",
            State::Stuck => "stuck",
            State::Run => "run",
            State::You => "you",
            State::Waits => "waits",
            State::Wait => "wait",
        }
    }

    fn word(self) -> &'static str {
        match self {
            State::Done => "done",
            State::Stuck => "stuck",
            State::Run => "running",
            State::You => "yours",
            State::Waits => "waits",
            State::Wait => "ahead",
        }
    }
}

pub(crate) struct Step {
    name: &'static str,
    state: State,
    fact: String,
    clock: String,
    since: String,
    with: String,
    url: String,
    push: usize,
    person: bool,
    life: &'static str,
    doing: String,
    doing_since: String,
    doing_clock: String,
    said: String,
    session: String,
    session_name: String,
}

impl Step {
    fn new(name: &'static str, state: State, fact: impl Into<String>) -> Step {
        Step {
            name,
            state,
            fact: fact.into(),
            clock: String::new(),
            since: String::new(),
            with: String::new(),
            url: String::new(),
            push: 0,
            person: false,
            life: "",
            doing: String::new(),
            doing_since: String::new(),
            doing_clock: String::new(),
            said: String::new(),
            session: String::new(),
            session_name: String::new(),
        }
    }

    fn lead(&self) -> &str {
        let tail = if self.with.is_empty() {
            &self.clock
        } else {
            &self.with
        };
        self.fact.strip_suffix(tail.as_str()).unwrap_or(&self.fact)
    }

    fn label(&self) -> String {
        let said = [self.state.word(), self.fact.as_str()];
        let said: Vec<&str> = said.into_iter().filter(|part| !part.is_empty()).collect();
        let mut label = format!("{}: {}", self.name, said.join(", "));
        if self.push > 0 {
            let _ = write!(label, " · fixed {}", self.push);
        }
        if !self.doing.is_empty() {
            let _ = write!(label, ", {}", self.doing);
            if !self.doing_clock.is_empty() {
                let _ = write!(label, " · {}", self.doing_clock);
            }
        }
        label
    }

    fn card_step(self) -> CardStep {
        let lead = self.lead().to_string();
        let label = self.label();
        CardStep {
            name: self.name.to_string(),
            state: self.state.name().to_string(),
            word: self.state.word().to_string(),
            fact: self.fact,
            lead,
            clock: self.clock,
            since: self.since,
            life: self.life.to_string(),
            doing: self.doing,
            doing_since: self.doing_since,
            doing_clock: self.doing_clock,
            said: self.said,
            session: self.session,
            session_name: self.session_name,
            url: self.url,
            label,
        }
    }
}

struct Point {
    kind: ReadyKind,
    yours: bool,
    short: String,
}

pub struct MineSteps<'a> {
    pr: Entry<'a>,
    now: i64,
}

impl<'a> MineSteps<'a> {
    pub fn of_typed(pr: &'a OwnCard, now: i64) -> Vec<CardStep> {
        Self::of(pr, now).into_iter().map(Step::card_step).collect()
    }

    fn of(pr: &'a OwnCard, now: i64) -> Vec<Step> {
        let steps = MineSteps { pr: Entry(pr), now };
        let review = steps.review();
        let fix = match review.state {
            State::Done => steps.fix(),
            _ if steps.checks_failing() => steps.fix(),
            State::Stuck | State::Run | State::You | State::Waits | State::Wait => {
                Step::new("Fix", State::Wait, "after the review")
            }
        };
        let push = match fix.state {
            State::Done => steps.push(),
            State::Stuck | State::Run | State::You | State::Waits | State::Wait => {
                Step::new("Push", State::Wait, "after the fixes")
            }
        };
        let merge = steps.merge(push.state == State::Done);
        [review, fix, push, merge]
            .into_iter()
            .map(|step| steps.alive(step))
            .collect()
    }

    fn when(&self, stamp: Option<&str>) -> String {
        said_str(stamp, self.now)
    }

    fn tell(&self) -> Option<&TellState> {
        self.pr.thread.as_ref().and_then(|t| t.tell.as_ref())
    }

    fn owners(&self) -> Vec<&ThreadOwner> {
        let Some(thread) = &self.pr.thread else {
            return Vec::new();
        };
        thread
            .owners
            .iter()
            .filter(|(id, _)| !id.starts_with(CHECK))
            .map(|(_, owner)| owner)
            .collect()
    }

    fn line(&self, step: &Step) -> Option<&LiveSession> {
        let fix = step.name == "Fix";
        self.pr.sessions.live.iter().find(|line| line.fix == fix)
    }

    fn review(&self) -> Step {
        let pr = &self.pr;
        let bg = pr.note.background.as_ref();
        let running = bg.is_some_and(|bg| bg.phase == "reviewing");
        let held = bg.is_some_and(|bg| bg.paused.as_deref().is_some_and(|s| !s.is_empty()));
        let (state, fact) = if running && held {
            (State::Wait, "paused".to_string())
        } else if running && bg.is_some_and(|bg| bg.activity.asking) {
            (State::Run, "may ask you".to_string())
        } else if running {
            let since = self.when(bg.map(|bg| bg.started_at.as_str()));
            (State::Run, format!("since {since}"))
        } else if pr.current() {
            (State::Done, self.found())
        } else if pr.note.queued.is_some() {
            (State::Wait, "queued".to_string())
        } else if pr.review.is_some() {
            (State::Wait, "new push".to_string())
        } else if pr.starts_by_itself {
            (State::Wait, "starts by itself".to_string())
        } else {
            (State::Wait, "not yet".to_string())
        };
        Step::new("Review", state, fact)
    }

    fn found(&self) -> String {
        let review = self.pr.review.as_ref();
        let has_findings = review.is_some_and(|r| !r.findings.is_empty());
        let count = match self.pr.found_findings().len() {
            0 => Tag::clean(has_findings).words().to_lowercase(),
            found => format!("{found} found"),
        };
        let when = self.when(review.and_then(|r| r.reviewed_at.as_deref()));
        [when, count]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" · ")
    }

    fn checks_failing(&self) -> bool {
        self.pr.state == Pr::CheckFailing
    }

    fn fix(&self) -> Step {
        let pr = &self.pr;
        if self.checks_failing() {
            return match self.line(&Step::new("Fix", State::Run, "")) {
                Some(_) => Step::new("Fix", State::Run, format!("fixing {}", self.failing())),
                None => Step::new("Fix", State::Wait, "no session at work".to_string()),
            };
        }
        let all = pr.review.as_ref().map_or(0, |r| {
            r.findings.iter().filter(|f| !already_there(f)).count()
        });
        let left = pr.open_findings().len();
        let comments = pr.from_reviewers.threads.len();
        let team = pr.open_comments().len();
        let changes = MineItems::of(pr.0).changes().len();
        let settled = (all - left) + (comments - team);
        if left == 0 && team == 0 && changes == 0 {
            let fact = if all == 0 && comments == 0 {
                "nothing to fix".to_string()
            } else {
                format!("{settled} settled")
            };
            return Step::new("Fix", State::Done, fact);
        }
        let owners = self.owners();
        let step = self.holder(&owners);
        let on_it =
            kind(&owners, ThreadOwnerKind::Idle).or_else(|| kind(&owners, ThreadOwnerKind::OnIt));
        Step {
            fact: format!("{settled} of {} · {}", all + comments + changes, step.fact),
            since: on_it
                .and_then(|owner| owner.since.as_deref())
                .unwrap_or("")
                .to_string(),
            ..step
        }
    }

    fn failing(&self) -> String {
        let names: Vec<&str> = self
            .pr
            .ci
            .failing
            .iter()
            .filter(|check| check.required)
            .map(|check| check.name.as_str())
            .collect();
        if names.is_empty() {
            "the check".to_string()
        } else {
            names.join(", ")
        }
    }

    fn holder(&self, owners: &[&ThreadOwner]) -> Step {
        let pr = &self.pr;
        let tell = self.tell();
        let fix = |state, fact: String| Step::new("Fix", state, fact);
        if kind(owners, ThreadOwnerKind::Stuck).is_some() {
            return fix(State::Stuck, "stuck".to_string());
        }
        if pr.state == Pr::YourCall {
            return fix(State::You, "your call".to_string());
        }
        if let Some(owner) = kind(owners, ThreadOwnerKind::Idle) {
            let clock = span(owner.since.as_deref().unwrap_or(""), self.now);
            return Step {
                clock: clock.clone(),
                ..fix(State::Waits, format!("idle {clock}"))
            };
        }
        if let Some(owner) = kind(owners, ThreadOwnerKind::OnIt) {
            let clock = span(owner.since.as_deref().unwrap_or(""), self.now);
            return Step {
                clock: clock.clone(),
                ..fix(State::Run, format!("on it {clock}"))
            };
        }
        if let Some(owner) = kind(owners, ThreadOwnerKind::Sent) {
            return fix(
                State::Run,
                format!("told {}", self.when(owner.at.as_deref())),
            );
        }
        if let Some(owner) = kind(owners, ThreadOwnerKind::Holds) {
            return fix(State::Run, format!("with {}", owner.who));
        }
        if let Some(tell) = tell.filter(|tell| MineTell::telling(tell)) {
            let short = short(tell.name.as_deref().unwrap_or(""), &pr.repo);
            return Step {
                with: short.clone(),
                ..fix(State::Run, format!("with {short}"))
            };
        }
        if let Some(line) = self.line(&Step::new("Fix", State::Run, "")) {
            let short = short(&line.who, &pr.repo);
            return fix(State::Run, format!("with {short}"));
        }
        if !pr.calls.is_empty() {
            return fix(State::You, "your call".to_string());
        }
        if pr.own_flags.auto_fix {
            return fix(State::Wait, "PR Watch starts a session".to_string());
        }
        fix(State::You, "yours".to_string())
    }

    fn push(&self) -> Step {
        let pr = &self.pr;
        if !pr.fixed_locally() {
            let head: String = pr.head.chars().take(7).collect();
            let fact = if head.is_empty() {
                "nothing to push".to_string()
            } else {
                format!("pushed {head}")
            };
            return Step {
                push: self.pushed(),
                ..Step::new("Push", State::Done, fact)
            };
        }
        if pr.fix_push.line.as_ref().is_some_and(|line| line.needs) {
            return Step::new("Push", State::You, "held");
        }
        if pr.own_flags.auto_fix && pr.fix_push.on {
            let state = if pr.conflict_waits() {
                State::Wait
            } else {
                State::Run
            };
            return Step::new("Push", state, "Auto-push");
        }
        Step::new("Push", State::You, "yours to push")
    }

    fn pushed(&self) -> usize {
        let Some(line) = &self.pr.fix_push.line else {
            return 0;
        };
        let count = line.ids.len();
        let ours = line
            .sha
            .as_deref()
            .is_some_and(|sha| !sha.is_empty() && sha == self.pr.head);
        if ours {
            count
        } else {
            0
        }
    }

    fn merge(&self, now_due: bool) -> Step {
        let pr = &self.pr;
        if !now_due {
            return Step::new("Merge", State::Wait, "after the push");
        }
        let points: Vec<Point> = self
            .points()
            .into_iter()
            .filter(|point| point.kind != ReadyKind::Merge)
            .collect();
        if let Some(first) = points.first() {
            let state = if points.iter().any(|point| point.yours) {
                State::You
            } else if points
                .iter()
                .all(|point| matches!(point.kind, ReadyKind::Approval | ReadyKind::Running))
            {
                State::Wait
            } else if first.kind == ReadyKind::Reviewing {
                State::Run
            } else {
                State::Waits
            };
            return Step::new("Merge", state, first.short.clone());
        }
        let waits = self.waits();
        let fact = waits
            .iter()
            .map(|wait| wait.0)
            .collect::<Vec<_>>()
            .join(", ");
        if !waits.is_empty() {
            let state = if waits.iter().any(|wait| wait.1) {
                State::You
            } else {
                State::Waits
            };
            return Step {
                person: waits.iter().all(|wait| wait.2),
                ..Step::new("Merge", state, fact)
            };
        }
        let Some(merge) = &pr.merge else {
            return Step::new("Merge", State::You, "yours to merge");
        };
        match merge.kind {
            MergeLineKind::MergeYou => Step {
                url: merge.url.clone().unwrap_or_default(),
                ..Step::new("Merge", State::You, "Merge on GitHub ↗")
            },
            MergeLineKind::Ready => Step::new("Merge", State::Run, "merges next"),
            MergeLineKind::Held => Step::new("Merge", State::You, "held"),
            MergeLineKind::Refused => {
                let state = if merge.yours == Some(true) {
                    State::You
                } else {
                    State::Waits
                };
                Step::new("Merge", state, "refused")
            }
            MergeLineKind::Blocked => Step::new("Merge", State::You, "blocked"),
            MergeLineKind::Base => Step::new("Merge", State::You, "another base"),
            MergeLineKind::Merged => Step::new("Merge", State::Done, "merged"),
            MergeLineKind::Waits => {
                let waiting = merge.text.as_str();
                let said = waiting
                    .strip_prefix("waits: ")
                    .or_else(|| waiting.strip_prefix("waits for "))
                    .unwrap_or(waiting);
                Step::new("Merge", State::Waits, said)
            }
        }
    }

    fn points(&self) -> Vec<Point> {
        let items = self
            .pr
            .ready
            .as_ref()
            .map_or(&[][..], |ready| ready.line.items.as_slice());
        let point = |item: &ReadyPoint| {
            let owner = item.owner.as_str();
            let say = item.say.as_str();
            let bare = say.strip_suffix(&format!(" · {owner}")).unwrap_or(say);
            let short = match item.kind {
                ReadyKind::Base => format!("after {owner}"),
                ReadyKind::Fixed | ReadyKind::TeammateStopped => {
                    say.split(" · ").next().unwrap_or_default().to_string()
                }
                ReadyKind::Reviewing
                | ReadyKind::Unreviewed
                | ReadyKind::Findings
                | ReadyKind::Local
                | ReadyKind::Comments
                | ReadyKind::Change
                | ReadyKind::Readers
                | ReadyKind::Draft
                | ReadyKind::Go
                | ReadyKind::Wait
                | ReadyKind::AfterClosed
                | ReadyKind::After
                | ReadyKind::Questions
                | ReadyKind::Failing
                | ReadyKind::Running
                | ReadyKind::Conflict
                | ReadyKind::Behind
                | ReadyKind::Merge
                | ReadyKind::Calls
                | ReadyKind::SessionCall
                | ReadyKind::Approval
                | ReadyKind::TeammateReviewing
                | ReadyKind::Gap
                | ReadyKind::Push
                | ReadyKind::Finding => bare.to_string(),
            };
            Point {
                kind: item.kind,
                yours: item.owner == ReadyOwner::You,
                short,
            }
        };
        items.iter().map(point).collect()
    }

    fn waits(&self) -> Vec<(&'static str, bool, bool)> {
        let pr = &self.pr;
        let ci = pr.ci.state;
        let decision = pr.review_decision;
        let table = [
            (
                pr.behind_main.as_ref().is_some_and(|b| b.conflicts),
                "the conflict",
                true,
                false,
            ),
            (ci == CiState::Red, "the check", true, false),
            (ci == CiState::Running, "checks", false, false),
            (pr.flags.draft, "a draft", true, false),
            (
                decision == ReviewDecision::ChangesRequested,
                "changes asked",
                false,
                true,
            ),
            (
                !matches!(
                    decision,
                    ReviewDecision::Approved | ReviewDecision::ChangesRequested
                ),
                "an approval",
                false,
                true,
            ),
        ];
        let holds = |row: &&(bool, &'static str, bool, bool)| row.0;
        let rows = table.iter().filter(holds);
        rows.map(|row| (row.1, row.2, row.3)).collect()
    }

    fn alive(&self, step: Step) -> Step {
        let line = self.line(&step);
        if let Some(line) = line.filter(|line| step.state == State::Run && line.busy) {
            let (doing, since) = if line.now.is_empty() {
                (line.doing.as_str(), "")
            } else {
                (line.now.as_str(), line.now_since.as_deref().unwrap_or(""))
            };
            let clock = if since.is_empty() {
                String::new()
            } else {
                span(since, self.now)
            };
            return Step {
                life: "active",
                doing: doing.to_string(),
                doing_since: since.to_string(),
                doing_clock: clock,
                said: line.said.clone(),
                session: line.who.clone(),
                session_name: line.name.clone(),
                ..step
            };
        }
        let waiting = step.name == "Merge" && step.state == State::Waits && step.person;
        Step {
            life: if waiting { "waiting" } else { "" },
            ..step
        }
    }
}

fn kind<'v>(owners: &[&'v ThreadOwner], wanted: ThreadOwnerKind) -> Option<&'v ThreadOwner> {
    owners.iter().find(|owner| owner.kind == wanted).copied()
}

#[cfg(test)]
#[path = "tests/minesteps.rs"]
mod tests;
