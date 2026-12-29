use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::{refused, Failure};
use prw_types::optid::OptionId;
use prw_types::prkey::PrKey;
use prw_types::{CommitSha, TicketKey};
use serde::{Deserialize, Serialize};

use crate::cutread::CutHold;
use crate::engine::{Ctx, APP_DRAFT, PR, REBASED_SAME};
use crate::fact::Fact;
use crate::latercommits::LaterCommits;
use crate::missing::Missing;
use crate::mustupdate::MustUpdate;
use crate::outcome::Outcome;
use crate::pr::Pr;
use crate::readers::Readers;
use crate::replaced::Replaced;

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Checks {
    pub failing: u32,
    pub rows: Vec<FailedCheck>,
    pub pending: u32,
    pub running: Vec<String>,
    pub optional: Vec<FailedCheck>,
    pub passed: u32,
    pub total: u32,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct FailedCheck {
    pub name: String,
    pub url: String,
    pub at: String,
}

impl FailedCheck {
    pub fn run(&self) -> Option<&str> {
        let (_, rest) = self.url.split_once("/actions/runs/")?;
        let id = rest.split('/').next()?;
        (!id.is_empty() && id.bytes().all(|b| b.is_ascii_digit())).then_some(id)
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Review {
    pub by: String,
    pub state: String,
    #[serde(default, with = "OptionId")]
    pub head: Option<CommitSha>,
    pub mine: bool,
    pub by_a_person: bool,
    pub url: String,
    pub at: String,
    pub lock: Option<crate::lockline::Lock>,
}

impl Review {
    pub fn is_verdict(&self) -> bool {
        Self::is_verdict_state(&self.state)
    }

    pub fn is_verdict_state(state: &str) -> bool {
        matches!(state, "APPROVED" | "CHANGES_REQUESTED" | "DISMISSED")
    }

    pub fn is_given(&self) -> bool {
        matches!(
            self.state.as_str(),
            "APPROVED" | "CHANGES_REQUESTED" | "COMMENTED"
        )
    }

    pub fn standing(reviews: &[Self]) -> Vec<&Self> {
        Self::standing_by(reviews, Self::is_verdict, |review| review.by.as_str())
    }

    pub fn standing_by<T>(
        reviews: &[T],
        is_verdict: impl Fn(&T) -> bool,
        by: impl Fn(&T) -> &str,
    ) -> Vec<&T> {
        let mut last: Vec<&T> = Vec::new();
        for review in reviews.iter().filter(|review| is_verdict(review)) {
            let reviewer = by(review);
            last.retain(|kept| !by(kept).eq_ignore_ascii_case(reviewer));
            last.push(review);
        }
        last
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TeammateLock {
    pub by: String,
    pub stopped: bool,
}

impl TeammateLock {
    pub fn in_reviews(reviews: &[Review]) -> Vec<Self> {
        Self::in_standing(&Review::standing(reviews))
    }

    pub fn in_standing(standing: &[&Review]) -> Vec<Self> {
        standing
            .iter()
            .copied()
            .filter(|r| !r.mine && r.state == "CHANGES_REQUESTED")
            .filter_map(|r| match r.lock.as_ref()?.heading {
                crate::lockline::Heading::Running => Some(Self {
                    by: r.by.clone(),
                    stopped: false,
                }),
                crate::lockline::Heading::Stopped | crate::lockline::Heading::Finished => {
                    Some(Self {
                        by: r.by.clone(),
                        stopped: true,
                    })
                }
            })
            .collect()
    }

    pub fn short(&self) -> String {
        if self.stopped {
            format!("{}'s review stopped", self.by)
        } else {
            format!("{} is reviewing", self.by)
        }
    }

    pub fn wait_text(&self) -> String {
        if self.stopped {
            format!(
                "{}'s review stopped · blocks merge until finished or dismissed",
                self.by
            )
        } else {
            format!("{} is reviewing", self.by)
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct AskEvent {
    pub login: String,
    pub at: String,
    pub removed: bool,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Said {
    pub by: String,
    pub at: String,
    pub kind: String,
    pub url: String,
}

impl Said {
    pub const REPLY: &'static str = "reply";

    pub fn is_reply(&self) -> bool {
        self.kind == Self::REPLY
    }

    pub fn number_in(url: &str) -> Option<u64> {
        url.rsplit(|c: char| !c.is_ascii_digit())
            .next()?
            .parse()
            .ok()
    }

    fn read_in(&self, pass: &Mark) -> bool {
        Self::number_in(&self.url).is_some_and(|number| pass.read.contains(&number))
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Resolved {
    pub id: String,
    pub by: String,
    pub text: String,
    pub url: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Mark {
    #[serde(default, with = "OptionId")]
    pub head: Option<CommitSha>,
    pub at: String,
    pub resolved: Vec<String>,
    pub others: bool,
    pub read: Vec<u64>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Told {
    pub since: Mark,
    pub said: Vec<Said>,
    pub resolved: Vec<Resolved>,
}

impl Told {
    pub fn names(&self) -> Vec<String> {
        let mut who: Vec<String> = self
            .said
            .iter()
            .map(|said| said.by.clone())
            .chain(self.resolved.iter().map(|one| one.by.clone()))
            .collect();
        who.sort();
        who.dedup();
        who
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct StaleMain {
    pub state: String,
    pub text: String,
    pub at: String,
}

impl StaleMain {
    pub fn red(&self) -> bool {
        self.state == "red"
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Say {
    pub by: String,
    pub name: String,
    pub mine: bool,
    pub text: String,
    pub at: String,
    pub url: String,
    pub id: u64,
}

impl Say {
    pub fn who(&self) -> &str {
        if self.name.is_empty() {
            &self.by
        } else {
            &self.name
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct ThreadFlags {
    pub outdated: bool,
    pub approved: bool,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Thread {
    pub id: String,
    pub by: String,
    pub name: String,
    pub path: String,
    pub line: u32,
    #[serde(flatten)]
    pub flags: ThreadFlags,
    pub body: String,
    pub url: String,
    pub at: String,
    pub answered: bool,
    pub kind: String,
    pub closed: bool,
    pub author_association: String,
    pub bot: bool,
    #[serde(skip)]
    pub marked: String,
    #[serde(skip)]
    pub unread: String,
    pub comments: Vec<Say>,
}

impl Thread {
    pub const READ: &'static str = "read";
    pub const SAID_FOR: &'static str = "saidfor";
    pub const UNCHANGED: &'static str = "not changed";
    const CLOSING: [&'static str; 2] = ["done", "not relevant"];

    pub fn open(&self) -> bool {
        !self.answered && !self.closed
    }

    pub fn is_collaborator(association: &str) -> bool {
        ["OWNER", "MEMBER", "COLLABORATOR"].contains(&association)
    }

    pub fn is_authorized_collaborator(&self) -> bool {
        !self.bot && !self.by.is_empty() && Self::is_collaborator(&self.author_association)
    }

    pub fn newest(&self) -> u64 {
        self.comments
            .iter()
            .filter(|say| !say.mine)
            .map(|say| say.id)
            .max()
            .unwrap_or(0)
    }

    pub fn mark(&self) -> String {
        match self.newest() {
            0 => self.id.clone(),
            newest => format!("{}@{newest}", self.id),
        }
    }

    pub fn named(&self, id: &str) -> bool {
        let number = id.strip_prefix('c').unwrap_or(id);
        self.id == id
            || number
                .parse::<u64>()
                .is_ok_and(|n| n != 0 && self.comments.iter().any(|say| say.id == n))
    }

    fn noted(conn: &Db, kind: &str, key: &str) -> bool {
        keep::Keep::on(conn)
            .note_get(kind, key)
            .is_ok_and(|kept| kept.is_some())
    }

    pub fn is_read(&self, conn: &Db, key: &str) -> bool {
        self.newest() == 0 || Self::noted(conn, Self::READ, &format!("{key}/{}", self.mark()))
    }

    pub fn said_holds(&self, conn: &Db, key: &str) -> bool {
        let note = format!("{key}/{}", self.id);
        if !Self::noted(conn, "said", &note) {
            return false;
        }
        match keep::Keep::on(conn).note_get(Self::SAID_FOR, &note) {
            Ok(Some(mark)) => mark == self.mark(),
            Ok(None) => self.mark() == self.id,
            Err(_) => false,
        }
    }

    pub fn keep_said_for(&self, conn: &mut Db, key: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(Self::SAID_FOR, &format!("{key}/{}", self.id), &self.mark())
    }

    pub fn unread(&self) -> String {
        let newest = self.newest();
        let last = self.comments.iter().find(|say| say.id == newest);
        format!(
            "{} commented at {} and you have not read it: run `ticket-workflow open`, then `ticket-workflow ack` for {}",
            last.map_or("a teammate", Say::who),
            last.map_or("", |say| say.at.as_str()),
            self.id
        )
    }

    fn answered_no(&self, conn: &Db, key: &str) -> bool {
        keep::Keep::on(conn)
            .note_get("said", &format!("{key}/{}", self.id))
            .ok()
            .flatten()
            .is_some_and(|word| word.starts_with(Self::UNCHANGED))
            && self.said_holds(conn, key)
            && keep::Replies::on(conn)
                .last(key, &self.id)
                .is_ok_and(|reply| match reply {
                    Some(last) => last.state == keep::Say::Posted,
                    None => self.kind == "review",
                })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Drafter {
    #[default]
    You,
    App,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct PrFlags {
    pub review_requested: bool,
    pub draft: bool,
    pub unsure: bool,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct TeamAsk {
    pub team_requested: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unread: bool,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct BranchState {
    pub fork: bool,
    pub branch_there: bool,
    #[serde(default, with = "OptionId")]
    pub branch_tip: Option<CommitSha>,
    #[serde(flatten)]
    pub later: LaterCommits,
}

impl BranchState {
    pub fn stands_at(&self, tip: Option<&CommitSha>) -> bool {
        self.branch_there == tip.is_some() && self.branch_tip.as_ref() == tip
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct MainDiff {
    pub behind_main: bool,
    pub conflicts: bool,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct MergeFacts {
    pub review_decision: String,
    pub head_at: i64,
    pub not_compared: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PassFlags {
    pub active: bool,
    pub coming: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StagedFlags {
    pub fixes: bool,
    pub unread: bool,
    pub hold_push: bool,
}

impl StagedFlags {
    pub fn held(global_push: bool, own_switch: bool) -> bool {
        !(global_push && own_switch)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TalkFlags {
    pub change_asked: bool,
    pub debate_unread: bool,
    pub owner_gone: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CheckFlags {
    pub called: bool,
    pub rerun_due: bool,
    pub main_red: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MergeFlags {
    pub retry: bool,
    pub hold: bool,
    pub rebase_lifts: bool,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Picture {
    pub key: String,
    pub author: String,
    pub mine: bool,
    pub size: u32,
    #[serde(flatten)]
    pub flags: PrFlags,
    #[serde(flatten)]
    pub team_ask: TeamAsk,
    pub merged: bool,
    pub closed: bool,
    #[serde(default, with = "OptionId")]
    pub head: Option<CommitSha>,
    pub base: String,
    pub main: String,
    pub title: String,
    pub created_at: String,
    pub updated_at: String,
    pub description: String,
    pub branch: String,
    pub merged_by: String,
    #[serde(default, with = "OptionId")]
    pub merge_commit: Option<CommitSha>,
    pub merged_at: String,
    #[serde(flatten)]
    pub branch_state: BranchState,
    #[serde(flatten)]
    pub main_diff: MainDiff,
    pub checks: Checks,
    pub reviews: Vec<Review>,
    pub findings: u32,
    pub unanswered: u32,
    pub teammate_comments: u32,
    pub threads: Vec<Thread>,
    pub resolved_threads: Vec<Thread>,
    pub my_resolved: u32,
    pub approvals: u32,
    pub requested: Vec<String>,
    pub asks: Vec<AskEvent>,
    pub waits: Vec<String>,
    #[serde(default, with = "OptionId")]
    pub ticket: Option<TicketKey>,
    pub commits: u32,
    pub said: Vec<Said>,
    pub resolved: Vec<Resolved>,
    pub others_resolved: Vec<Resolved>,
    pub kept_comments: Vec<(String, String)>,
    pub hide_refused: Vec<String>,
    pub changes_url: String,
    pub stale_main: Option<StaleMain>,
    pub merge_state: String,
    #[serde(flatten)]
    pub merge_facts: MergeFacts,
    pub missing_checks: Vec<String>,
    pub behind_by: u32,
    #[serde(default, with = "OptionId")]
    pub forked: Option<CommitSha>,
    #[serde(default, with = "OptionId")]
    pub tip: Option<CommitSha>,
    #[serde(default)]
    pub compared: Option<crate::compare::KeptCompare>,
    pub base_pr: prw_types::PrNumber,
    #[serde(skip)]
    pub handed: u32,
    #[serde(skip)]
    pub debating: u32,
    #[serde(skip)]
    pub talk: TalkFlags,
    #[serde(skip)]
    pub staged: StagedFlags,
    #[serde(skip)]
    pub check_flags: CheckFlags,
    #[serde(skip)]
    pub last_fact: Option<Fact>,
    #[serde(skip)]
    pub called_for: Option<Fact>,
    #[serde(skip)]
    pub gate_resume: Option<Pr>,
    #[serde(skip)]
    pub merge_flags: MergeFlags,
    #[serde(skip)]
    pub held: Option<String>,
    #[serde(skip)]
    pub cut_hold: CutHold,
    #[serde(skip)]
    pub same_heads: String,
    #[serde(skip)]
    pub first_check_until: Option<i64>,
    #[serde(skip)]
    pub reviewed_now: Option<bool>,
    #[serde(skip)]
    pub private_head: Option<CommitSha>,
    #[serde(skip)]
    pub pass: PassFlags,
    #[serde(skip)]
    pub ended_head: Option<CommitSha>,
    #[serde(skip)]
    pub drafter: Drafter,
    #[serde(skip)]
    pub marked: Mark,
}

impl Picture {
    #[cfg(feature = "mocks")]
    pub fn approved_at(head: &str) -> Picture {
        let head: Option<CommitSha> = head.parse().ok();
        Picture {
            head: head.clone(),
            base: "main".into(),
            main: "main".into(),
            approvals: 1,
            reviews: vec![
                Review {
                    mine: true,
                    head: head.clone(),
                    ..Review::default()
                },
                Review {
                    by: "ann".into(),
                    state: "APPROVED".into(),
                    head,
                    by_a_person: true,
                    ..Review::default()
                },
            ],
            merge_facts: MergeFacts {
                review_decision: "APPROVED".into(),
                ..MergeFacts::default()
            },
            ..Picture::default()
        }
    }

    pub fn head_str(&self) -> &str {
        self.head.as_ref().map_or("", CommitSha::as_str)
    }

    pub fn take_merge(&mut self, mergeable: &str, merge_state: &str) {
        self.flags.unsure = !matches!(mergeable, "MERGEABLE" | "CONFLICTING");
        self.main_diff.behind_main = merge_state == "BEHIND";
        self.main_diff.conflicts = mergeable == "CONFLICTING";
        self.merge_state = merge_state.to_string();
    }

    pub fn reviewers_changed(
        ctx: &mut Ctx,
        key: &str,
        added: &[String],
        removed: &[String],
    ) -> Result<(), Failure> {
        Self::rewrite(ctx, key, |ctx, picture| {
            let at = prw_types::clock::stamp(ctx.now);
            for (logins, removed) in [(added, false), (removed, true)] {
                for login in logins {
                    let listed = picture
                        .requested
                        .iter()
                        .any(|one| one.eq_ignore_ascii_case(login));
                    if listed != removed {
                        continue;
                    }
                    picture
                        .requested
                        .retain(|one| !one.eq_ignore_ascii_case(login));
                    if !removed {
                        picture.requested.push(login.clone());
                    }
                    picture.asks.push(AskEvent {
                        login: login.clone(),
                        at: at.clone(),
                        removed,
                    });
                }
            }
            Ok(true)
        })
    }

    pub fn stale_main_red(&self) -> bool {
        self.stale_main.as_ref().is_some_and(StaleMain::red)
    }

    pub fn must_update(&self) -> Option<MustUpdate> {
        MustUpdate::of(&self.main_diff, self.stale_main.as_ref())
    }

    pub fn fix_staged(conn: &Db, key: &str) -> Result<bool, Failure> {
        Ok(keep::Keep::on(conn).items_in(key, "staged")? > 0
            || keep::Keep::on(conn).staged(key)?.is_some())
    }

    pub fn read_app_draft(&mut self, conn: &Db) {
        let kept = keep::Keep::on(conn)
            .note_get(APP_DRAFT, &self.key)
            .ok()
            .flatten();
        self.drafter = if kept.is_some() {
            Drafter::App
        } else {
            Drafter::You
        };
    }

    pub fn same_heads_of(conn: &Db, key: &str, head: &str) -> Result<String, Failure> {
        Ok(keep::Keep::on(conn)
            .note_get(REBASED_SAME, &format!("{key}/{head}"))?
            .unwrap_or_default())
    }

    pub fn by_app(&self) -> bool {
        self.drafter == Drafter::App
    }

    pub fn your_draft(&self) -> bool {
        self.flags.draft && !self.by_app()
    }

    pub fn settle_closed(&mut self, conn: &Db) {
        let key = self.key.clone();
        let mut open = i64::from(self.teammate_comments);
        for thread in &mut self.threads {
            thread.marked = keep::Keep::on(conn)
                .note_get("mark", &format!("{key}/{}", thread.id))
                .ok()
                .flatten()
                .unwrap_or_default();
            if thread.answered {
                continue;
            }
            let closed =
                Thread::CLOSING.contains(&thread.marked.as_str()) || thread.answered_no(conn, &key);
            open += i64::from(thread.closed) - i64::from(closed);
            thread.closed = closed;
        }
        self.teammate_comments = u32::try_from(open.max(0)).unwrap_or(0);
        Readers::settle(self, conn);
    }

    pub fn readers(&self) -> Vec<&str> {
        let mut found: Vec<&str> = Vec::new();
        for login in self.threads.iter().map(|thread| thread.unread.as_str()) {
            if !login.is_empty() && !found.iter().any(|one| one.eq_ignore_ascii_case(login)) {
                found.push(login);
            }
        }
        found
    }

    pub fn kept(conn: &prw_store::store::Db, key: &str) -> Option<Picture> {
        Self::kept_on(conn, &crate::pictureshelf::PictureShelf::new(), key)
    }

    pub fn kept_on(
        conn: &impl prw_store::store::AsRx,
        shelf: &crate::pictureshelf::PictureShelf,
        key: &str,
    ) -> Option<Picture> {
        shelf.kept(conn, key).map(|picture| (*picture).clone())
    }

    fn rewrite(
        ctx: &mut Ctx,
        key: &str,
        change: impl FnOnce(&mut Ctx, &mut Picture) -> Result<bool, Failure>,
    ) -> Result<(), Failure> {
        let Some(facts) = keep::Keep::on(ctx.conn).picture(PR, key)? else {
            return Ok(());
        };
        let Ok(mut picture) = serde_json::from_str::<Picture>(&facts) else {
            return Ok(());
        };
        if !change(ctx, &mut picture)? {
            return Ok(());
        }
        let at = keep::Keep::on(ctx.conn)
            .picture_at(PR, key)?
            .unwrap_or(ctx.now);
        let kept = serde_json::to_string(&picture).unwrap_or(facts);
        keep::Keep::on(ctx.conn).put_picture(PR, key, at, &kept)?;
        ctx.pictures.replace(key, picture);
        Ok(())
    }

    pub fn moved(ctx: &mut Ctx, key: &str, head: &CommitSha, level: bool) -> Result<(), Failure> {
        Self::rewrite(ctx, key, |ctx, picture| {
            if picture.head.as_ref() != Some(head) {
                Replaced::of(key).keep(ctx, picture.head_str())?;
                picture.merge_facts.head_at = ctx.now;
            }
            picture.head = Some(head.clone());
            picture.unread_head();
            if level {
                picture.main_diff.behind_main = false;
                picture.main_diff.conflicts = false;
                picture.behind_by = 0;
                picture.merge_state.clear();
            }
            Ok(true)
        })
    }

    pub fn end_app_draft(conn: &Db, key: &str, ready: bool) -> Result<(), Failure> {
        let kept = keep::Keep::on(conn);
        if kept.note_get(APP_DRAFT, key)?.is_some() {
            kept.note_del(APP_DRAFT, key)?;
            if ready {
                crate::engine::AppReady::set(conn, key)?;
            }
        }
        Ok(())
    }

    pub fn clear_draft(ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        Self::end_app_draft(ctx.conn, key, true)?;
        Self::rewrite(ctx, key, |_, picture| {
            Ok(std::mem::take(&mut picture.flags.draft))
        })
    }

    pub fn merged(ctx: &mut Ctx, key: &str, merged_by: &str) -> Result<(), Failure> {
        Self::end_app_draft(ctx.conn, key, false)?;
        keep::Keep::on(ctx.conn).note_del(crate::read::PR_SIGN, key)?;
        Self::rewrite(ctx, key, |ctx, picture| {
            picture.merged = true;
            picture.merged_at = prw_types::clock::stamp(ctx.now);
            if picture.merged_by.is_empty() && !merged_by.is_empty() {
                picture.merged_by = merged_by.into();
            }
            Ok(true)
        })
    }

    pub fn set_base(ctx: &mut Ctx, key: &str, base: &str) -> Result<(), Failure> {
        Self::rewrite(ctx, key, |_, picture| {
            let changed = picture.base != base;
            picture.base = base.into();
            Ok(changed)
        })
    }

    pub fn comments_down(ctx: &mut Ctx, key: &str, ids: &[String]) -> Result<(), Failure> {
        Self::rewrite(ctx, key, |_, picture| {
            let before = picture.kept_comments.len();
            picture.kept_comments.retain(|(id, _)| !ids.contains(id));
            Ok(picture.kept_comments.len() < before)
        })
    }

    pub fn thread_resolved(ctx: &mut Ctx, thread: &str) -> Result<(), Failure> {
        for key in keep::Keep::on(ctx.conn).picture_keys(PR)? {
            Self::rewrite(ctx, &key, |_, picture| Ok(picture.resolve(thread)))?;
        }
        Ok(())
    }

    fn resolve(&mut self, thread: &str) -> bool {
        let Some(at) = self.threads.iter().position(|one| one.id == thread) else {
            return false;
        };
        let resolved = self.threads.remove(at);
        if resolved.open() {
            self.teammate_comments = self.teammate_comments.saturating_sub(1);
        }
        self.resolved_threads.push(resolved);
        true
    }

    pub fn opened(
        conn: &mut Db,
        key: &str,
        ticket: &TicketKey,
        now: i64,
        drafted: bool,
    ) -> Result<(), Failure> {
        let unseen = keep::Keep::on(conn).picture(PR, key)?.is_none();
        if drafted || unseen {
            keep::Keep::on(conn).note_put(APP_DRAFT, key, "1")?;
        }
        if !unseen {
            return Ok(());
        }
        let picture = Picture {
            key: key.into(),
            mine: true,
            ticket: Some(ticket.clone()),
            flags: PrFlags {
                draft: true,
                ..PrFlags::default()
            },
            ..Picture::default()
        };
        let kept = serde_json::to_string(&picture).map_err(|why| refused(why.to_string()))?;
        keep::Keep::on(conn).put_picture(PR, key, now, &kept)?;
        Ok(())
    }

    pub fn label(&self, thread_id: &str) -> String {
        let at = self
            .threads
            .iter()
            .position(|thread| thread.id == thread_id);
        format!("c{}", at.map_or(0, |n| n + 1))
    }

    pub fn reviewed(&self) -> bool {
        self.reviewed_now.unwrap_or_else(|| {
            (self
                .reviews
                .iter()
                .any(|review| review.mine && review.lock.is_none() && review.head == self.head)
                || (self.head.is_some()
                    && (self.private_head == self.head || self.ended_head == self.head)))
                && self.news().is_empty()
        })
    }

    pub fn since(&self) -> Mark {
        if !self.marked.at.is_empty() {
            return self.marked.clone();
        }
        Mark {
            head: self.head.clone(),
            at: self
                .reviews
                .iter()
                .filter(|review| review.mine && review.lock.is_none() && review.head == self.head)
                .map(|review| review.at.as_str())
                .max()
                .unwrap_or("")
                .to_string(),
            resolved: Vec::new(),
            others: false,
            read: Vec::new(),
        }
    }

    pub fn counted_from(&self, kept: Mark) -> Mark {
        if kept.at.is_empty() {
            self.since()
        } else {
            kept
        }
    }

    pub fn told_since(&self, since: &Mark) -> Told {
        let mut told = Told {
            since: since.clone(),
            ..Told::default()
        };
        if self.mine || since.at.is_empty() {
            return told;
        }
        told.said = self
            .said
            .iter()
            .filter(|said| said.at > since.at && !said.read_in(since))
            .cloned()
            .collect();
        told.said.sort_by(|a, b| a.at.cmp(&b.at));
        told.resolved = self
            .resolved
            .iter()
            .chain(self.others_resolved.iter().filter(|_| since.others))
            .filter(|one| !since.resolved.contains(&one.id))
            .cloned()
            .collect();
        told
    }

    pub fn told(&self) -> Told {
        self.told_since(&self.since())
    }

    pub fn news(&self) -> Vec<String> {
        self.told().names()
    }

    pub fn approved_by(&self, login: &str) -> bool {
        self.reviews
            .iter()
            .rfind(|review| review.by.eq_ignore_ascii_case(login) && review.is_verdict())
            .is_some_and(|review| review.state == "APPROVED" && review.head == self.head)
    }

    pub fn my_last_review(&self) -> Option<&Review> {
        self.reviews
            .iter()
            .rfind(|review| review.mine && review.lock.is_none())
    }

    pub fn my_verdict(&self) -> Option<&Review> {
        self.reviews
            .iter()
            .rfind(|review| review.mine && review.is_verdict())
    }

    pub fn approved_by_me(&self) -> bool {
        self.my_verdict()
            .is_some_and(|review| review.state == "APPROVED" && review.head == self.head)
    }

    pub fn asks_changes_by_me(&self) -> bool {
        self.my_verdict()
            .is_some_and(|review| review.state == "CHANGES_REQUESTED" && review.lock.is_none())
    }

    pub fn teammate_locks(&self) -> Vec<TeammateLock> {
        TeammateLock::in_reviews(&self.reviews)
    }

    pub fn into_main(&self) -> bool {
        !self.main.is_empty() && self.base == self.main
    }

    pub fn stands(&self, head: &str) -> bool {
        head == self.head_str() || self.same_heads.split_whitespace().any(|same| same == head)
    }

    pub fn approved(&self) -> bool {
        if self.mine {
            Missing::approval(self).is_none()
        } else {
            self.approvals > 0
        }
    }

    pub fn below(&self, conn: &prw_store::store::Db) -> Result<Option<Picture>, Failure> {
        Ok(keep::Keep::on(conn)
            .picture_keys(PR)?
            .into_iter()
            .filter(|key| PrKey::same_repo(&self.key, key))
            .filter_map(|key| Self::kept(conn, &key))
            .find(|other| other.is_below(self)))
    }

    pub fn is_below(&self, above: &Picture) -> bool {
        !above.into_main()
            && !self.branch.is_empty()
            && self.branch == above.base
            && self.key != above.key
            && PrKey::same_repo(&self.key, &above.key)
            && !(self.merged || self.closed || self.branch_state.fork)
    }

    pub fn checks_pending(&self) -> bool {
        self.checks.pending > 0 || !self.missing_checks.is_empty()
    }

    pub fn ready_to_merge(&self) -> bool {
        Missing::of(self).is_empty()
    }

    pub fn needs_fix(&self) -> bool {
        self.pick() == Pr::Fixing
    }

    pub fn sure(&self) -> bool {
        !self.flags.unsure || self.merged || self.closed || !self.mine || self.staged.fixes
    }

    pub fn pick(&self) -> Pr {
        Fact::known(self).state()
    }

    fn unread_head(&mut self) {
        self.checks = Checks::default();
        self.approvals = 0;
        self.merge_facts.review_decision.clear();
        self.stale_main = None;
        self.missing_checks.clear();
    }

    pub(crate) fn after(&self, done: Outcome) -> Picture {
        let mut p = self.clone();
        if done.moves_head() {
            p.unread_head();
        }
        match done {
            Outcome::ReviewFindings => {
                p.findings = p.findings.max(1);
                p.reviewed_now = Some(true);
            }
            Outcome::ReviewNothing => p.reviewed_now = Some(true),
            Outcome::FixStaged | Outcome::CheckFixStaged | Outcome::BuildStaged => {
                p.staged.fixes = true;
            }
            Outcome::Pushed => {
                p.staged.fixes = false;
                if p.head.is_none() || p.private_head != p.head {
                    p.findings = 0;
                    p.teammate_comments = 0;
                    p.handed = 0;
                    p.reviewed_now = Some(false);
                } else {
                    p.reviewed_now = None;
                }
            }
            Outcome::LeaseLost => {
                p.staged.fixes = false;
                p.reviewed_now = Some(false);
            }
            Outcome::RebaseLeaseLost | Outcome::ConflictLeaseLost => p.reviewed_now = Some(false),
            Outcome::Rebased => {
                p.main_diff.conflicts = false;
                p.main_diff.behind_main = false;
                p.behind_by = 0;
                p.reviewed_now = None;
            }
            Outcome::Solved => {
                p.main_diff.conflicts = false;
                p.main_diff.behind_main = false;
                p.behind_by = 0;
                p.reviewed_now = Some(false);
            }
            Outcome::PushRefused
            | Outcome::FixNothing
            | Outcome::FixYourCall
            | Outcome::RebaseConflict
            | Outcome::RebaseYourCall
            | Outcome::ConflictYourCall
            | Outcome::CheckTold
            | Outcome::Merged
            | Outcome::MergeRefused
            | Outcome::BuildYourCall => {}
        }
        p
    }
}

#[cfg(test)]
#[path = "tests/picture.rs"]
pub(crate) mod tests;
