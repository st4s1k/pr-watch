//! The kept PRs: each one's state with its owner, its latest picture and its items.
use prw_core::checkouts::FIX_STARTED;
use prw_core::config::Settings;
use prw_core::prkey::PrKey;
use prw_core::state::State;
use prw_core::statedir::StateDir;
use prw_core::table::Registry;
use prw_core::wire::{refused, Failure};
use prw_core::{claimed, clock, door, keep};
use prw_pr::engine::{PASS_ENDED, PASS_ENDED_AT, PASS_MARK, PRIVATE, QUESTIONS};
use prw_pr::items::{CRITERIA, DETAIL};
use prw_pr::moves::{CLOSED, WHAT};
use prw_pr::picture::{Mark, Picture};
use prw_pr::pr::Pr;

pub const PR: &str = "pr";
const ITEM: &str = "item";
/// The note the passes' owner writes for a card (key: the PR).
const REVIEW: &str = "reviewcard";
/// What changed in the ticket or reference repos since the private review read them (written by the passes' owner).
const TICKET_CHANGED: &str = "ticket-changed";
const REFS_CHANGED: &str = "refs-changed";
const TEXT_CHANGED: &str = "text-changed";
/// The note a review pass leaves when it found nothing outstanding (the head to approve; reviews' claim.rs).
const OFFERED: &str = "review-offered";
/// When the offer was made, and the lock a pass has up on the PR.
const OFFERED_AT: &str = "review-offered-at";
const LOCK: &str = "review-lock";
/// The head a pass put its lock over your approval at (Approve again; reviews' claim.rs).
const DROPPED: &str = "review-dropped";

/// One item of a PR: a finding, a comment, a handed change or a failing check.
pub struct Item {
    pub id: String,
    pub kind: String,
    pub state: String,
    pub word: String,
    /// A finding: where it is, its point, problem and fix (what the private review wrote); null for the rest.
    pub detail: serde_json::Value,
    /// The one line you or its session said about it.
    pub said: String,
    /// A handed change: what it asks (the note `change`); empty for the rest.
    pub what: String,
    /// A handed change that needs no answer: why ("replaced by h3", "done in <sha>"); empty while it is open.
    pub closed: String,
    /// When the item was found (a stamp).
    pub found: String,
}

pub struct Card {
    pub key: String,
    pub repo: String,
    pub number: u64,
    pub state: Pr,
    pub word: String,
    /// The owner as the table says it: `you`, `app`, `github`, `fix session`, `nobody`.
    pub owner: String,
    pub since: i64,
    pub read_at: i64,
    pub parked: bool,
    pub why: String,
    pub pic: Picture,
    pub items: Vec<Item>,
    pub ended: bool,
    /// The card's own Auto-fix switch (on until its owner flips it).
    pub auto_fix: bool,
    pub auto_push: bool,
    /// The card's own Auto-merge switch (on until its owner flips it).
    pub auto_merge: bool,
    /// Why its merge is held by a wait mark or another PR it merges after.
    pub held: Option<prw_pr::waits::Held>,
    /// GitHub's answer to the merge it refused, for the card.
    pub refused: String,
    /// A merged PR: taken off the page, and its branch deleted.
    pub gone: bool,
    pub branch_deleted: bool,
    /// What GitHub answered when it refused to delete the merged PR's branch; empty without a refusal.
    pub branch_refused: String,
    /// What its review says (Queued, Reviewing, Paused, not started), written by the passes' owner.
    pub review: serde_json::Value,
    /// The ticket changed in Jira since the private review read it ("ABC-123 edited"), else empty.
    pub changed_since: String,
    /// The head a review pass offered for your approval (Approve), until it is posted or the head changes.
    pub offered: Option<String>,
    /// When that offer was made (the card's Ready since); empty without one.
    pub offered_at: String,
    /// A review pass has its lock up on the PR.
    pub lock_live: bool,
    /// The head a pass's lock took your approval at; Approve again offers it back until GitHub counts one of yours.
    pub dropped: Option<String>,
    /// The last push prw made to the PR: `{sha, ids}` (the push crate's note `pushed`).
    pub pushed: serde_json::Value,
    /// Why the staged push waits for your own checkout (the push crate's note `pushhold`); empty when it does not.
    pub push_hold: String,
    /// What the last rebase did to the PR (the rebase crate's note `rebase-result`); null before one did.
    pub rebase: serde_json::Value,
    /// The head a push lost its lease at (the push crate's note `pushlost`); empty when none did.
    pub push_lost: String,
    /// When the last review pass of the PR ended (a stamp); empty before one did.
    pub reviewed_at: String,
    /// The ticket's criteria the private review wrote, criterion by criterion; null when it wrote none (see reviews'
    /// `criteria`).
    pub criteria: serde_json::Value,
    /// Who decides each question for others that blocks the PR's ticket and has no answer (`for` of each).
    pub questions: Vec<String>,
    /// What your session said of each teammate's comment, by thread (see `said.rs`).
    pub said: serde_json::Value,
    /// The head the last review pass of the PR ended on; empty before one did.
    pub pass_head: String,
    /// The author as people read them: the name GitHub gave, else the login.
    pub author_name: String,
    /// What a pass of it runs at (`full`, `comments` or `none`: a rule says this author's PRs are not reviewed here,
    /// nothing waits for you on it); empty before `all_in` read it.
    pub level: &'static str,
    /// What decided the level, as the card's tooltip says it.
    pub level_why: String,
    /// How many fix sessions PR Watch started for the PR's fix job; none known before it started one.
    pub fix_starts: Option<u32>,
    /// The key of the claim of yours that holds the PR's ticket (its own, or its story's); none without one.
    pub claim: Option<String>,
}

impl Card {
    /// The private review runs or waits in line (the old app's "reviewing"), as the lock, the pass or the queue say.
    pub fn review_waits(&self) -> bool {
        self.lock_live
            || self.review["background"]["phase"] == "reviewing"
            || !self.review["queued"].is_null()
    }

    /// The owner as people read it.
    pub fn owner_name(&self) -> String {
        match self.owner.as_str() {
            "github" => "GitHub".into(),
            "app" => "PR Watch".into(),
            "nobody" => String::new(),
            other => other.into(),
        }
    }

    /// The state and its owner as one name: "Conflicts with main · conflict session".
    pub fn say(&self) -> String {
        match self.owner_name() {
            owner if owner.is_empty() => self.word.clone(),
            owner => format!("{} · {owner}", self.word),
        }
    }

    pub fn open(&self) -> bool {
        !self.ended
    }

    /// The review's own findings with no mark (open, asked, debating, agreed, your call): the merge waits on each.
    pub fn unsettled(&self) -> u32 {
        let own = self
            .items
            .iter()
            .filter(|item| holds(item) && prw_pr::items::mark_of(&item.state).is_empty());
        self.pic.findings + u32::try_from(own.count()).unwrap_or(u32::MAX)
    }

    /// The findings point 1 counts: your threads not resolved and the review's unmarked findings. One gone to you is
    /// point 7, one fixed locally is only not pushed.
    pub fn open_findings(&self) -> u32 {
        let for_you = self
            .items
            .iter()
            .filter(|item| holds(item) && item.state == "your_call")
            .count();
        self.unsettled() - u32::try_from(for_you).unwrap_or(0)
    }

    /// A finding of the review went to you: it waits for your pick.
    pub fn finding_for_you(&self) -> bool {
        self.items
            .iter()
            .any(|item| item.kind == "finding" && item.state == "your_call")
    }

    /// The ids of the review's findings in the state `open`: the ones the hook of a Claude of yours names.
    pub fn open_finding_ids(&self) -> Vec<String> {
        self.items
            .iter()
            .filter(|item| item.kind == "finding" && item.state == "open")
            .map(|item| item.id.clone())
            .collect()
    }
}

/// How many fix sessions PR Watch started for the PR's latest fix job (its id is `fix-<key>-<version>`; Your call runs
/// no job, so the note is found by the key); None before it started one.
/// A finding that holds the merge and the approval: any but one Already there (on a line the PR did not change).
fn holds(item: &Item) -> bool {
    item.kind == "finding" && item.detail["existing"] != true
}

fn fix_starts(conn: &prw_core::store::Connection, key: &str) -> Result<Option<u32>, Failure> {
    let under = format!("fix-{key}-");
    Ok(keep::notes_under(conn, FIX_STARTED, &under)?
        .into_iter()
        .filter_map(|(job, count)| {
            Some((
                job.strip_prefix(&under)?.parse::<u64>().ok()?,
                count.parse().ok()?,
            ))
        })
        .max_by_key(|(version, _)| *version)
        .map(|(_, count)| count))
}

/// Every PR prw keeps, by key.
pub fn all(conn: &prw_core::store::Connection, reg: &Registry) -> Result<Vec<Card>, Failure> {
    let table = reg.table(PR);
    let items = door::list(conn, reg, Some(ITEM))?;
    let mut cards = Vec::new();
    for kept in door::list(conn, reg, Some(PR))? {
        let (repo, number) = PrKey::parts_of(&kept.key);
        let repo = repo.to_string();
        let mut pic: Picture = keep::picture(conn, PR, &kept.key)?
            .and_then(|facts| serde_json::from_str(&facts).ok())
            .unwrap_or_default();
        prw_pr::closed::settle(conn, &mut pic);
        pic.private_head = keep::note_get(conn, PRIVATE, &kept.key)?.unwrap_or_default();
        pic.marked = keep::note_get(conn, PASS_MARK, &kept.key)?
            .and_then(|kept| serde_json::from_str::<Mark>(&kept).ok())
            .filter(|mark| mark.head == pic.head)
            .unwrap_or_default();
        let author_name = keep::name_of(conn, &pic.author)?.unwrap_or_else(|| pic.author.clone());
        let kept_key = kept.key.clone();
        let prefix = format!("{}/", kept.key);
        let kinds = keep::items_of(conn, &kept.key)?;
        let rows = items.iter().filter_map(|item| {
            let id = item.key.strip_prefix(&prefix)?;
            let kind = kinds.iter().find(|(name, _)| name == id)?.1.clone();
            let at = format!("{kept_key}/{id}");
            let note = |kind: &str| keep::note_get(conn, kind, &at).ok().flatten();
            Some(Item {
                id: id.into(),
                kind,
                state: item.state.clone(),
                word: item.word.clone(),
                detail: note(DETAIL)
                    .and_then(|text| serde_json::from_str(&text).ok())
                    .unwrap_or_default(),
                said: note("said").unwrap_or_default(),
                what: note(WHAT).unwrap_or_default(),
                closed: note(CLOSED).unwrap_or_default(),
                found: item.since.clone(),
            })
        });
        let held = prw_pr::waits::held(conn, &pic)?;
        let pushed: serde_json::Value = keep::note_get(conn, "pushed", &kept.key)?
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        let state = Pr::parse(&kept.state).ok_or_else(|| {
            refused(format!(
                "{} is in {}, no state of the PR table",
                kept.key, kept.state
            ))
        })?;
        cards.push(Card {
            claim: claimed::Claims(conn).holder(&pic.ticket),
            questions: blocking_questions(conn, &pic.ticket),
            said: crate::said::of(conn, &kept.key, &pic.threads, &pushed)?,
            reviewed_at: keep::note_get(conn, PASS_ENDED_AT, &kept.key)?.unwrap_or_default(),
            criteria: keep::note_get(conn, CRITERIA, &kept.key)?
                .and_then(|text| serde_json::from_str(&text).ok())
                .filter(|table: &serde_json::Value| table["ticket"] == pic.ticket.as_str())
                .unwrap_or_default(),
            pass_head: keep::note_get(conn, PASS_ENDED, &kept.key)?.unwrap_or_default(),
            author_name,
            level: "",
            level_why: String::new(),
            fix_starts: fix_starts(conn, &kept_key)?,
            repo,
            number,
            ended: table
                .and_then(|t| t.state(&kept.state))
                .is_some_and(|s| s.end),
            since: clock::parse(&kept.since).unwrap_or(0),
            read_at: picture_at(conn, &kept.key),
            key: kept.key,
            state,
            word: kept.word,
            owner: kept.owner,
            parked: kept.parked,
            why: kept.why,
            pic,
            items: rows.collect(),
            auto_fix: keep::switch(conn, &kept_key, "auto_fix")?.unwrap_or(false),
            auto_push: keep::switch(conn, &kept_key, "auto_push")?.unwrap_or(false),
            auto_merge: keep::switch(conn, &kept_key, "auto_merge")?.unwrap_or(true),
            held,
            push_hold: keep::note_get(conn, "pushhold", &kept_key)?.unwrap_or_default(),
            push_lost: keep::note_get(conn, "pushlost", &kept_key)?.unwrap_or_default(),
            refused: keep::note_get(conn, "refused", &kept_key)?.unwrap_or_default(),
            rebase: keep::note_get(conn, "rebase-result", &kept_key)?
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or_default(),
            gone: keep::note_get(conn, "merged-gone", &kept_key)?.is_some(),
            branch_deleted: keep::note_get(conn, "branch-deleted", &kept_key)?.is_some(),
            branch_refused: keep::note_get(conn, "branch-refused", &kept_key)?.unwrap_or_default(),
            review: keep::note_get(conn, REVIEW, &kept_key)?
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or_default(),
            changed_since: [TICKET_CHANGED, REFS_CHANGED, TEXT_CHANGED]
                .into_iter()
                .filter_map(|kind| keep::note_get(conn, kind, &kept_key).ok().flatten())
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(", "),
            offered: keep::note_get(conn, OFFERED, &kept_key)?,
            offered_at: keep::note_get(conn, OFFERED_AT, &kept_key)?.unwrap_or_default(),
            lock_live: keep::note_get(conn, LOCK, &kept_key)?.is_some(),
            dropped: keep::note_get(conn, DROPPED, &kept_key)?,
            pushed,
        });
    }
    Ok(cards)
}

/// `all`, with each card told whether a rule of Settings says its author's PRs are not reviewed here.
pub fn all_in(
    conn: &prw_core::store::Connection,
    reg: &Registry,
    state_dir: &StateDir,
) -> Result<Vec<Card>, Failure> {
    let mut cards = all(conn, reg)?;
    let auto_fix = Settings::of(state_dir).auto_fix();
    for card in &mut cards {
        let level = prw_settings::level::of(state_dir, &card.repo, &card.pic.author);
        card.level = level.pass();
        card.level_why = level.why;
        let stay = (card.key.as_str(), card.state.id(), card.since);
        if let Some(who) = prw_pr::autofix::waits_on(conn, auto_fix, stay) {
            card.owner = who;
        }
    }
    Ok(cards)
}

/// When the picture of `key` was kept.
fn picture_at(conn: &prw_core::store::Connection, key: &str) -> i64 {
    conn.query_row(
        "SELECT at FROM pictures WHERE tbl = ?1 AND key = ?2",
        [PR, key],
        |row| row.get(0),
    )
    .unwrap_or(0)
}

/// Who decides each question of `ticket` for others that blocks it and has no answer yet.
fn blocking_questions(conn: &prw_core::store::Connection, ticket: &str) -> Vec<String> {
    if ticket.is_empty() {
        return Vec::new();
    }
    keep::note_get(conn, QUESTIONS, ticket)
        .ok()
        .flatten()
        .and_then(|text| serde_json::from_str::<Vec<serde_json::Value>>(&text).ok())
        .unwrap_or_default()
        .iter()
        .filter(|one| {
            !matches!(one["blocks"].as_str(), None | Some("" | "none")) && one["answer"].is_null()
        })
        .map(|one| one["for"].as_str().unwrap_or_default().to_string())
        .collect()
}
