//! The kept PRs: each one's state with its owner, its latest picture and its items.
use prw_core::checkouts::FIX_STARTED;
use prw_core::config::Settings;
use prw_core::prkey::PrKey;
use prw_core::state::State;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::Registry;
use prw_core::wire::{refused, Failure};
use prw_core::{claimed, clock, door, keep};
use prw_pr::autofix::FixOwner;
use prw_pr::call::Call;
use prw_pr::engine::{PASS_MARK, PRIVATE, QUESTIONS, REPLY_POSTED_AT, REPLY_UNSURE};
use prw_pr::jobs::Job;
use prw_pr::picture::{Mark, Picture, Thread};
use prw_pr::pr::Pr;
use serde_json::{json, Map, Value};

use crate::items::Items;
use crate::merge_notes::MergeNotes;
use crate::push_notes::PushNotes;
use crate::review_notes::ReviewNotes;

pub const PR: &str = "pr";
const ITEM: &str = "item";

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
    pub items: Items,
    pub ended: bool,
    /// The card's own Auto-fix switch (on until its owner flips it).
    pub auto_fix: bool,
    /// What the passes' owner kept for the card's private review.
    pub review: ReviewNotes,
    /// What the push and rebase crates kept for the card.
    pub push: PushNotes,
    /// What the merge kept for the card.
    pub merge: MergeNotes,
    /// Who decides each question for others that blocks the PR's ticket and has no answer (`for` of each).
    pub questions: Vec<String>,
    /// What your session said of each teammate's comment, by thread (see `Card::said`).
    pub said: Value,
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
    /// The call of the check or conflict session that moved the card to Your call (its move says "<job> done: told_you");
    /// any other Your call has none, so an old note shows nowhere.
    pub fn session_call(&self) -> Option<(Job, &Call)> {
        let job = Job::of_call(&self.why)?;
        let call = self
            .merge
            .call
            .as_ref()
            .filter(|_| self.state == Pr::YourCall)?;
        Some((job, call))
    }

    /// The failing checks as the card lists them, the required ones first: the name, GitHub's page, when it ended, the Actions run, what
    /// was done about it at this head (its rerun) and the check session that looked at it and told you.
    pub fn failing_checks(&self) -> Vec<Value> {
        let pic = &self.pic;
        let rerun = |name: &str| {
            self.merge
                .reruns
                .iter()
                .find(|(check, kept)| check == name && kept.head == pic.head)
                .map(|(_, kept)| json!({"at": kept.at, "ok": kept.ok, "why": kept.why, "by": kept.by}))
        };
        let session = self
            .session_call()
            .filter(|(job, call)| *job == Job::Check && !call.session.is_empty())
            .map(|(_, call)| json!({"name": call.session, "at": call.at}));
        let required = pic.checks.rows.iter().map(|row| (row, true));
        let optional = pic.checks.optional.iter().map(|row| (row, false));
        required
            .chain(optional)
            .map(|(row, required)| {
                json!({
                    "name": row.name, "required": required, "url": row.url, "at": row.at, "run": row.run(),
                    "rerun": rerun(&row.name), "session": session,
                })
            })
            .collect()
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

    /// The PR waits for you to answer: your call, or a merge GitHub refused twice at its head.
    pub fn needs_your_call(&self) -> bool {
        self.state.needs_your_call() || (self.state == Pr::MergeRefused && self.merge.refused_yours)
    }

    pub fn open(&self) -> bool {
        !self.ended
    }

    /// The review's own findings with no mark (open, asked, debating, agreed, your call): the merge waits on each.
    pub fn unsettled(&self) -> u32 {
        self.pic.findings + self.items.unsettled()
    }

    /// The findings point 1 counts: your threads not resolved and the review's unmarked findings. One gone to you is
    /// point 7, one fixed locally is only not pushed.
    pub fn open_findings(&self) -> u32 {
        self.unsettled() - self.items.for_you()
    }

    /// What waits for your decision: `[{key, id, text}]`, the findings gone to you first, then the comments your
    /// session left to you.
    pub fn calls(&self) -> Vec<Value> {
        let comments = self
            .pic
            .threads
            .iter()
            .filter(|thread| self.said[&thread.id]["state"] == "your call")
            .map(|thread| {
                let (label, why) = (self.pic.label(&thread.id), self.said[&thread.id]["why"].as_str().unwrap_or_default());
                let why = if why.is_empty() { "your session asks you" } else { why };
                json!({"key": format!("comment:{}:{}", thread.id, why), "id": label, "text": format!("{label} from {}: {why}", thread.by)})
            });
        self.items
            .calls(self.since)
            .into_iter()
            .chain(comments)
            .collect()
    }

    /// Every PR prw keeps, by key.
    pub fn all(conn: &Connection, reg: &Registry) -> Result<Vec<Card>, Failure> {
        let table = reg.table(PR);
        let listed = door::KeyState::list(conn, reg, Some(ITEM))?;
        let mut cards = Vec::new();
        for kept in door::KeyState::list(conn, reg, Some(PR))? {
            let (repo, number) = PrKey::parts_of(&kept.key);
            let repo = repo.to_string();
            let mut pic: Picture = keep::Keep::on(conn)
                .picture(PR, &kept.key)?
                .and_then(|facts| serde_json::from_str(&facts).ok())
                .unwrap_or_default();
            pic.settle_closed(conn);
            pic.staged_fixes = Picture::fix_staged(conn, &kept.key)?;
            pic.private_head = keep::Keep::on(conn)
                .note_get(PRIVATE, &kept.key)?
                .unwrap_or_default();
            pic.marked = keep::Keep::on(conn)
                .note_get(PASS_MARK, &kept.key)?
                .and_then(|kept| serde_json::from_str::<Mark>(&kept).ok())
                .filter(|mark| mark.head == pic.head)
                .unwrap_or_default();
            let author_name = keep::Keep::on(conn)
                .name_of(&pic.author)?
                .unwrap_or_else(|| pic.author.clone());
            let state = Pr::parse(&kept.state).ok_or_else(|| {
                refused(format!(
                    "{} is in {}, no state of the PR table",
                    kept.key, kept.state
                ))
            })?;
            let push = PushNotes::of(conn, &kept.key)?;
            cards.push(Card {
                claim: claimed::Claims(conn).holder(&pic.ticket),
                questions: Self::blocking_questions(conn, &pic.ticket),
                said: Self::said(conn, &kept.key, &pic.threads, &push.pushed)?,
                review: ReviewNotes::of(conn, &kept.key, &pic.ticket)?,
                merge: MergeNotes::of(conn, &kept.key, &pic)?,
                items: Items::of(conn, &kept.key, &listed)?,
                author_name,
                level: "",
                level_why: String::new(),
                fix_starts: Self::fix_starts(conn, &kept.key)?,
                repo,
                number,
                ended: table
                    .and_then(|t| t.state(&kept.state))
                    .is_some_and(|s| s.end),
                since: clock::parse(&kept.since).unwrap_or(0),
                read_at: Self::picture_at(conn, &kept.key),
                state,
                word: kept.word,
                owner: kept.owner,
                parked: kept.parked,
                why: kept.why,
                auto_fix: keep::Keep::on(conn)
                    .switch(&kept.key, "auto_fix")?
                    .unwrap_or(false),
                key: kept.key,
                pic,
                push,
            });
        }
        Ok(cards)
    }

    /// `all`, with each card told whether a rule of Settings says its author's PRs are not reviewed here.
    pub fn all_in(
        conn: &Connection,
        reg: &Registry,
        state_dir: &StateDir,
    ) -> Result<Vec<Card>, Failure> {
        let mut cards = Self::all(conn, reg)?;
        let settings = Settings::of(state_dir);
        let auto_fix = settings.auto_fix();
        for card in &mut cards {
            card.pic.hold_push = !(settings.auto_push() && card.push.auto);
            let level = prw_settings::level::Level::of(state_dir, &card.repo, &card.pic.author);
            card.level = level.pass();
            card.level_why = level.why;
            if let Some(who) =
                FixOwner::of(conn, auto_fix).waits_on(&card.key, card.state.id(), card.since)
            {
                card.owner = who;
            }
        }
        Ok(cards)
    }

    /// How many fix sessions PR Watch started for the PR's latest fix job (its id is `fix-<key>-<version>`; Your call
    /// runs no job, so the note is found by the key); None before it started one.
    fn fix_starts(conn: &Connection, key: &str) -> Result<Option<u32>, Failure> {
        let under = format!("fix-{key}-");
        Ok(keep::Keep::on(conn)
            .notes_under(FIX_STARTED, &under)?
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

    /// When the picture of `key` was kept.
    fn picture_at(conn: &Connection, key: &str) -> i64 {
        conn.query_row(
            "SELECT at FROM pictures WHERE tbl = ?1 AND key = ?2",
            [PR, key],
            |row| row.get(0),
        )
        .unwrap_or(0)
    }

    /// {<thread id>: {state, why, reply, posted, pushed, unsure}} for the threads your session has said a word on (`prw settled`,
    /// `prw your-call`): its word and why, the reply it drafted, when that went up (or got no answer), and the push that carried
    /// the fix. The page draws "fixed, pushed abc1234 · replied".
    fn said(
        conn: &Connection,
        key: &str,
        threads: &[Thread],
        pushed: &Value,
    ) -> Result<Value, Failure> {
        let mut found = Map::new();
        for thread in threads {
            let at = format!("{key}/{}", thread.id);
            let Some(said) = keep::Keep::on(conn).note_get("said", &at)? else {
                continue;
            };
            let (state, why) = said.split_once(": ").unwrap_or((&said, ""));
            let reply = keep::Replies::on(conn).last(key, &thread.id)?;
            let posted = keep::Keep::on(conn)
                .note_get(REPLY_POSTED_AT, &at)?
                .filter(|_| reply.as_ref().is_some_and(|(_, up)| *up));
            let carried = pushed["ids"]
                .as_array()
                .is_some_and(|ids| ids.iter().any(|id| id.as_str() == Some(thread.id.as_str())));
            found.insert(
                thread.id.clone(),
                json!({
                    "state": state, "why": why, "reply": reply.map(|(body, _)| body).unwrap_or_default(), "posted": posted,
                    "pushed": pushed["sha"].as_str().filter(|_| carried),
                    "unsure": keep::Keep::on(conn).note_get(REPLY_UNSURE, &at)?.is_some(),
                }),
            );
        }
        Ok(Value::Object(found))
    }

    /// Who decides each question of `ticket` for others that blocks it and has no answer yet.
    fn blocking_questions(conn: &Connection, ticket: &str) -> Vec<String> {
        if ticket.is_empty() {
            return Vec::new();
        }
        keep::Keep::on(conn)
            .note_get(QUESTIONS, ticket)
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str::<Vec<Value>>(&text).ok())
            .unwrap_or_default()
            .iter()
            .filter(|one| {
                !matches!(one["blocks"].as_str(), None | Some("" | "none"))
                    && one["answer"].is_null()
            })
            .map(|one| one["for"].as_str().unwrap_or_default().to_string())
            .collect()
    }
}
