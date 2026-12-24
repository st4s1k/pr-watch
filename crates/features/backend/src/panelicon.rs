use std::collections::{HashMap, HashSet};

use prw_answers::panel::PanelAnswer;
use prw_answers::reviewnote::ReviewCardNote;
use prw_answers::slices::ErrorsSlice;
use prw_cards::panel::{IconInputs, Panel};
use prw_cards::review_notes::ReviewNotes;
use prw_core::config::Settings;
use prw_core::log;
use prw_core::state::State;
use prw_pr::engine::{PrivateHead, PASS, PASS_ENDED_AT};
use prw_pr::items::{mark_of, DETAIL};
use prw_pr::lockline::Heading;
use prw_pr::mustupdate::MustUpdate;
use prw_pr::picture::{MainDiff, StaleMain};
use prw_pr::pr::Pr;
use prw_store::keep::Keep;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::optid::OptionId;
use prw_types::prkey::PrKey;
use prw_types::{CommitSha, PrNumber, TicketKey};
use serde::Deserialize;
use serde_json::Value;

use crate::cards::CardRoutes;
use crate::runtime::AppRuntime;

const REVIEWCARD: &str = "reviewcard";
const REVIEW_LOCK: &str = "review-lock";
const REVIEW_RUNS: &str = "review-runs";
const REVIEW_STOPPED: &str = "review-stopped";
const REVIEW_OFFERED: &str = "review-offered";
const REBASE_RESULT: &str = "rebase-result";
const WAIT: &str = "wait";

#[derive(Default, Deserialize)]
#[serde(default)]
struct NarrowLock {
    heading: Heading,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct NarrowReview {
    by: String,
    state: String,
    #[serde(default, with = "OptionId")]
    head: Option<CommitSha>,
    mine: bool,
    lock: Option<NarrowLock>,
}

impl NarrowReview {
    fn is_verdict(&self) -> bool {
        matches!(
            self.state.as_str(),
            "APPROVED" | "CHANGES_REQUESTED" | "DISMISSED"
        )
    }

    fn is_given(&self) -> bool {
        matches!(
            self.state.as_str(),
            "APPROVED" | "CHANGES_REQUESTED" | "COMMENTED"
        )
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct NarrowChecks {
    rows: Vec<serde::de::IgnoredAny>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct NarrowThread {
    by: String,
    closed: bool,
    answered: bool,
    marked: String,
}

impl NarrowThread {
    fn open(&self) -> bool {
        !self.closed && self.marked.is_empty() && !self.answered
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct NarrowPic {
    author: String,
    mine: bool,
    draft: bool,
    #[serde(default, with = "OptionId")]
    head: Option<CommitSha>,
    #[serde(flatten)]
    main_diff: MainDiff,
    behind_by: u32,
    base_pr: PrNumber,
    stale_main: Option<StaleMain>,
    checks: NarrowChecks,
    reviews: Vec<NarrowReview>,
    threads: Vec<NarrowThread>,
    requested: Vec<String>,
    #[serde(default, with = "OptionId")]
    ticket: Option<TicketKey>,
}

impl NarrowPic {
    fn head_str(&self) -> &str {
        self.head.as_ref().map_or("", CommitSha::as_str)
    }

    fn stale_main_red(&self) -> bool {
        self.stale_main.as_ref().is_some_and(StaleMain::red)
    }

    fn must_update(&self) -> Option<MustUpdate> {
        MustUpdate::of(&self.main_diff, self.stale_main.as_ref())
    }

    fn my_verdict(&self) -> Option<&NarrowReview> {
        self.reviews
            .iter()
            .rfind(|review| review.mine && review.is_verdict())
    }

    fn my_last_review(&self) -> Option<&NarrowReview> {
        self.reviews
            .iter()
            .rfind(|review| review.mine && review.is_given())
    }

    fn live_lock(&self, ended_after: bool) -> bool {
        if ended_after {
            return false;
        }
        self.reviews
            .iter()
            .rfind(|review| {
                review.mine && review.state == "CHANGES_REQUESTED" && review.lock.is_some()
            })
            .and_then(|review| review.lock.as_ref())
            .is_some_and(|lock| lock.heading != Heading::Stopped)
    }

    fn has_changes_requested(&self) -> bool {
        let mut last: Vec<&NarrowReview> = Vec::new();
        for review in self.reviews.iter().filter(|r| r.is_verdict()) {
            last.retain(|prev| !prev.by.eq_ignore_ascii_case(&review.by));
            last.push(review);
        }
        let head = self.head_str();
        last.into_iter()
            .filter(|review| review.state == "CHANGES_REQUESTED" && review.lock.is_none())
            .any(|review| {
                let old_head = !head.is_empty()
                    && review
                        .head
                        .as_ref()
                        .is_some_and(|commit| commit.as_str() != head);
                let no_open_threads = !self
                    .threads
                    .iter()
                    .any(|t| t.open() && t.by.eq_ignore_ascii_case(&review.by));
                let rerequested = self
                    .requested
                    .iter()
                    .any(|login| login.eq_ignore_ascii_case(&review.by));
                !(old_head && no_open_threads && rerequested)
            })
    }
}

struct OpenRow {
    key: String,
    state: Pr,
    read_at: i64,
    pic: NarrowPic,
}

struct TurnNotes {
    reviewcard: HashMap<String, ReviewCardNote>,
    review_lock: HashSet<String>,
    review_runs: HashMap<String, Vec<Value>>,
    review_stopped: HashMap<String, String>,
    review_offered: HashMap<String, String>,
    pass_ended_at: HashMap<String, String>,
    pass_keys: HashSet<String>,
}

impl TurnNotes {
    fn load(conn: &Db) -> Self {
        let keep = Keep::on(conn);
        let reviewcard = keep
            .notes_under(REVIEWCARD, "")
            .unwrap_or_default()
            .into_iter()
            .map(|(k, v)| {
                let note = ReviewNotes::parse_note(&k, &v);
                (k, note)
            })
            .collect();
        let review_lock = keep
            .notes_under(REVIEW_LOCK, "")
            .unwrap_or_default()
            .into_iter()
            .map(|(k, _)| k)
            .collect();
        let review_runs = keep
            .notes_under(REVIEW_RUNS, "")
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(k, v)| Some((k, serde_json::from_str(&v).ok()?)))
            .collect();
        let review_stopped = keep
            .notes_under(REVIEW_STOPPED, "")
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(k, v)| {
                let parsed: Value = serde_json::from_str(&v).ok()?;
                let head = parsed["head"].as_str().filter(|h| !h.is_empty())?;
                Some((k, head.to_string()))
            })
            .collect();
        let review_offered = keep
            .notes_under(REVIEW_OFFERED, "")
            .unwrap_or_default()
            .into_iter()
            .collect();
        let pass_ended_at = keep
            .notes_under(PASS_ENDED_AT, "")
            .unwrap_or_default()
            .into_iter()
            .collect();
        let pass_keys = conn
            .rx()
            .query_map("SELECT key FROM states WHERE tbl = ?1", [PASS], |row| {
                row.get::<_, String>(0)
            })
            .unwrap_or_default()
            .into_iter()
            .collect();
        Self {
            reviewcard,
            review_lock,
            review_runs,
            review_stopped,
            review_offered,
            pass_ended_at,
            pass_keys,
        }
    }

    fn asking(&self, conn: &Db, key: &str) -> bool {
        let Some(background) = self
            .reviewcard
            .get(key)
            .and_then(|note| note.background.as_ref())
        else {
            return false;
        };
        if !background.reviewing() || background.paused.is_some() {
            return false;
        }
        background
            .session
            .as_deref()
            .is_some_and(|id| Keep::on(conn).session_asks(id).unwrap_or(false))
    }

    fn running(&self, key: &str) -> bool {
        self.reviewcard
            .get(key)
            .is_some_and(ReviewCardNote::reviewing)
    }

    fn paused(&self, key: &str) -> bool {
        self.reviewcard
            .get(key)
            .and_then(|note| note.background.as_ref())
            .is_some_and(|background| background.paused.is_some())
    }

    fn queued(&self, key: &str) -> bool {
        self.reviewcard
            .get(key)
            .is_some_and(|note| note.queued.is_some())
    }

    fn stop_count(&self, key: &str, head: &str) -> usize {
        let short: String = head.chars().take(7).collect();
        if short.is_empty() {
            return 0;
        }
        self.review_runs.get(key).map_or(0, |runs| {
            runs.iter()
                .take_while(|run| run["outcome"] == "stopped" && run["head"] == short)
                .take(2)
                .count()
        })
    }

    fn ended_after(&self, key: &str, read_at: i64) -> bool {
        self.pass_ended_at
            .get(key)
            .and_then(|stamp| clock::parse(stamp))
            .is_some_and(|ended| ended >= read_at)
    }
}

struct MineNotes {
    waits: HashMap<String, Value>,
    rebase: HashMap<String, Value>,
    private_head: HashMap<String, String>,
    auto_merge_switch: HashMap<String, bool>,
    finding_items: HashMap<String, Vec<(String, String)>>,
    item_details: HashMap<String, Value>,
}

impl MineNotes {
    fn load(conn: &Db) -> Self {
        let keep = Keep::on(conn);
        let waits = keep
            .notes_under(WAIT, "")
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(k, v)| Some((k, serde_json::from_str(&v).ok()?)))
            .collect();
        let rebase = keep
            .notes_under(REBASE_RESULT, "")
            .unwrap_or_else(|why| {
                log::action(&format!(
                    "menu bar icon: the rebase results could not be read and count as none: {why}"
                ));
                Vec::new()
            })
            .into_iter()
            .filter_map(|(k, v)| Some((k, serde_json::from_str(&v).ok()?)))
            .collect();
        let private_head = PrivateHead::all(conn)
            .unwrap_or_default()
            .into_iter()
            .collect();
        let auto_merge_switch = conn
            .rx()
            .query_map(
                "SELECT key, value FROM switches WHERE name = 'auto_merge'",
                [],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)? != 0)),
            )
            .unwrap_or_default()
            .into_iter()
            .collect();
        let mut finding_items: HashMap<String, Vec<(String, String)>> = HashMap::new();
        let rows = conn
            .rx()
            .query_map(
                "SELECT i.pr, i.item, s.state FROM items i JOIN states s ON s.tbl = 'item' AND s.key = i.pr || '/' || i.item WHERE i.kind = 'finding'",
                [],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                    ))
                },
            )
            .unwrap_or_default();
        for (pr, item, state) in rows {
            finding_items.entry(pr).or_default().push((item, state));
        }
        let item_details = keep
            .notes_under(DETAIL, "")
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(k, v)| Some((k, serde_json::from_str(&v).ok()?)))
            .collect();
        Self {
            waits,
            rebase,
            private_head,
            auto_merge_switch,
            finding_items,
            item_details,
        }
    }

    fn wait_yours(&self, row: &OpenRow) -> Option<bool> {
        let mark = self.waits.get(&row.key).or_else(|| {
            row.pic
                .ticket
                .as_ref()
                .and_then(|ticket| self.waits.get(ticket.as_str()))
        })?;
        let who = mark["who"].as_str().unwrap_or("").trim();
        let yours = who.eq_ignore_ascii_case("you")
            || (!row.pic.author.is_empty() && who.eq_ignore_ascii_case(&row.pic.author));
        Some(yours)
    }

    fn has_open_finding(&self, row: &OpenRow) -> bool {
        let head = row.pic.head_str();
        if head.is_empty() {
            return false;
        }
        let reviewed = self
            .private_head
            .get(&row.key)
            .is_some_and(|sha| sha == head);
        if !reviewed {
            return false;
        }
        let Some(items) = self.finding_items.get(&row.key) else {
            return false;
        };
        items.iter().any(|(id, state)| {
            if !mark_of(state).is_empty() {
                return false;
            }
            let at = format!("{}/{id}", row.key);
            let existing = self
                .item_details
                .get(&at)
                .is_some_and(|detail| detail["existing"] == true);
            !existing || state == "your_call"
        })
    }
}

pub struct PanelIcon;

impl PanelIcon {
    pub fn read(
        runtime: &AppRuntime,
        conn: &Db,
        errors: Option<&ErrorsSlice>,
        now: i64,
    ) -> PanelAnswer {
        let configured = runtime.state_dir.config().is_file();
        let watcher = runtime.watcher.status();
        let update = CardRoutes::update_status(&runtime.state_dir, &*runtime.parts);
        let plus_migration = !cfg!(feature = "plus")
            && prw_updates::Migration::uses_plus_features(&runtime.state_dir, Some(conn))
            && !prw_updates::Migration::is_dismissed(conn);
        let (your_turn, needs_you) = Self::counts(&runtime.state_dir, conn);
        let (errors_open, errors_worst) = match errors {
            Some(slice) => (slice.errors.open, slice.errors.worst.as_deref()),
            None => (0, None),
        };
        Panel::of_icon(&IconInputs {
            configured,
            your_turn,
            needs_you,
            watcher: &watcher,
            errors_open,
            errors_worst,
            update: &update,
            plus_migration,
            now,
        })
    }

    fn counts(state_dir: &prw_types::statedir::StateDir, conn: &Db) -> (usize, usize) {
        let settings = Settings::of(state_dir);
        let watched: HashSet<String> = settings
            .watched()
            .into_iter()
            .map(|repo| repo.name.to_string())
            .collect();
        if watched.is_empty() {
            return (0, 0);
        }
        let rows = Self::open_rows(conn, &watched);
        if rows.is_empty() {
            return (0, 0);
        }
        let turn_notes = TurnNotes::load(conn);
        let your_turn = rows
            .iter()
            .filter(|row| !row.pic.mine && Self::theirs_needs_you(conn, row, &turn_notes))
            .count();
        let needs_you = if cfg!(feature = "plus") && rows.iter().any(|row| row.pic.mine) {
            let mine_notes = MineNotes::load(conn);
            let auto_merge = settings.auto_merge();
            rows.iter()
                .filter(|row| {
                    row.pic.mine
                        && Self::mine_needs_you(conn, row, &turn_notes, &mine_notes, auto_merge)
                })
                .count()
        } else {
            0
        };
        (your_turn, needs_you)
    }

    fn open_rows(conn: &Db, watched: &HashSet<String>) -> Vec<OpenRow> {
        let raw = conn
            .rx()
            .query_map(
                "SELECT s.key, s.state, COALESCE(p.at, 0), COALESCE(p.facts, '')
                 FROM states s
                 LEFT JOIN pictures p ON p.tbl = 'pr' AND p.key = s.key
                 WHERE s.tbl = 'pr' AND s.state NOT IN ('merged', 'closed')",
                [],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, i64>(2)?,
                        row.get::<_, String>(3)?,
                    ))
                },
            )
            .unwrap_or_default();
        raw.into_iter()
            .filter_map(|(key, state_str, read_at, facts)| {
                let repo = PrKey::repo_of(&key)?;
                if !watched.contains(repo) {
                    return None;
                }
                let state = Pr::parse(&state_str)?;
                let pic = if facts.is_empty() {
                    NarrowPic::default()
                } else {
                    serde_json::from_str(&facts).unwrap_or_default()
                };
                Some(OpenRow {
                    key,
                    state,
                    read_at,
                    pic,
                })
            })
            .collect()
    }

    fn theirs_needs_you(conn: &Db, row: &OpenRow, notes: &TurnNotes) -> bool {
        if row.pic.draft || row.state == Pr::Held {
            return false;
        }
        if row
            .pic
            .my_verdict()
            .is_some_and(|review| review.state == "APPROVED")
        {
            return false;
        }
        let key = &row.key;
        let running = notes.running(key);
        let queued = notes.queued(key);
        let lock_live = notes.review_lock.contains(key);
        let live_lock = row.pic.live_lock(notes.ended_after(key, row.read_at));
        let has_runs = notes.review_runs.get(key).is_some_and(|r| !r.is_empty());
        let has_pass = notes.pass_keys.contains(key)
            || notes.pass_ended_at.get(key).is_some_and(|s| !s.is_empty())
            || queued
            || running
            || lock_live
            || live_lock
            || has_runs;
        if !(has_pass || row.pic.my_last_review().is_some()) {
            return false;
        }
        if notes.asking(conn, key) {
            return true;
        }
        if running || lock_live || live_lock || queued {
            return false;
        }
        let head = row.pic.head_str();
        let stopped = notes.stop_count(key, head) >= 2
            || (!head.is_empty() && notes.review_stopped.get(key).is_some_and(|s| s == head));
        if stopped {
            return true;
        }
        notes
            .review_offered
            .get(key)
            .is_some_and(|offered| offered == head)
            && row.pic.must_update().is_none()
    }

    fn mine_needs_you(
        conn: &Db,
        row: &OpenRow,
        turn: &TurnNotes,
        mine: &MineNotes,
        auto_merge: bool,
    ) -> bool {
        if row.state == Pr::Stopped {
            return true;
        }
        if let Some(yours) = mine.wait_yours(row) {
            return yours;
        }
        if !row.pic.checks.rows.is_empty() {
            return true;
        }
        let behind = row.pic.main_diff.behind_main
            || row.pic.main_diff.conflicts
            || row.pic.stale_main_red()
            || row.pic.behind_by > 0;
        let skipped = mine
            .rebase
            .get(&row.key)
            .is_some_and(|note| note["state"] == "skipped");
        let moved = row.pic.base_pr.get() > 0 && !row.pic.main_diff.conflicts && !skipped;
        let urgent = behind && !moved;
        if turn.running(&row.key) {
            if turn.paused(&row.key) {
                return false;
            }
            return turn.asking(conn, &row.key) || urgent;
        }
        if turn.queued(&row.key) {
            return urgent;
        }
        if mine.has_open_finding(row) {
            return true;
        }
        if behind {
            return !moved;
        }
        if row.pic.has_changes_requested() {
            return true;
        }
        if row.state == Pr::YourCall {
            return true;
        }
        if row.state == Pr::ReadyToMerge {
            let pr_auto = mine
                .auto_merge_switch
                .get(&row.key)
                .copied()
                .unwrap_or(true);
            if !(auto_merge && pr_auto) {
                return true;
            }
        }
        false
    }
}

#[cfg(test)]
#[path = "tests/panelicon.rs"]
mod tests;
