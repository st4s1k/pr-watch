use std::cmp::Ordering;

use prw_answers::myprs::{Card, CardAuto, CardColour, CardMark, Fact, StoppedInfo};
use prw_pr::pr::Pr;
use prw_types::clock;

use crate::mineentry::Entry;
use crate::minefacts::Facts;
use crate::minefold::MineFold;
use crate::minego::MineGo;
use crate::minequeue::Queue;
use crate::minereview::MineReview;
use crate::minestate::{Colour, Icon, Kind, MineState};
use crate::minetell::MineTell;
use crate::owncard::OwnCard;
use crate::pageheader::PageHeader;
use crate::ready::ReadyKind;

const OWN_LINE: [ReadyKind; 2] = [ReadyKind::Reviewing, ReadyKind::Unreviewed];

pub(crate) struct Row<'a> {
    pr: Entry<'a>,
}

impl<'a> Row<'a> {
    pub(crate) fn of(pr: &'a OwnCard) -> Row<'a> {
        Row { pr: Entry(pr) }
    }

    pub(crate) fn key(&self) -> String {
        self.pr.key()
    }

    fn state(&self) -> Option<&'a MineState> {
        self.pr.0.mine_state.as_ref()
    }

    pub(crate) fn kind(&self) -> Kind {
        self.state().map_or(Kind::Unreviewed, |state| state.kind)
    }

    pub(crate) fn needs(&self) -> bool {
        self.state().is_some_and(|state| state.needs)
    }

    fn calls(&self) -> usize {
        let fix_live =
            self.pr.state == Pr::Fixing && self.pr.sessions.live.iter().any(|line| line.fix);
        if fix_live {
            return 0;
        }
        self.pr.calls.len()
    }

    fn active(&self) -> i64 {
        self.pr.active_at.unwrap_or(0)
    }

    pub(crate) fn order(&self, other: &Row) -> Ordering {
        let (mine, theirs) = (self.calls() > 0, other.calls() > 0);
        let newest = other.active().cmp(&self.active());
        let among_calls = if mine && theirs {
            newest
        } else {
            Ordering::Equal
        };
        let rank = |row: &Row| row.state().map_or(0, |state| state.rank);
        theirs
            .cmp(&mine)
            .then(among_calls)
            .then(rank(self).cmp(&rank(other)))
            .then(newest)
    }

    fn mark(&self) -> CardMark {
        let Some(state) = self.state() else {
            return CardMark::Idle;
        };
        if state.kind == Kind::Checks {
            return CardMark::Chk;
        }
        if state.kind == Kind::Reviewing && state.colour != Colour::Red {
            return CardMark::Run;
        }
        match state.colour {
            Colour::Amber => CardMark::You,
            Colour::Red => CardMark::Fix,
            Colour::Blue => CardMark::Run,
            Colour::Grey | Colour::Green => CardMark::Idle,
        }
    }

    fn own_line(&self) -> bool {
        self.pr
            .ready
            .as_ref()
            .and_then(|ready| ready.line.items.first())
            .is_some_and(|first| OWN_LINE.contains(&first.kind))
    }

    fn fact(&self, header: &PageHeader, now: i64) -> Option<Fact> {
        let state = self.state();
        if self.kind() == Kind::Stopped || self.pr.state == Pr::WaitingForGate {
            let when = state.map_or("", |s| s.when.as_str());
            return (!when.is_empty()).then(|| Fact {
                text: when.to_string(),
                ..Fact::default()
            });
        }
        if let Some(line) = state.and_then(|s| s.line.as_ref()) {
            return Some(Fact {
                text: line.text.clone(),
                link: line.link.clone(),
                link_name: line.link_name.clone(),
                ..Fact::default()
            });
        }
        if let Some(ready) = self.pr.ready.as_ref().filter(|_| !self.own_line()) {
            let said = &ready.line;
            return Some(Fact {
                ready: Some(said.state.as_str().to_string()),
                left: Some(said.left),
                checks: said.checks,
                say: said.say.clone().unwrap_or_default(),
                ..Fact::default()
            });
        }
        let number = format!("#{}", self.pr.number);
        let when = state.map_or("", |s| s.when.as_str());
        let after = when.strip_prefix(number.as_str()).unwrap_or(when);
        let said = after.strip_prefix(" · ").unwrap_or(after);
        let ticks = Queue::of(&self.pr, header, now).and_then(|queue| queue.ticks());
        (!said.is_empty()).then(|| Fact {
            text: said.to_string(),
            quiet: ticks.map(str::to_string),
            ..Fact::default()
        })
    }

    pub(crate) fn card(&self, header: &PageHeader, now: i64, with_extras: bool) -> Card {
        let pr = &self.pr;
        let state = self.state();
        let moved = Some(self.active()).filter(|at| *at != 0);
        let age = moved.map(|at| (now - at).max(0));
        let key = self.key();
        let stopped = if self.kind() == Kind::Stopped {
            let stays = match pr.stopped.as_ref().map(|s| s.left.as_str()) {
                Some("conflicts_with_main") => {
                    "Its rebase stays where it stopped, with the files solved so far."
                }
                Some("reworking") => "Its branch, worktree and plan stay.",
                _ => "Its staged and unsaved files stay in your checkout.",
            };
            Some(StoppedInfo {
                left: pr.left_word().to_string(),
                stays: stays.into(),
                gated: false,
            })
        } else if pr.state == Pr::WaitingForGate {
            let left = pr
                .gate
                .as_ref()
                .and_then(prw_pr::engine::PrGate::resume_state)
                .map_or("Waiting for gate", |state| prw_pr::pr::def(state).word);
            Some(StoppedInfo {
                left: left.into(),
                stays: "PR Watch resumes it when the usage gate opens, or Resume starts it now."
                    .into(),
                gated: true,
            })
        } else {
            None
        };
        let tell = MineTell::of(pr.0);
        let fold = if state.is_some() {
            pr.mine_fold.clone()
        } else {
            MineFold::of(pr.0, header, now)
        };
        Card {
            id: Some(format!("mine-{}-{}", pr.repo, pr.number)),
            repo: pr.repo.clone(),
            number: pr.number,
            title: pr.title.clone(),
            url: pr.url.clone(),
            lines: Some(u64::from(pr.lines)),
            draft: pr.flags.draft,
            stale: Some(false),
            colour: CardColour::of(state.map_or("", |s| s.colour.name())),
            word: state.map_or_else(String::new, |s| s.word.clone()),
            icon: state.and_then(|s| s.icon.map(|icon| Icon::name(icon).to_string())),
            tip: state.map(|s| s.title.clone()),
            mark: self.mark(),
            calls: self.calls(),
            age: age.map(clock::span),
            old: age.is_some_and(|age| age > clock::AGE_OLD),
            last_read: crate::github::last_read_at(pr.last_read, now),
            fact: self.fact(header, now),
            steps: pr.mine_steps.clone(),
            fold,
            review: MineReview::of(pr.0, header, now),
            auto: CardAuto {
                auto_fix: pr.own_flags.auto_fix,
                auto_push: pr.fix_push.on,
            },
            auto_review: pr.auto_review.clone(),
            merge_after: pr.merge_after.clone(),
            ticket: pr.ticket.clone(),
            plan: Vec::new(),
            go: with_extras.then(|| MineGo::of(pr.0, header, now)).flatten(),
            send_all: with_extras && tell.send_all(),
            tell: with_extras.then(|| tell.typed()).flatten(),
            wait_ticket: String::new(),
            ticket_stop: None,
            stopped,
            did: with_extras
                .then(|| Facts::of(pr.0, header, now).did(&key))
                .flatten(),
            hand: pr.hand.clone(),
            ticket_claim: pr.ticket_claim.clone(),
            reviewers: pr.reviewers.clone(),
            slack_threads: Vec::new(),
            needs: Some(self.needs()),
            key,
        }
    }
}
