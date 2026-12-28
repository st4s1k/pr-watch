use prw_answers::reviews::{
    CardTone, Checks, ReviewRow as ReviewRowAnswer, RowKind, RunTone, Said,
};
use prw_pr::picture::StaleMain;
use prw_types::clock;

use crate::minestate::MineState;
use crate::pageheader::PageHeader;
use crate::reviewcard::{ReviewCard, Runs};
use crate::section::Section;
use crate::tag::Tag;
use crate::teammate::{CiState, RepoState, ReviewDecision, TeammateCard};

struct Running {
    words: String,
    tone: RunTone,
    at: Option<String>,
}

pub(crate) struct ReviewRow<'a> {
    pr: &'a TeammateCard,
    band: Section,
    now: i64,
}

impl<'a> ReviewRow<'a> {
    pub(crate) fn of(
        pr: &'a TeammateCard,
        band: Section,
        header: &'a PageHeader,
        repos: &'a [RepoState],
        now: i64,
    ) -> ReviewRowAnswer {
        ReviewRow { pr, band, now }.typed(header, repos)
    }

    fn typed(&self, header: &PageHeader, repos: &[RepoState]) -> ReviewRowAnswer {
        let pr = self.pr;
        let (words, tone, at, old) = if self.running() {
            let run = self.lock();
            (run.words, run.tone, run.at, false)
        } else if let Some(usage) = pr
            .note
            .queued
            .as_ref()
            .and_then(|queued| queued.usage_wait.as_ref())
        {
            let until = usage
                .until
                .as_deref()
                .and_then(clock::parse)
                .map_or_else(String::new, |secs| clock::when(secs, self.now));
            let words = if until.is_empty() {
                "Waiting for gate".to_string()
            } else {
                format!("Waiting for gate · until {until}")
            };
            (words, RunTone::Calm, pr.active_at.map(clock::stamp), false)
        } else {
            let old = pr
                .active_at
                .is_some_and(|secs| self.now - secs > clock::AGE_OLD);
            let at = pr.active_at.map(clock::stamp);
            (pr.reason.clone(), RunTone::Calm, at, old)
        };
        ReviewRowAnswer {
            key: pr.key(),
            repo: pr.repo.clone(),
            number: pr.number,
            title: pr.title.clone(),
            url: pr.url.clone(),
            author: pr.author.clone(),
            author_name: pr.author_name.clone(),
            lines: Some(pr.lines),
            mark: self.mark(),
            words,
            tone,
            at,
            old,
            last_read: crate::github::last_read_at(pr.last_read, self.now),
            checks: self.checks(),
            pass: pr.pass.clone(),
            tag: self.tag(),
            needs_you: Some(pr.needs_you),
            card: ReviewCard::of(pr, header, repos, self.band, self.runs(), self.now),
        }
    }

    fn tag(&self) -> Option<Said> {
        self.pr.tag.map(|tag| Said {
            words: tag.words().to_string(),
            tone: CardTone::of(tag.tone()),
            tip: String::new(),
        })
    }

    fn runs_now(&self) -> bool {
        self.pr.live_lock || self.pr.reviewing()
    }

    fn running(&self) -> bool {
        matches!(self.pr.tag, Some(Tag::Reviewing | Tag::AsksYou))
            || (self.band == Section::NotReviewed && self.runs_now())
    }

    fn runs(&self) -> Runs {
        Runs {
            live: self.runs_now(),
            shown: self.running(),
        }
    }

    fn mark(&self) -> RowKind {
        match self.pr.tag {
            Some(Tag::Stopped) => RowKind::Fix,
            Some(Tag::AsksYou | Tag::ReadyToApprove) => RowKind::You,
            Some(Tag::Reviewing) => RowKind::Run,
            Some(Tag::ChangesAsked) if self.fix() => RowKind::Fix,
            None if self.band == Section::ReviewRequested => RowKind::You,
            _ if self.pr.needs_you => RowKind::You,
            _ if self.running() => RowKind::Run,
            _ => RowKind::Idle,
        }
    }

    fn fix(&self) -> bool {
        let pr = self.pr;
        pr.ci.state == CiState::Red
            || pr
                .behind_main
                .as_ref()
                .is_some_and(|behind| behind.conflicts)
            || pr.review_decision == ReviewDecision::ChangesRequested
            || pr.stale_main.as_ref().is_some_and(StaleMain::red)
    }

    fn checks(&self) -> Checks {
        match self.pr.ci.state {
            CiState::Green => Checks::Green,
            CiState::Red => Checks::Red,
            CiState::None | CiState::Amber | CiState::Running => Checks::None,
        }
    }

    fn lock(&self) -> Running {
        let lock = self.pr.run.lock.as_ref();
        let background = self.pr.note.background.as_ref();
        let some = |at: &'a str| (!at.is_empty()).then_some(at);
        let lock_changed = lock.and_then(|l| some(&l.changed_at));
        let changed = lock_changed.or_else(|| background.and_then(|b| some(&b.started_at)));
        let quiet = changed
            .and_then(clock::parse)
            .map_or(0, |at| (self.now - at).max(0));
        let locked = lock_changed.is_some();
        let asking = !locked && background.is_some_and(|b| b.activity.asking);
        let held = background.and_then(MineState::held_word_typed);
        let tone = if held.is_some() {
            RunTone::Paused
        } else if asking {
            RunTone::Slow
        } else if !locked {
            RunTone::Calm
        } else if quiet >= clock::LOCK_STUCK {
            RunTone::Stuck
        } else if quiet >= clock::LOCK_SLOW {
            RunTone::Slow
        } else {
            RunTone::Calm
        };
        let words = match (held, tone) {
            (Some(held), _) => held,
            (None, RunTone::Stuck) => format!("Lock stuck: no update for {}", clock::span(quiet)),
            (None, RunTone::Slow) if !asking => {
                format!("Reviewing · no update {}", clock::span(quiet))
            }
            (None, _) => self.while_it_runs(asking),
        };
        Running {
            words,
            tone,
            at: changed.map(str::to_string),
        }
    }

    fn while_it_runs(&self, asking: bool) -> String {
        if let Some(lock) = self.pr.run.lock.as_ref() {
            if lock.step > 0 && lock.of > 0 {
                let what = if !asking && !lock.detail.is_empty() {
                    lock.detail.as_str()
                } else {
                    lock.name.as_str()
                };
                if !what.is_empty() {
                    return format!("Step {} of {} · {what}", lock.step, lock.of);
                }
            }
        }
        if self.pr.run.lock.as_ref().is_some_and(|l| l.step > 0) || self.pr.live_lock {
            "Reviewing".to_string()
        } else if asking {
            "May be waiting for your answer".to_string()
        } else {
            "Starting in the background".to_string()
        }
    }
}

#[cfg(test)]
#[path = "tests/reviewrow.rs"]
mod tests;
