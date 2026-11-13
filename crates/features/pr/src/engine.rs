//! What every word of the PR's flow shares: the call's context, the answer, a move through the door that names the
//! owner to start, and the picture as it is now.

use prw_core::check::Round;
use prw_core::clock;
use prw_core::config::Settings;
use prw_core::door;
use prw_core::fold::fold;
use prw_core::keep;
use prw_core::pass::Pass;
use prw_core::prkey::PrKey;
use prw_core::settings::Repo;
use prw_core::state::State;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::{Registry, TableDef};
use prw_core::uncounted;
use prw_core::wire::{usage, Failure};
use serde_json::{json, Value};

use crate::autofix::{self, noted, TAKEN};
use crate::closed::UNCHANGED;
use crate::items::DETAIL;
use crate::picture::{Mark, Picture};
use crate::pr::Pr;
use crate::read::oldrows::old_prefixes;
use crate::waits;

pub const PR: &str = "pr";
/// The note of the head the private review of your own PR read last (key: the PR).
pub const PRIVATE: &str = "privreviewed";
/// The note that the staged fixes wait for the private review to read them (key: the PR). Put when a fix session says
/// its fixes are staged and Private review is on; the review's end takes it away.
pub const STAGED_UNREAD: &str = "staged-unread";
/// The note (key: `<pr>/<head>`) that a head is the earlier head `value` with its patches unchanged, after a rebase.
pub const REBASED_SAME: &str = "rebased-same";
/// The table of the review passes (the reviews crate owns it).
pub const PASS: &str = <Pass as State>::TABLE;

/// Whether the key's review pass is coming: queued, running or paused.
pub fn pass_active(conn: &Connection, key: &str) -> Result<bool, Failure> {
    Ok(door::read(conn, PASS, key)?
        .and_then(|kept| Pass::parse(&kept.state))
        .is_some_and(Pass::is_coming))
}

/// The note of the latest beat of the session that works a PR (key: the PR): the session watch writes it each minute.
/// The clock of a PR In review with no pass counts from it.
pub const OWNER_BEAT: &str = "ownerbeat";

/// The head each review pass ended on (kept by the reviews).
pub const PASS_ENDED: &str = "pass-ended";
/// When it ended (the stamp), for the card's "reviewed at".
pub const PASS_ENDED_AT: &str = "pass-ended-at";
/// What the last pass began with (a `Mark`, key: the PR): news is what came after it.
pub const PASS_MARK: &str = "pass-mark";
/// When a reply went up, and that its post got no answer (it may be there: the next try reads the thread first);
/// both kept at `<PR>/<thread>` for the card.
pub const REPLY_POSTED_AT: &str = "reply-posted-at";
pub const REPLY_UNSURE: &str = "reply-unsure";
/// What a fix session says its push fixes (key: the PR), kept for the push; and that a push landed and the note's post
/// did not, so the next check posts it.
pub const PUSH_NOTE: &str = "push_note";
pub const PUSH_NOTE_DUE: &str = "push_note_due";
/// A ticket's questions for others (the tickets crate writes them; the cards read the ones that block).
pub const QUESTIONS: &str = "ticket-questions";
/// The note of the head a red required check was run again at (key: the PR).
pub const RERUN: &str = "rerun";
/// The note that the base branch's own checks are red (key: `<repo>:<base>`).
pub const MAIN_RED: &str = "mainred";
/// The notes of a merged PR (the merge writes them, the check and the cards read them): taken off the page, and its
/// branch deleted.
pub const MERGED_GONE: &str = "merged-gone";
pub const BRANCH_DELETED: &str = "branch-deleted";

/// The key of a PR's base branch in the notes: `<repo>:<base>`.
pub fn main_key(pr_key: &str, base: &str) -> String {
    format!("{}:{base}", PrKey::repo_of(pr_key).unwrap_or(pr_key))
}

pub struct Ctx<'a> {
    pub conn: &'a mut Connection,
    pub state_dir: &'a StateDir,
    pub reg: &'a Registry,
    pub now: i64,
    /// The global Auto-fix switch (`auto_fix.on`, on by default); each PR's own switch comes on top.
    pub auto_fix: bool,
    /// The global Auto-push switch (`auto_push.on`, on by default); each PR's own switch comes on top.
    pub auto_push: bool,
    /// The global Auto-merge switch (`auto_merge.on`, off by default); each PR's own switch comes on top.
    pub auto_merge: bool,
}

/// The job whose owner must start: its kind and its id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Start {
    pub kind: &'static str,
    pub job: String,
}

/// What a call did to one PR.
#[derive(Clone, Debug)]
pub struct Answer {
    pub key: String,
    pub state: String,
    pub moved: bool,
    pub start: Option<Start>,
    /// A done that waits for its turn was kept, not acted on.
    pub kept: bool,
    pub parked: bool,
    pub why: String,
}

impl Answer {
    pub fn new(key: &str, state: &str) -> Answer {
        Answer {
            key: key.into(),
            state: state.into(),
            moved: false,
            start: None,
            kept: false,
            parked: false,
            why: String::new(),
        }
    }

    pub fn json(&self) -> Value {
        let start = self
            .start
            .as_ref()
            .map(|start| json!({"kind": start.kind, "job": start.job}));
        json!({
            "key": self.key, "state": self.state, "moved": self.moved, "start": start,
            "kept": self.kept, "parked": self.parked, "why": self.why,
        })
    }

    pub fn line(&self) -> String {
        let how = if self.moved { "" } else { " (unchanged)" };
        let start = self
            .start
            .as_ref()
            .map(|start| format!(" · start {} {}", start.kind, start.job))
            .unwrap_or_default();
        let why = if self.why.is_empty() {
            String::new()
        } else {
            format!(" · {}", self.why)
        };
        format!("{}: {}{how}{start}{why}\n", self.key, self.state)
    }
}

impl<'a> Ctx<'a> {
    /// The context of one call: now, and the three global switches of `settings`, the call's one read of them.
    pub fn new(
        conn: &'a mut Connection,
        reg: &'a Registry,
        state_dir: &'a StateDir,
        settings: &Settings,
    ) -> Ctx<'a> {
        Ctx {
            conn,
            state_dir,
            reg,
            now: clock::now(),
            auto_fix: settings.auto_fix(),
            auto_push: settings.auto_push(),
            auto_merge: settings.auto_merge(),
        }
    }

    /// The context of a step of the check.
    pub fn of(round: &'a mut Round) -> Ctx<'a> {
        Ctx {
            conn: round.conn,
            state_dir: round.state_dir,
            reg: round.registry,
            now: round.now,
            auto_fix: round.auto_fix,
            auto_push: round.auto_push,
            auto_merge: round.auto_merge,
        }
    }

    /// The check as its steps see it: the `repos` it watched, the ones it could not read (`failed`, with why) and the
    /// pictures it read, which `pictures::found` hands back to a step.
    pub fn round<'b>(
        &'b mut self,
        repos: &'b [Repo],
        failed: &'b [(String, String)],
        found: &'b mut Vec<Picture>,
    ) -> Round<'b> {
        Round {
            state_dir: self.state_dir,
            conn: self.conn,
            registry: self.reg,
            now: self.now,
            auto_fix: self.auto_fix,
            auto_push: self.auto_push,
            auto_merge: self.auto_merge,
            repos,
            failed,
            found,
        }
    }
}

impl Ctx<'_> {
    pub fn table(&self) -> Result<&TableDef, Failure> {
        self.reg.table(PR).ok_or_else(|| usage("no table pr"))
    }

    /// The word the page shows for a state id.
    pub fn word(&self, id: &str) -> String {
        self.table()
            .ok()
            .and_then(|table| table.state(id))
            .map_or(id.to_string(), |state| state.word.to_string())
    }

    /// The latest picture of the key with the facts prw keeps: a change asked, fixes staged.
    pub fn picture(&self, key: &str) -> Result<Picture, Failure> {
        let mut picture = match keep::picture(self.conn, PR, key)? {
            Some(facts) => serde_json::from_str(&facts)
                .map_err(|why| usage(format!("the picture of {key} is not readable: {why}")))?,
            None => Picture {
                key: key.into(),
                mine: true,
                ..Picture::default()
            },
        };
        picture.change_asked = keep::change_open(self.conn, key)?;
        picture.handed = u32::try_from(
            crate::items::list(self, key)?
                .iter()
                .filter(|row| row.kind == "change" && row.state == "open")
                .count(),
        )
        .unwrap_or(u32::MAX);
        // a finding of the private review is an item: it holds the PR in Fixing like a thread of yours
        picture.findings = picture
            .findings
            .max(crate::items::open_findings(self, key)?.len() as u32);
        let debating = crate::debate::debating(self, key)?;
        picture.debating = u32::try_from(debating.len()).unwrap_or(u32::MAX);
        picture.debate_unread = debating.iter().any(|(_, unread)| *unread);
        picture.private_head = keep::note_get(self.conn, PRIVATE, key)?.unwrap_or_default();
        picture.pass_active = pass_active(self.conn, key)?;
        picture.ended_head = keep::note_get(self.conn, PASS_ENDED, key)?.unwrap_or_default();
        picture.marked = keep::note_get(self.conn, PASS_MARK, key)?
            .and_then(|kept| serde_json::from_str::<Mark>(&kept).ok())
            .filter(|mark| mark.head == picture.head)
            .unwrap_or_default();
        picture.staged_fixes = keep::items_in(self.conn, key, "staged")? > 0
            || keep::staged(self.conn, key)?.is_some();
        picture.staged_unread =
            picture.staged_fixes && keep::note_get(self.conn, STAGED_UNREAD, key)?.is_some();
        picture.hold_push =
            !(self.auto_push && keep::switch(self.conn, key, "auto_push")?.unwrap_or(false));
        self.merge_facts(&mut picture)?;
        Ok(picture)
    }

    /// The facts of a PR's way to the merge that prw keeps: a red check run again at this head, the base's own checks
    /// red, Auto-merge off, a wait that holds it.
    fn merge_facts(&self, picture: &mut Picture) -> Result<(), Failure> {
        let key = picture.key.as_str();
        picture.rerun_due = picture.checks.failing > 0
            && keep::note_get(self.conn, RERUN, key)?.as_deref() != Some(picture.head.as_str());
        picture.main_red =
            keep::note_get(self.conn, MAIN_RED, &main_key(key, &picture.base))?.is_some();
        picture.held = waits::held(self.conn, picture)?.map(|held| held.text);
        let off = !(self.auto_merge && keep::switch(self.conn, key, "auto_merge")?.unwrap_or(true));
        picture.hold_merge = off || (picture.approvals > 0 && self.built_on_open(picture)?);
        Ok(())
    }

    /// The PR's base is the branch of another open PR of the same repo: its base merges it, never itself.
    fn built_on_open(&self, picture: &Picture) -> Result<bool, Failure> {
        for key in crate::pictures::open_keys(self)? {
            if key == picture.key || !PrKey::same_repo(&picture.key, &key) {
                continue;
            }
            let theirs: Option<Picture> = keep::picture(self.conn, PR, &key)?
                .and_then(|facts| serde_json::from_str(&facts).ok());
            if theirs.is_some_and(|other| !other.branch.is_empty() && other.branch == picture.base)
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// When the session that works the PR last showed a sign of life; 0 when none did.
    fn owner_beat(&self, key: &str) -> i64 {
        keep::note_get(self.conn, OWNER_BEAT, key)
            .ok()
            .flatten()
            .and_then(|text| text.parse().ok())
            .unwrap_or(0)
    }

    /// A key past its state's time limit parks with one line. Ok(true): it parked now.
    pub fn park_if_overdue(&mut self, key: &str) -> Result<bool, Failure> {
        let Some(kept) = door::read(self.conn, PR, key)? else {
            return Ok(false);
        };
        let in_review = Pr::parse(&kept.state) == Some(Pr::InReview);
        // a review coming is the wait of the pass, which has its own limits
        if in_review && pass_active(self.conn, key)? {
            return Ok(false);
        }
        let state = self.table()?.state(&kept.state).copied();
        let state =
            state.map(|def| autofix::lived(self.conn, self.auto_fix, (PR, key, kept.since), def));
        // a PR In review with no pass is the owner's while its session beats (the session watch writes the beat)
        let since = if in_review {
            kept.since.max(self.owner_beat(key))
        } else {
            kept.since
        };
        // a limit counts awake time: the Mac asleep or PR Watch paused is not waiting
        let from = self.now - uncounted::awake(since, self.now);
        match state {
            Some(def) if !kept.parked && def.overdue(from, self.now) => {
                let minutes = def.limit.unwrap_or(0);
                let line = format!("{} for over {minutes} minutes: parked", def.word);
                door::park(self.conn, PR, key, &line)
            }
            Some(_) | None => Ok(false),
        }
    }

    /// Whether the fix session took the PR `key` in the stay that began at `since`.
    pub fn fix_took(&self, key: &str, since: i64) -> bool {
        noted(self.conn, TAKEN, key, since).is_some()
    }

    /// Whether the finding is on a line the PR did not change (Already there): it holds nothing.
    pub fn existing(&self, pr: &str, id: &str) -> bool {
        keep::note_get(self.conn, DETAIL, &format!("{pr}/{id}"))
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
            .is_some_and(|detail| detail["existing"] == true)
    }

    /// The keys of the merged PRs to read again: a branch is deleted on GitHub after the merge (by hand, or a rule of the
    /// repo), and the Merged list says so only if it is read again. Only a PR on the list within `keep` seconds of now,
    /// whose branch was there at the last read and is not PR Watch's to delete, is worth a call.
    pub fn merged_to_read_again(&self, keep: i64) -> Result<Vec<String>, Failure> {
        let mut keys = Vec::new();
        for kept in door::list(self.conn, self.reg, Some(PR))? {
            let on_the_list = Pr::parse(&kept.state) == Some(Pr::Merged)
                && self.now - clock::parse(&kept.since).unwrap_or(0) <= keep
                && keep::note_get(self.conn, MERGED_GONE, &kept.key)?.is_none()
                && keep::note_get(self.conn, BRANCH_DELETED, &kept.key)?.is_none();
            if on_the_list {
                let picture = self.picture(&kept.key)?;
                if picture.branch_there && !picture.fork {
                    keys.push(kept.key);
                }
            }
        }
        Ok(keys)
    }

    /// Fold every row under a watched repo's long name into the short-name row.
    pub fn fold_old_rows(&mut self, repos: &[Repo]) -> Result<(), Failure> {
        let kept = door::list(self.conn, self.reg, Some(PR))?;
        for repo in repos {
            for prefix in old_prefixes(repo) {
                for row in &kept {
                    let old = row.key.strip_prefix(&prefix);
                    if let Some(number) = old.and_then(|number| number.parse().ok()) {
                        let new = PrKey::new(&repo.name, number).to_string();
                        fold(self.conn, &row.key, &new)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// Take out of each picture the approving notes settled with "not changed", and their count: the approval asks
    /// nothing more, so the note is no open comment and Merge does not wait for it.
    pub fn mute_settled(&self, pictures: &mut [Picture]) {
        let conn = &*self.conn;
        for picture in pictures {
            let key = picture.key.clone();
            let settled = |id: &str| {
                keep::note_get(conn, "said", &format!("{key}/{id}"))
                    .ok()
                    .flatten()
                    .is_some_and(|word| word.starts_with(UNCHANGED))
            };
            let (muted, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut picture.threads)
                .into_iter()
                .partition(|thread| thread.approved && settled(&thread.id));
            picture.threads = kept;
            let counted =
                u32::try_from(muted.iter().filter(|thread| !thread.answered).count()).unwrap_or(0);
            picture.teammate_comments = picture.teammate_comments.saturating_sub(counted);
        }
    }
}

#[cfg(test)]
mod tests {
    use prw_core::door::Call;
    use prw_core::store;

    use super::*;

    const KEY: &str = "acme-orders#171";
    const BEGAN: i64 = 1_000_000;
    const MINUTE: i64 = 60;

    /// The PR In review since `BEGAN` (its limit is 10 minutes), the awake clock at 25 minutes later, and `asleep`
    /// minutes of them uncounted. Whether `park_if_overdue` parked it.
    fn parked_with(asleep: i64, name: &str) -> bool {
        parked_after(asleep, None, name)
    }

    /// The same, the owner's last beat noted `beat` minutes after `BEGAN` (none: no session beats).
    fn parked_after(asleep: i64, beat: Option<i64>, name: &str) -> bool {
        let path = std::env::temp_dir().join(format!("prw-engine-{}-{name}", std::process::id()));
        let mut conn = store::open(&path.join("pr-watch.db")).unwrap();
        let mut reg = Registry::default();
        crate::register(&mut reg);
        for (event, by) in [("seen_draft", "check"), ("new_head", "app")] {
            let call = Call {
                tbl: PR,
                key: KEY,
                event,
                by,
                version: None,
                why: Some(event),
                job_kind: None,
            };
            call.send(&mut conn, &reg, BEGAN).unwrap();
        }
        if asleep > 0 {
            uncounted::paused(true, BEGAN + MINUTE);
            uncounted::paused(false, BEGAN + MINUTE + asleep * MINUTE);
        }
        if let Some(beat) = beat {
            keep::note_put(
                &mut conn,
                OWNER_BEAT,
                KEY,
                &(BEGAN + beat * MINUTE).to_string(),
            )
            .unwrap();
        }
        let state_dir = StateDir::new(&path);
        let mut ctx = Ctx {
            conn: &mut conn,
            state_dir: &state_dir,
            reg: &reg,
            now: BEGAN + 25 * MINUTE,
            auto_fix: false,
            auto_push: false,
            auto_merge: false,
        };
        let parked = ctx.park_if_overdue(KEY).unwrap();
        drop(std::fs::remove_dir_all(path));
        parked
    }

    #[test]
    fn twenty_minutes_uncounted_does_not_park() {
        assert!(!parked_with(20, "slept"));
    }

    #[test]
    fn five_minutes_uncounted_parks() {
        assert!(parked_with(5, "short"));
    }

    #[test]
    fn in_review_with_a_beating_owner_never_parks() {
        assert!(!parked_after(0, Some(24), "beats"), "a beat a minute ago");
        assert!(
            !parked_after(0, Some(16), "beats-ten"),
            "a beat nine minutes ago"
        );
    }

    #[test]
    fn silent_10_awake_minutes_parks() {
        assert!(
            parked_after(0, Some(14), "silent"),
            "the last beat 11 minutes ago"
        );
        assert!(parked_after(0, None, "no-owner"), "no beat at all");
    }
}
