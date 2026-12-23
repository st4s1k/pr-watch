use prw_answers::cardrun::CardRunState;
use prw_answers::cardsessions::CardSessions;
use prw_answers::mineparts::{AutoReviewLine, BlockedLine, MainCi};
use prw_answers::reviewnote::ReviewCardNote;
use prw_answers::reviews::PassState;
use prw_pr::picture::{Picture, StaleMain};
use prw_pr::pr::Pr;
use prw_types::{clock, CommitSha, PrNumber};
use serde_json::{json, Value};

use crate::card::Card;
use crate::github::GithubKind;
use crate::place::Place;
use crate::section::Section;
use crate::status::Shown;
use crate::tag::Tag;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CiState {
    #[default]
    None,
    Amber,
    Green,
    Running,
    Red,
}

impl CiState {
    pub const fn as_str(self) -> &'static str {
        match self {
            CiState::None => "none",
            CiState::Amber => "amber",
            CiState::Green => "green",
            CiState::Running => "running",
            CiState::Red => "red",
        }
    }

    pub fn of(pic: &Picture) -> Self {
        match (pic.checks.total, pic.checks.failing, pic.checks.pending) {
            (0, 0, 0) => CiState::None,
            (_, 0, 0) if !pic.checks.optional.is_empty() => CiState::Amber,
            (_, 0, 0) => CiState::Green,
            (_, 0, _) => CiState::Running,
            _ => CiState::Red,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CheckRerun {
    pub at: String,
    pub ok: bool,
    pub why: String,
    pub by: String,
}

impl CheckRerun {
    pub fn json(&self) -> Value {
        json!({"at": self.at, "ok": self.ok, "why": self.why, "by": self.by})
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CheckSession {
    pub name: String,
    pub at: String,
}

impl CheckSession {
    pub fn json(&self) -> Value {
        json!({"name": self.name, "at": self.at})
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FailingCheck {
    pub name: String,
    pub required: bool,
    pub url: String,
    pub at: String,
    pub run: Option<String>,
    pub can_rerun: bool,
    pub rerun: Option<CheckRerun>,
    pub session: Option<CheckSession>,
}

impl FailingCheck {
    pub fn json(&self) -> Value {
        json!({
            "name": self.name,
            "required": self.required,
            "url": self.url,
            "at": self.at,
            "run": self.run,
            "canRerun": self.can_rerun,
            "rerun": self.rerun.as_ref().map(CheckRerun::json),
            "session": self.session.as_ref().map(CheckSession::json),
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CiSummary {
    pub state: CiState,
    pub failing: Vec<FailingCheck>,
    pub pending: u32,
    pub passed: u32,
    pub running_checks: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BehindMain {
    pub branch: String,
    pub main: Option<CommitSha>,
    pub forked: Option<CommitSha>,
    pub behind: u32,
    pub pr: Option<PrNumber>,
    pub conflicts: bool,
    pub on_main: bool,
}

impl BehindMain {
    pub fn of(pic: &Picture) -> Option<Self> {
        if !(pic.main_diff.behind_main
            || pic.main_diff.conflicts
            || pic.stale_main_red()
            || pic.behind_by > 0)
        {
            return None;
        }
        Some(Self {
            branch: pic.base.clone(),
            main: pic.tip.clone().filter(|_| pic.base_pr.get() == 0),
            forked: pic.forked.clone(),
            behind: pic.behind_by,
            pr: (pic.base_pr.get() > 0).then_some(pic.base_pr),
            conflicts: pic.main_diff.conflicts,
            on_main: !pic.base.is_empty() && pic.base == pic.main,
        })
    }

    pub fn json(&self) -> Value {
        json!({
            "branch": self.branch,
            "main": self.main,
            "forked": self.forked,
            "behind": self.behind,
            "pr": self.pr,
            "conflicts": self.conflicts,
            "onMain": self.on_main,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReviewDecision {
    #[default]
    None,
    Approved,
    ChangesRequested,
}

impl ReviewDecision {
    pub const fn as_str(self) -> &'static str {
        match self {
            ReviewDecision::None => "",
            ReviewDecision::Approved => "APPROVED",
            ReviewDecision::ChangesRequested => "CHANGES_REQUESTED",
        }
    }

    pub fn of(pic: &Picture) -> Self {
        if pic.approved() {
            ReviewDecision::Approved
        } else if pic.waits.iter().any(|w| w == "changes requested") {
            ReviewDecision::ChangesRequested
        } else {
            ReviewDecision::None
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CardFlags {
    pub draft: bool,
    pub parked: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TeammateCard {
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
    pub rebase: Value,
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
    pub pass: Option<PassState>,
    pub auto_review: Option<AutoReviewLine>,
    pub merge_after: Option<BlockedLine>,
    pub my_open_threads: u32,
    pub section: Section,
    pub tag: Option<Tag>,
    pub needs_you: bool,
    pub can_move: bool,
    pub reason: String,
    pub live_lock: bool,
    pub ready_at: Option<String>,
    pub level: String,
    pub level_why: String,
    pub approval_dropped: Option<String>,
    pub stopped: Option<String>,
    pub stops: Vec<String>,
    pub base: String,
    pub default_branch: String,
    pub sessions: CardSessions,
    pub run: CardRunState,
}

impl Default for TeammateCard {
    fn default() -> Self {
        Self {
            repo: String::new(),
            number: PrNumber::default(),
            title: String::new(),
            url: String::new(),
            branch: String::new(),
            head: String::new(),
            lines: 0,
            flags: CardFlags::default(),
            author: String::new(),
            author_name: String::new(),
            ticket: None,
            ci: CiSummary::default(),
            behind_main: None,
            rebase: Value::Null,
            merge_state: String::new(),
            missing_checks: Vec::new(),
            review_decision: ReviewDecision::default(),
            state: Pr::InReview,
            state_word: String::new(),
            owner: String::new(),
            state_name: String::new(),
            created_at: None,
            since: 0,
            active_at: None,
            why: String::new(),
            last_read: None,
            note: ReviewCardNote::default(),
            changes_url: None,
            stale_main: None,
            pass: None,
            auto_review: None,
            merge_after: None,
            my_open_threads: 0,
            section: Section::default(),
            tag: None,
            needs_you: false,
            can_move: false,
            reason: String::new(),
            live_lock: false,
            ready_at: None,
            level: String::new(),
            level_why: String::new(),
            approval_dropped: None,
            stopped: None,
            stops: Vec::new(),
            base: String::new(),
            default_branch: String::new(),
            sessions: CardSessions::default(),
            run: CardRunState::default(),
        }
    }
}

impl TeammateCard {
    fn dropped_approval(card: &Card) -> Option<String> {
        let pic = &card.pic;
        card.review
            .dropped
            .as_ref()
            .filter(|head| {
                head.as_str() == pic.head_str()
                    && !pic.approved_by_me()
                    && !pic.asks_changes_by_me()
                    && !matches!(card.level, "comments" | "none")
            })
            .cloned()
    }

    fn stopped_head(card: &Card) -> Option<String> {
        card.review
            .stopped
            .as_ref()
            .filter(|_| {
                card.review
                    .pass_state
                    .as_ref()
                    .is_none_or(|(s, _)| s == "ended")
            })
            .cloned()
    }

    fn merge_after_line(card: &Card) -> Option<BlockedLine> {
        match card.merge.merge_after_line(&card.pic) {
            Value::Null => None,
            line => Some(BlockedLine {
                lead: line["lead"].as_str().unwrap_or_default().to_string(),
                key: line["key"].as_str().unwrap_or_default().to_string(),
                url: line["url"].as_str().unwrap_or_default().to_string(),
                rest: line["rest"].as_str().unwrap_or_default().to_string(),
                text: line["text"].as_str().unwrap_or_default().to_string(),
                hover: line["hover"].as_str().unwrap_or_default().to_string(),
            }),
        }
    }

    pub fn from_card(card: &Card, host: &str, repo: &str, last_read: Option<i64>) -> Self {
        let pic = &card.pic;
        let place = Place::new(card);
        let url = format!("https://{host}/{repo}/pull/{}", card.number);
        Self {
            repo: card.repo.clone(),
            number: card.number,
            title: pic.title.clone(),
            url,
            branch: pic.branch.clone(),
            head: pic.head_str().to_string(),
            lines: pic.size,
            flags: CardFlags {
                draft: pic.flags.draft,
                parked: card.parked,
            },
            author: pic.author.clone(),
            author_name: card.author_name.clone(),
            ticket: pic.ticket.as_ref().map(|t| t.as_str().to_string()),
            ci: CiSummary {
                state: CiState::of(pic),
                failing: card.failing_checks_typed(),
                pending: pic.checks.pending,
                passed: pic.checks.passed,
                running_checks: pic.checks.running.clone(),
            },
            behind_main: BehindMain::of(pic),
            rebase: card.push.rebase_part(pic.head_str()),
            merge_state: pic.merge_state.clone(),
            missing_checks: pic.missing_checks.clone(),
            review_decision: ReviewDecision::of(pic),
            state: card.state,
            state_word: card.word.clone(),
            owner: card.owner_name(),
            state_name: card.say(),
            created_at: (!pic.created_at.is_empty()).then(|| pic.created_at.clone()),
            since: card.since,
            active_at: Some(card.last_activity()),
            why: card.why.clone(),
            last_read,
            note: card.review.note.clone(),
            changes_url: (!pic.changes_url.is_empty()).then(|| pic.changes_url.clone()),
            stale_main: pic.stale_main.clone(),
            pass: card
                .review
                .pass_state
                .as_ref()
                .map(|(state, since)| PassState {
                    state: state.clone(),
                    since: *since,
                }),
            auto_review: Some(AutoReviewLine {
                on: card.auto_review.on,
                words: card.auto_review.words().to_string(),
            }),
            merge_after: Self::merge_after_line(card),
            my_open_threads: pic.findings,
            section: place.section(),
            tag: place.tag(),
            needs_you: place.needs_you(),
            can_move: place.can_move(),
            reason: place.detail(),
            live_lock: card.review.lock_live || place.lock().is_some(),
            ready_at: card.review.ready_at(pic.head_str()).cloned(),
            level: card.level.to_string(),
            level_why: card.level_why.clone(),
            approval_dropped: Self::dropped_approval(card),
            stopped: Self::stopped_head(card),
            stops: card.review.stops.clone(),
            base: pic.base.clone(),
            default_branch: pic.main.clone(),
            sessions: CardSessions::default(),
            run: CardRunState::default(),
        }
    }

    pub fn key(&self) -> String {
        format!("{}#{}", self.repo, self.number)
    }

    pub fn reviewing(&self) -> bool {
        self.note.reviewing()
    }

    pub fn json(&self) -> Value {
        Shown::theirs_json(self)
    }

    #[cfg(test)]
    pub fn calm() -> Self {
        Self {
            repo: "api".into(),
            number: PrNumber::new(212),
            title: "Cancel an order".into(),
            url: "https://github.com/acme/api/pull/212".into(),
            head: "abc1234".into(),
            lines: 40,
            author: "lena".into(),
            author_name: "Lena Kim".into(),
            ci: CiSummary {
                state: CiState::Green,
                ..CiSummary::default()
            },
            active_at: clock::parse("2026-11-23T11:00:00Z"),
            section: Section::InReview,
            can_move: true,
            reason: "Lena asked for a look".into(),
            base: "main".into(),
            default_branch: "main".into(),
            ..Self::default()
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RepoState {
    pub name: String,
    pub host: String,
    pub repo: String,
    pub branch: String,
    pub prs: Vec<TeammateCard>,
    pub main_ci: Option<MainCi>,
    pub auto_review: bool,
    pub waiting: bool,
    pub fetched_at: Option<i64>,
    pub as_of: Option<i64>,
    pub slow: bool,
    pub error: Option<String>,
    pub error_kind: Option<GithubKind>,
}

impl RepoState {
    pub fn json(&self) -> Value {
        json!({
            "name": self.name,
            "host": self.host,
            "repo": self.repo,
            "branch": self.branch,
            "prs": self.prs.iter().map(TeammateCard::json).collect::<Vec<_>>(),
            "stale": false,
            "mainCi": self.main_ci.as_ref().and_then(|ci| serde_json::to_value(ci).ok()),
            "autoReview": self.auto_review,
            "waiting": self.waiting,
            "fetchedAt": self.fetched_at.map(clock::stamp),
            "asOf": self.as_of.map(clock::stamp),
            "slow": self.slow,
            "error": self.error,
            "errorKind": self.error_kind.map(GithubKind::as_str),
        })
    }
}
