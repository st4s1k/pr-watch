use prw_core::config::Settings;
use prw_core::log;
use prw_core::session;
use prw_pr::engine::{Ctx, PASS_SHORT};
use prw_pr::picture::Picture;
use prw_settings::prauto::PrAuto;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::{refused, Failure};
use prw_types::statedir::StateDir;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

use crate::act::Act;
use crate::level::Level;
use crate::pass::ReviewPass;
use crate::queue::Entry;
use crate::reviewrules::Rules;
use prw_pr::request::PullRequest;

const DONE: &str = "short-done";
const DONE_BEFORE: &str = "short-done-before";
pub(crate) const COMMENT: &str = "short-comment";

#[derive(Deserialize, Serialize)]
pub(crate) struct Left {
    pub id: String,
    pub(crate) run: i64,
}

impl Left {
    pub(crate) fn read(raw: &str) -> Left {
        serde_json::from_str(raw).unwrap_or_else(|_| Left {
            id: raw.into(),
            run: 0,
        })
    }

    pub(crate) fn is_of(&self, run: i64) -> bool {
        run != 0 && self.run == run
    }

    pub(crate) fn text(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

struct LookedInto {
    head: String,
    checks: BTreeSet<String>,
}

impl LookedInto {
    fn read(text: &str) -> Self {
        let (head, names) = text.split_once(' ').unwrap_or((text, ""));
        Self {
            head: head.into(),
            checks: names
                .split(',')
                .filter(|name| !name.is_empty())
                .map(String::from)
                .collect(),
        }
    }

    fn covers(&self, due: &Self) -> bool {
        self.head == due.head && self.checks.is_superset(&due.checks)
    }

    fn with(mut self, due: Self) -> Self {
        if self.head != due.head {
            return due;
        }
        self.checks.extend(due.checks);
        self
    }

    fn text(&self) -> String {
        if self.checks.is_empty() {
            return self.head.clone();
        }
        let names: Vec<&str> = self.checks.iter().map(String::as_str).collect();
        format!("{} {}", self.head, names.join(","))
    }
}

pub struct Kind {
    pub key: &'static str,
    pub noun: &'static str,
    pub session: session::Kind,
    pub on: fn(&Level) -> bool,
    pub due: fn(&Picture) -> Option<String>,
    pub words: fn(&str, &str) -> String,
    pub marker: &'static str,
    pub gone: fn(&Picture) -> bool,
    pub out_of_date: fn(&str) -> String,
}

pub(crate) const CONFLICT: Kind = Kind {
    key: "conflict",
    noun: "conflict pass",
    session: session::Kind::Conflict,
    on: |level| level.extras.suggest_conflicts,
    marker: "<!-- pr-watch:conflict-suggestions -->",
    gone: |picture| !picture.main_diff.conflicts,
    out_of_date: |head| format!("Out of date: no conflict with main at `{head}`"),
    due: |picture| {
        picture
            .main_diff
            .conflicts
            .then(|| picture.head_str().to_string())
    },
    words: |repo, number| {
        format!(
            "Suggest how to resolve the conflicts of PR {number} of {repo} with main: one short pass, then stop. No lock, no review, no approval: one comment on the PR. Write literal values in each command (no $(...) or $VAR expansion).\n\
             1. Run `pr-watch review conflict-start {repo} {number}`: per conflicting file it prints the PR's change, main's change since the PR's base and the conflict hunks of the merge. Read more with `pr-watch read code`, grep and git's reading commands when needed.\n\
             2. Write the file it names with the Write tool: for each conflicting file a line \"## <path>\", then one line \"PR:\" (what the PR changes there), one line \"main:\" (what main changed), then \"Suggested resolution:\" and a short code block of the resolved lines. Plain words; suggestions only, the author decides. No other text.\n\
             3. Run `pr-watch review conflict-end {repo} {number}`: it posts the file unchanged as one PR comment. To stop early: `pr-watch review conflict-end {repo} {number} --none`."
        )
    },
};

pub(crate) const CHECKS: Kind = Kind {
    key: "checks",
    noun: "failing-check pass",
    session: session::Kind::Check,
    on: |level| level.extras.investigate_checks,
    marker: "<!-- pr-watch:failing-checks-comment -->",
    gone: |picture| {
        picture.checks.total > 0 && picture.checks.failing == 0 && picture.checks.pending == 0
    },
    out_of_date: |head| format!("Out of date: the checks pass at `{head}`"),
    due: |picture| {
        let rows = &picture.checks.rows;
        (!rows.is_empty()).then(|| {
            LookedInto {
                head: picture.head_str().into(),
                checks: rows.iter().map(|row| row.name.clone()).collect(),
            }
            .text()
        })
    },
    words: |repo, number| {
        format!(
            "Look into the failing required checks of PR {number} of {repo}: one short pass, then stop. No lock, no review, no approval: one comment on the PR. Write literal values in each command (no $(...) or $VAR expansion).\n\
             1. Run `pr-watch review checks-start {repo} {number}`: it names each failing required check with its run. Read the failing logs with the `its logs` command it prints (it names the repo), and the code with `pr-watch read code`, grep and git's reading commands. `pr-watch read runs {repo} --head <sha>` lists a commit's runs, `pr-watch read runs {repo} --branch main` main's earlier ones, each with its attempt. `pr-watch read runs {repo} <run> --attempt <n>` lists the jobs of one attempt; `pr-watch read job {repo} <job> <scratchpad>/<job>.log` saves a job's whole log.\n\
             2. Write the file it names with the Write tool: for each check a line \"## <check name>\", then \"Verdict: <one sentence: is it this PR, flaky or the build's, and what to do>\", then what failed (the failing test first, in backticks), why, and the suggested fix. Call a check flaky only when one commit went red, then green. A timing test whose number climbs run after run is \"slower since <commit>\" with the numbers, never flaky. Never suggest splitting the PR or moving a failing test out of the required job. Plain words; suggestions only, the author decides. No other text.\n\
             3. Run `pr-watch review checks-end {repo} {number}`: it posts the file as one PR comment. To stop early: `pr-watch review checks-end {repo} {number} --none`."
        )
    },
};

pub const KINDS: [Kind; 2] = [CONFLICT, CHECKS];

impl Kind {
    pub fn find(key: &str) -> Option<&'static Self> {
        KINDS.iter().find(|kind| kind.key == key)
    }

    pub fn of(conn: &Db, key: &str) -> Option<(&'static Self, String)> {
        Self::read(conn, key).ok().flatten()
    }

    pub(crate) fn read(conn: &Db, key: &str) -> Result<Option<(&'static Self, String)>, Failure> {
        let note = keep::Keep::on(conn).note_get(PASS_SHORT, key)?;
        Ok(note.as_deref().and_then(|note| {
            let (kind, due) = note.split_once('\t')?;
            Some((Self::find(kind)?, due.to_string()))
        }))
    }

    pub fn wanted(
        &self,
        conn: &Db,
        state_dir: &StateDir,
        rules: &Rules,
        picture: &Picture,
    ) -> Option<String> {
        if picture.mine || picture.flags.draft || picture.merged || picture.closed {
            return None;
        }
        let (key, author) = (&picture.key, &picture.author);
        let settings = Settings::of(state_dir);
        let level = Level::of_pr_in(conn, &settings, key, author);
        let by_itself = PrAuto::of(conn, &settings, key, author, picture.mine).on;
        if level.level == "none" || !(self.on)(&level) || !by_itself {
            return None;
        }
        if rules.too_big(picture.size).is_some() {
            return None;
        }
        (self.due)(picture)
    }

    fn slot(&self, key: &str) -> String {
        format!("{}/{key}", self.key)
    }

    fn done(&self, conn: &Db, key: &str, due: &str) -> Result<bool, Failure> {
        let kept = keep::Keep::on(conn).note_get(DONE, &self.slot(key))?;
        Ok(kept.is_some_and(|kept| LookedInto::read(&kept).covers(&LookedInto::read(due))))
    }

    fn mark_done(&self, ctx: &mut Ctx, key: &str, due: &str) -> Result<(), Failure> {
        let slot = self.slot(key);
        Self::copy(ctx.conn, DONE, DONE_BEFORE, &slot)?;
        let due = LookedInto::read(due);
        let done = match keep::Keep::on(ctx.conn).note_get(DONE, &slot)? {
            Some(kept) => LookedInto::read(&kept).with(due),
            None => due,
        };
        keep::Keep::on(ctx.conn).note_put(DONE, &slot, &done.text())
    }

    pub(crate) fn take_back_done(&self, conn: &Db, key: &str) -> Result<(), Failure> {
        Self::copy(conn, DONE_BEFORE, DONE, &self.slot(key))
    }

    fn copy(conn: &Db, from: &str, to: &str, slot: &str) -> Result<(), Failure> {
        let keep = keep::Keep::on(conn);
        match keep.note_get(from, slot)? {
            Some(kept) => keep.note_put(to, slot, &kept),
            None => keep.note_del(to, slot),
        }
    }

    pub fn note(&self, due: &str) -> String {
        format!("{}\t{due}", self.key)
    }

    pub fn look(ctx: &mut Ctx, state_dir: &StateDir) -> Result<(), Failure> {
        let rules = Rules::read(state_dir);
        for key in PullRequest::free_keys(ctx)? {
            if !Act::reviewable(ctx, &key)
                || matches!(
                    ReviewPass::of(&key).state(ctx)?.as_deref(),
                    Some("queued" | "running" | "paused" | "ending")
                )
            {
                continue;
            }
            let picture = ctx.shared_picture(&key)?;
            for kind in &KINDS {
                let Some(due) = kind.wanted(ctx.conn, state_dir, &rules, &picture) else {
                    continue;
                };
                if kind.done(ctx.conn, &key, &due)? {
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

    pub fn file_of(state_dir: &StateDir, session: &str, name: &str) -> std::path::PathBuf {
        state_dir.join("jobs").join(session).join(name)
    }

    pub fn running(&self, ctx: &Ctx, key: &str) -> Result<(), Failure> {
        match Self::of(ctx.conn, key) {
            Some((found, _)) if found.key == self.key => Ok(()),
            _ => Err(refused(format!(
                "no {} runs on {key}: this word is for the session of one",
                self.noun
            ))),
        }
    }
}

#[cfg(test)]
#[path = "tests/short.rs"]
mod tests;
