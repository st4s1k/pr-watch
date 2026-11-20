//! Short passes on other people's PRs (`bin/shortpasses/` is the reference): a short session that does one job and posts
//! no review: no claim, no lock, no verdict. Two kinds today, each a row of `KINDS`: the conflict pass suggests how to
//! resolve a conflict with main, the failing-check pass looks into the failing required checks at the PR's head. A
//! kind is due when the PR's picture says so; it is queued by `Kind::look`, waits after the full reviews, counts toward
//! the day's limit when it starts and ends without marking a head read. What a kind leaves on GitHub is one comment on
//! the PR, and the one it left before gone (`replace`); nothing is posted unless gh posts as you.

use prw_core::door;
use prw_core::github::Github;
use prw_core::keep;
use prw_core::log;
use prw_core::pass::PassEvent;
use prw_core::prkey::PrKey;
use prw_core::session;
use prw_core::settings::Repo;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::Who;
use prw_core::wire::{refused, Failure};
use prw_pr::engine::{Ctx, PASS, PASS_SHORT};
use prw_pr::picture::Picture;
use serde::{Deserialize, Serialize};

use crate::act::Act;
use crate::hung::Hung;
use crate::level::Level;
use crate::pass::ReviewPass;
use crate::queue::Entry;
use crate::rules::Rules;
use crate::view::View;
use prw_pr::request::PullRequest;

/// The note of what a kind was last queued for (key: `<kind key>/<PR>`).
const DONE: &str = "short-done";
/// The note of the comment a kind left on a PR (key: `<kind key>/<PR>`).
pub(crate) const COMMENT: &str = "short-comment";

/// The comment a kind left, and the run that left it.
#[derive(Deserialize, Serialize)]
pub(crate) struct Left {
    pub id: String,
    run: i64,
}

impl Left {
    /// A bare id (before runs were named) is a comment of run 0.
    pub(crate) fn read(raw: &str) -> Left {
        serde_json::from_str(raw).unwrap_or_else(|_| Left {
            id: raw.into(),
            run: 0,
        })
    }

    /// The comment is this run's: a run is named by its pass row's time, and 0 names none.
    fn is_of(&self, run: i64) -> bool {
        run != 0 && self.run == run
    }

    fn text(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

pub struct Kind {
    pub key: &'static str,
    /// How the logs and the first words name it.
    pub noun: &'static str,
    /// The kind its session shows in the sessions' list (a worker of the PR, like a fix of that kind).
    pub session: session::Kind,
    /// The switch of the PR's rules that turns it on.
    pub on: fn(&Level) -> bool,
    /// What makes it due for the PR now, as text: the same text while nothing changed, another when something did.
    pub due: fn(&Picture) -> Option<String>,
    /// The first words of its session: the repo's name and the PR's number.
    pub words: fn(&str, &str) -> String,
    /// The hidden line its comment carries (`shortclear` finds a comment from before the note by it).
    pub marker: &'static str,
    /// Whether what it was about is gone from the PR (the conflict, the failing checks): its comment is then out of date.
    pub gone: fn(&Picture) -> bool,
    /// The one line an out-of-date comment is edited to when GitHub refuses its deletion, for the head.
    pub out_of_date: fn(&str) -> String,
}

const CONFLICT: Kind = Kind {
    key: "conflict",
    noun: "conflict pass",
    session: session::Kind::Conflict,
    on: |level| level.suggest_conflicts,
    marker: "<!-- pr-watch:conflict-suggestions -->",
    gone: |picture| !picture.conflicts,
    out_of_date: |head| format!("Out of date: no conflict with main at `{head}`"),
    due: |picture| picture.conflicts.then(|| picture.head.clone()),
    words: |repo, number| {
        format!(
            "Suggest how to resolve the conflicts of PR {number} of {repo} with main: one short pass, then stop. No lock, no review, no approval: one comment on the PR. Each Bash call is one plain command with its values written in (no ;, &&, $(...)).\n\
             1. Run `prw review conflict-start {repo} {number}`: per conflicting file it prints the PR's change, main's change since the PR's base and the conflict hunks of the merge. Read more with `prw read code`, grep and git's reading commands when needed.\n\
             2. Write the file it names with the Write tool: for each conflicting file a line \"## <path>\", then one line \"PR:\" (what the PR changes there), one line \"main:\" (what main changed), then \"Suggested resolution:\" and a short code block of the resolved lines. Plain words; suggestions only, the author decides. No other text.\n\
             3. Run `prw review conflict-end {repo} {number}`: it posts the file unchanged as one PR comment. To stop early: `prw review conflict-end {repo} {number} --none`."
        )
    },
};

const CHECKS: Kind = Kind {
    key: "checks",
    noun: "failing-check pass",
    session: session::Kind::Check,
    on: |level| level.investigate_checks,
    marker: "<!-- pr-watch:failing-checks-comment -->",
    gone: |picture| {
        picture.checks.total > 0 && picture.checks.failing == 0 && picture.checks.pending == 0
    },
    out_of_date: |head| format!("Out of date: the checks pass at `{head}`"),
    due: |picture| {
        let mut names: Vec<&str> = picture
            .checks
            .rows
            .iter()
            .map(|row| row.name.as_str())
            .collect();
        names.sort_unstable();
        (!names.is_empty()).then(|| format!("{} {}", picture.head, names.join(",")))
    },
    words: |repo, number| {
        format!(
            "Look into the failing required checks of PR {number} of {repo}: one short pass, then stop. No lock, no review, no approval: one comment on the PR. Each Bash call is one plain command with its values written in (no ;, &&, $(...)).\n\
             1. Run `prw review checks-start {repo} {number}`: it names each failing required check with its run. Read the failing logs with the `its logs` command it prints (it names the repo), and the code with `prw read code`, grep and git's reading commands.\n\
             2. Write the file it names with the Write tool: for each check a line \"## <check name>\", then \"Verdict: <one sentence: is it this PR, flaky or the build's, and what to do>\", then what failed (the failing test first, in backticks), why, and the suggested fix. Plain words; suggestions only, the author decides. No other text.\n\
             3. Run `prw review checks-end {repo} {number}`: it posts the file as one PR comment. To stop early: `prw review checks-end {repo} {number} --none`."
        )
    },
};

/// The kinds, in the order a PR is looked at.
pub const KINDS: [Kind; 2] = [CONFLICT, CHECKS];

impl Kind {
    pub fn find(key: &str) -> Option<&'static Self> {
        KINDS.iter().find(|kind| kind.key == key)
    }

    /// The kind and the cause of the short pass queued or running on `key`, if there is one.
    pub fn of(conn: &Connection, key: &str) -> Option<(&'static Self, String)> {
        let note = keep::Keep::on(conn)
            .note_get(PASS_SHORT, key)
            .ok()
            .flatten()?;
        let (kind, due) = note.split_once('\t')?;
        Some((Self::find(kind)?, due.to_string()))
    }

    /// Whether a short pass of this kind is wanted on the PR of `picture`: another person's open PR that is not Not
    /// reviewed, the kind's switch on for it, Automatic review on for its repo and the PR within the size limit.
    pub fn wanted(&self, state_dir: &StateDir, rules: &Rules, picture: &Picture) -> Option<String> {
        let repo = PrKey::repo_of(&picture.key)?;
        if picture.mine || picture.draft || picture.merged || picture.closed {
            return None;
        }
        let level = Level::of(state_dir, repo, &picture.author);
        if level.level == "none" || !(self.on)(&level) || !rules.auto_on(state_dir, repo) {
            return None;
        }
        if rules.too_big(picture.size).is_some() {
            return None;
        }
        (self.due)(picture)
    }

    /// Whether this kind was queued for exactly this cause before: it does not go in line again for it.
    pub fn done(&self, conn: &Connection, key: &str, due: &str) -> bool {
        keep::Keep::on(conn)
            .note_get(DONE, &format!("{}/{key}", self.key))
            .ok()
            .flatten()
            .as_deref()
            == Some(due)
    }

    pub fn mark_done(&self, ctx: &mut Ctx, key: &str, due: &str) -> Result<(), Failure> {
        keep::Keep::on(ctx.conn).note_put(DONE, &format!("{}/{key}", self.key), due)
    }

    /// The note for `ReviewPass::queue_short`.
    pub fn note(&self, due: &str) -> String {
        format!("{}\t{due}", self.key)
    }

    /// Each check: every open PR of someone else that has no pass in line gets the first kind that is due for it, once
    /// for each cause (the conflict at this head, these failing checks at this head). The working hours and the day's
    /// limit hold a queued pass at its start (`Start::holds_for`), like any other.
    pub fn look(ctx: &mut Ctx, state_dir: &StateDir) -> Result<(), Failure> {
        let rules = Rules::read(state_dir);
        for key in PullRequest::open_keys(ctx)? {
            if !Act::reviewable(ctx, &key)
                || matches!(
                    ReviewPass::of(&key).state(ctx)?.as_deref(),
                    Some("queued" | "running" | "paused" | "ending")
                )
            {
                continue;
            }
            let picture = ctx.picture(&key)?;
            for kind in &KINDS {
                let Some(due) = kind.wanted(state_dir, &rules, &picture) else {
                    continue;
                };
                if kind.done(ctx.conn, &key, &due) {
                    continue;
                }
                ReviewPass::of(&key).queue_short(ctx, &kind.note(&due))?;
                Entry {
                    at: ctx.now,
                    lines: picture.size,
                    short: true,
                    ..Entry::default()
                }
                .put(ctx.conn, &key)?;
                kind.mark_done(ctx, &key, &due)?;
                log::action(&format!("{key}: a {} goes in line", kind.noun));
                break;
            }
        }
        Ok(())
    }

    /// Where a short session writes its file (the session's own folder).
    pub fn file_of(state_dir: &StateDir, session: &str, name: &str) -> std::path::PathBuf {
        state_dir.join("jobs").join(session).join(name)
    }

    /// The short pass of this kind runs on `key`, or why this word refuses.
    pub fn running(&self, ctx: &Ctx, key: &str) -> Result<(), Failure> {
        match Self::of(ctx.conn, key) {
            Some((found, _)) if found.key == self.key => Ok(()),
            _ => Err(refused(format!(
                "no {} runs on {key}: this word is for the session of one",
                self.noun
            ))),
        }
    }

    /// `body` is posted as a comment of the PR; the comment this kind left before is deleted after. Returns a line.
    pub fn replace(
        &self,
        ctx: &mut Ctx,
        state_dir: &StateDir,
        repo: &Repo,
        pr: &PrKey,
        body: &str,
    ) -> Result<String, Failure> {
        if !(prw_errors::Login { state_dir, repo }).confirmed() {
            return Err(refused(
                "not posted: gh does not post as you on this host".to_string(),
            ));
        }
        let key = pr.to_string();
        let at = format!("{}/{key}", self.key);
        let earlier = keep::Keep::on(ctx.conn)
            .note_get(COMMENT, &at)?
            .map(|raw| Left::read(&raw));
        // the pass row's `since` names the run: a second post of the same run makes no second comment
        let run = door::Kept::read(ctx.conn, PASS, &key)?.map_or(0, |kept| kept.since);
        if let Some(left) = earlier.as_ref().filter(|left| left.is_of(run)) {
            let said = format!("{key}: the {} is already posted ({})", self.noun, left.id);
            return Ok(format!("{said}\n"));
        }
        let github = Github::find().map_err(|why| refused(format!("not posted: {why}")))?;
        let id = github
            .pr(repo, pr.number())
            .note(body)
            .landed()
            .map_err(|why| refused(format!("not posted: {why}")))?;
        keep::Keep::on(ctx.conn).note_put(
            COMMENT,
            &at,
            &Left {
                id: id.clone(),
                run,
            }
            .text(),
        )?;
        let mut said = format!("{key}: the {} posted as one PR comment ({id})", self.noun);
        if let Some(old) = earlier {
            match github.delete_comment(repo, &old.id).landed() {
                Ok(_) => said.push_str(", the earlier one deleted"),
                Err(why) => log::action(&format!(
                    "{key}: the earlier {} comment was not deleted: {why}",
                    self.noun
                )),
            }
        }
        log::action(&said);
        Ok(format!("{said}\n"))
    }

    /// The short pass has said its end word (or nothing to post): it is over at once. Its pass is Ended (a short pass
    /// keeps no run), its worker is free, no head is marked read and its session stays as it is.
    pub fn finish(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        key: &str,
        session: &str,
    ) -> Result<(), Failure> {
        let pass = ReviewPass::of(key);
        if pass.state(ctx)?.as_deref() != Some("running") {
            return Ok(());
        }
        let head = Hung::ended_head(ctx, key)?;
        pass.advance(ctx, PassEvent::Done, Who::Session(session))?;
        pass.ended_on(ctx, &head)?;
        View::write(ctx, state_dir)
    }
}

#[cfg(test)]
#[path = "tests/short.rs"]
mod tests;
