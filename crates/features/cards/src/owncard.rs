use prw_answers::cardrun::CardRunState;
use prw_answers::cardsessions::CardSessions;
use prw_answers::handsteps::HandSteps;
use prw_answers::mineparts::{AutoReviewLine, BlockedLine, CardFold, Reviewers};
use prw_answers::myprs::{CardStep, TicketClaim};
use prw_answers::reviewnote::ReviewCardNote;
use prw_answers::reviews::PassState;
use prw_pr::engine::PrGate;
use prw_pr::picture::StaleMain;
use prw_pr::pr::{def, Pr};
use prw_pr::presses;
use prw_types::{clock, PrNumber};
use serde_json::{json, Value};

use crate::card::Card;
use crate::cardthread::CardThread;
use crate::items::{CardCall, FixedFinding, HandedChange, ListedFinding, SettleState};
use crate::merge_notes::WaitState;
use crate::mergeline::{MergeLine, MergeLineState};
use crate::minestate::MineState;
use crate::push_notes::{CarriedReview, ConflictPart, FixPushState, RebasePart};
use crate::ready::{Ready, ReadyState};
use crate::review_notes::CriteriaState;
use crate::reviewers::ReviewersRow;
use crate::reviewlinks::ReviewLinks;
use crate::team::{FromReviewers, Team};
use crate::teammate::{BehindMain, CardFlags, CiState, CiSummary, ReviewDecision};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OwnStageStep {
    pub name: &'static str,
    pub state: &'static str,
    pub words: String,
}

impl OwnStageStep {
    pub fn json(&self) -> Value {
        json!({"name": self.name, "state": self.state, "words": self.words})
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OwnStopped {
    pub left: String,
    pub left_word: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OwnFlags {
    pub staged: bool,
    pub auto_fix: bool,
    pub fork: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OwnCan {
    pub solve: bool,
    pub rebase: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OwnEndedFix {
    pub id: String,
    pub ended_at: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OwnReview {
    pub findings: Vec<ListedFinding>,
    pub summary: String,
    pub head: Option<String>,
    pub fixed: Vec<FixedFinding>,
    pub carried: Option<CarriedReview>,
    pub reviewed_at: Option<String>,
    pub ticket: Option<String>,
    pub no_ticket: bool,
    pub previous_head: Option<String>,
    pub recheck: bool,
    pub criteria: CriteriaState,
}

impl OwnReview {
    pub fn json(&self) -> Value {
        let mut shown = json!({
            "findings": self.findings.iter().map(ListedFinding::json).collect::<Vec<_>>(),
            "summary": self.summary,
            "head": self.head,
            "fixed": self.fixed.iter().map(FixedFinding::json).collect::<Vec<_>>(),
            "carried": self.carried.as_ref().map(CarriedReview::json),
            "reviewedAt": self.reviewed_at,
            "ticket": self.ticket,
            "noTicket": self.no_ticket,
        });
        if let Some(previous) = &self.previous_head {
            shown["previousHead"] = json!(previous);
            shown["recheck"] = json!(self.recheck);
        }
        self.criteria.write_into(&mut shown);
        shown
    }
}

pub struct OwnCardBuild<'a> {
    pub card: &'a Card,
    pub host: &'a str,
    pub repo: &'a str,
    pub last_read: Option<i64>,
    pub steps: Vec<OwnStageStep>,
    pub auto_merge: bool,
    pub by_itself: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct OwnCard {
    pub repo: String,
    pub number: PrNumber,
    pub title: String,
    pub url: String,
    pub branch: String,
    pub head: String,
    pub lines: u32,
    pub flags: CardFlags,
    pub author: String,
    pub author_name: String,
    pub ticket: Option<String>,
    pub ci: CiSummary,
    pub behind_main: Option<BehindMain>,
    pub rebase: Option<RebasePart>,
    pub merge_state: String,
    pub missing_checks: Vec<String>,
    pub review_decision: ReviewDecision,
    pub state: Pr,
    pub state_word: String,
    pub owner: String,
    pub state_name: String,
    pub created_at: Option<String>,
    pub since: i64,
    pub active_at: Option<i64>,
    pub why: String,
    pub last_read: Option<i64>,
    pub note: ReviewCardNote,
    pub changes_url: Option<String>,
    pub stale_main: Option<StaleMain>,
    pub stopped: Option<OwnStopped>,
    pub gate: Option<PrGate>,
    pub pass: Option<PassState>,
    pub auto_review: Option<AutoReviewLine>,
    pub merge_after: Option<BlockedLine>,
    pub my_open_threads: u32,
    pub commits: Option<u32>,
    pub review: Option<OwnReview>,
    pub current: bool,
    pub edited: bool,
    pub changed_since: Option<String>,
    pub starts_by_itself: bool,
    pub ready: Option<ReadyState>,
    pub calls: Vec<CardCall>,
    pub handed: Vec<HandedChange>,
    pub own_flags: OwnFlags,
    pub ended_fix: Vec<OwnEndedFix>,
    pub merge: Option<MergeLineState>,
    pub fix_push: FixPushState,
    pub conflict: Option<ConflictPart>,
    pub can: OwnCan,
    pub settle: SettleState,
    pub wait: WaitState,
    pub from_reviewers: FromReviewers,
    pub steps: Vec<OwnStageStep>,
    pub reviewers: Option<Reviewers>,
    pub hand: Option<HandSteps>,
    pub sessions: CardSessions,
    pub run: CardRunState,
    pub thread: Option<CardThread>,
    pub ticket_claim: Option<TicketClaim>,
    pub mine_state: Option<MineState>,
    pub mine_steps: Vec<CardStep>,
    pub mine_fold: Option<CardFold>,
}

impl OwnCard {
    pub fn key(&self) -> String {
        format!("{}#{}", self.repo, self.number)
    }

    pub fn reviewing(&self) -> bool {
        self.note.reviewing()
    }

    pub fn apply_solver(&mut self, who: &str) {
        if let Some(ready) = self.ready.as_mut() {
            ready.apply_solver(who);
        }
    }

    pub fn from_card(build: OwnCardBuild<'_>) -> Self {
        let card = build.card;
        let pic = &card.pic;
        let url = format!("https://{}/{}/pull/{}", build.host, build.repo, card.number);
        let findings = card.items.listed();
        let review = Self::review_part(card, build.host, build.repo, &findings);
        Self {
            repo: card.repo.clone(),
            number: card.number,
            title: pic.title.clone(),
            url: url.clone(),
            branch: pic.branch.clone(),
            head: pic.head_str().to_string(),
            lines: pic.size,
            flags: CardFlags {
                draft: pic.flags.draft,
                parked: card.parked,
            },
            author: pic.author.clone(),
            author_name: card.author_name.clone(),
            ticket: pic.ticket.as_ref().map(ToString::to_string),
            ci: CiSummary {
                state: CiState::of(pic),
                failing: card.failing_checks_typed(),
                pending: pic.checks.pending,
                passed: pic.checks.passed,
                running_checks: pic.checks.running.clone(),
            },
            behind_main: BehindMain::of(pic),
            rebase: card.push.rebase_typed(pic.head_str()),
            merge_state: pic.merge_state.clone(),
            missing_checks: pic.missing_checks.clone(),
            review_decision: ReviewDecision::of(pic),
            state: card.state,
            state_word: card.word.clone(),
            owner: card.owner_name().clone(),
            state_name: card.say(),
            created_at: (!pic.created_at.is_empty()).then(|| pic.created_at.clone()),
            since: card.since,
            active_at: Some(card.last_activity()),
            why: card.why.clone(),
            last_read: build.last_read,
            note: card.review.note.clone(),
            changes_url: (!pic.changes_url.is_empty()).then(|| pic.changes_url.clone()),
            stale_main: pic.stale_main.clone(),
            stopped: card.stopped_left.map(|left| OwnStopped {
                left: left.id().to_string(),
                left_word: def(left).word.to_string(),
            }),
            gate: card.gate.clone(),
            pass: Self::pass_part(card),
            auto_review: Some(AutoReviewLine {
                on: card.auto_review.on,
                words: card.auto_review.words().to_string(),
            }),
            merge_after: card.merge.merge_after_typed(pic),
            my_open_threads: pic.findings,
            commits: (pic.commits > 0).then_some(pic.commits),
            review,
            current: pic.reviewed(),
            edited: false,
            changed_since: (!card.review.changed_since.is_empty())
                .then(|| card.review.changed_since.clone()),
            starts_by_itself: build.by_itself,
            ready: Some(Ready::new(card).build()),
            calls: card.calls(),
            handed: card.items.handed(),
            own_flags: OwnFlags {
                staged: pic.staged.fixes,
                auto_fix: card.auto_fix,
                fork: pic.branch_state.fork,
            },
            ended_fix: Self::ended_fixes(card),
            merge: MergeLine::new(card).typed(build.auto_merge, &url),
            fix_push: card
                .push
                .line_typed(card.state, pic.head_str(), pic.staged.hold_push),
            conflict: card.push.conflict_typed(pic.head_str()),
            can: OwnCan {
                solve: presses::solve(card.state, pic).is_ok(),
                rebase: presses::rebase_now(card.state, pic).is_ok(),
            },
            settle: card.items.settle(pic),
            wait: card.merge.wait_typed(pic.ticket.as_ref()),
            from_reviewers: Team::new(card).build(),
            steps: build.steps,
            reviewers: Some(ReviewersRow::of(card, clock::now()).typed()),
            hand: card.hand.clone(),
            ..Self::default()
        }
    }

    fn pass_part(card: &Card) -> Option<PassState> {
        card.review
            .pass_state
            .as_ref()
            .map(|(state, since)| PassState {
                state: state.clone(),
                since: *since,
            })
    }

    fn ended_fixes(card: &Card) -> Vec<OwnEndedFix> {
        card.ended_fixes
            .iter()
            .map(|fix| OwnEndedFix {
                id: fix.id.clone(),
                ended_at: (fix.ended_at > 0).then(|| clock::stamp(fix.ended_at)),
            })
            .collect()
    }

    fn review_part(
        card: &Card,
        host: &str,
        repo: &str,
        findings: &[ListedFinding],
    ) -> Option<OwnReview> {
        let pic = &card.pic;
        let head = [&pic.private_head, &pic.ended_head]
            .into_iter()
            .flatten()
            .next();
        if head.is_none() && card.review.reviewed_at.is_empty() && findings.is_empty() {
            return None;
        }
        let reviewed = head.map(ToString::to_string).unwrap_or_default();
        let last = card.review.last_pass.as_ref();
        let is_new = |id: &str| last.is_some_and(|pass| pass.new.iter().any(|one| one == id));
        let closed =
            |row: &FixedFinding| last.is_none_or(|pass| pass.fixed.iter().any(|id| id == &row.id));
        let links = ReviewLinks::of(host, repo, &reviewed);
        let findings: Vec<ListedFinding> = findings
            .iter()
            .cloned()
            .map(|mut row| {
                if is_new(&row.id) {
                    row.since = Some("new".into());
                }
                row.link = links.url_for(row.file.as_deref(), row.line);
                row
            })
            .collect();
        let fixed: Vec<FixedFinding> = card
            .items
            .fixed()
            .into_iter()
            .filter(closed)
            .map(|mut row| {
                row.link = links.url_for(row.file.as_deref(), row.line);
                row
            })
            .collect();
        let mut criteria = card.review.criteria_typed();
        for row in &mut criteria.acs {
            row.link = links.url_for(row.file.as_deref(), row.line);
        }
        let (previous_head, recheck) = match last.filter(|pass| !pass.previous.is_empty()) {
            Some(pass) => (Some(pass.previous.clone()), pass.recheck),
            None => (None, false),
        };
        Some(OwnReview {
            findings,
            summary: card.review.summary.clone(),
            head: head.map(ToString::to_string),
            fixed,
            carried: card.push.carried_typed(pic.head_str()),
            reviewed_at: (!card.review.reviewed_at.is_empty())
                .then(|| card.review.reviewed_at.clone()),
            ticket: pic.ticket.as_ref().map(ToString::to_string),
            no_ticket: pic.ticket.is_none(),
            previous_head,
            recheck,
            criteria,
        })
    }

    pub fn calm() -> Self {
        Self {
            repo: "orders".into(),
            number: PrNumber::new(1),
            title: "Calm PR".into(),
            url: "https://github.com/acme/orders/pull/1".into(),
            head: "abc1234567890".into(),
            state: Pr::InReview,
            current: true,
            review: Some(OwnReview {
                head: Some("abc1234567890".into()),
                reviewed_at: Some("2026-10-08T10:00:00Z".into()),
                ..OwnReview::default()
            }),
            ..Self::default()
        }
    }
}
