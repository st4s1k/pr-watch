//! Short passes on other people's PRs (`bin/shortpasses/` is the reference): a short session that does one job and posts
//! no review: no claim, no lock, no verdict. Two kinds today, each a row of `KINDS`: the conflict pass suggests how to
//! resolve a conflict with main, the failing-check pass looks into the failing required checks at the PR's head. A
//! kind is due when the PR's picture says so; it is queued by `shortlook`, waits after the full reviews, counts toward
//! the day's limit when it starts and ends without marking a head read.

use prw_core::keep;
use prw_core::prkey::PrKey;
use prw_core::session;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_pr::engine::Ctx;
use prw_pr::picture::Picture;

use crate::level::{self, Level};
use crate::rules::{self, Rules};

/// The note of a queued or running short pass (key: the PR): `<kind key>\t<what made it due>`.
pub const NOTE: &str = "pass-short";
/// The note of what a kind was last queued for (key: `<kind key>/<PR>`).
const DONE: &str = "short-done";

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
}

const CONFLICT: Kind = Kind {
    key: "conflict",
    noun: "conflict pass",
    session: session::Kind::Conflict,
    on: |level| level.suggest_conflicts,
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

pub fn find(key: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|kind| kind.key == key)
}

/// The kind and the cause of the short pass queued or running on `key`, if there is one.
pub fn of(conn: &Connection, key: &str) -> Option<(&'static Kind, String)> {
    let note = keep::note_get(conn, NOTE, key).ok().flatten()?;
    let (kind, due) = note.split_once('\t')?;
    Some((find(kind)?, due.to_string()))
}

/// Whether a short pass of `kind` is wanted on `key`: another person's open PR that is not Not reviewed, the kind's
/// switch on for it, Automatic review on for its repo and the PR within the size limit.
pub fn wanted(
    state_dir: &StateDir,
    rules: &Rules,
    (kind, picture): (&Kind, &Picture),
) -> Option<String> {
    let repo = PrKey::repo_of(&picture.key)?;
    if picture.mine || picture.draft || picture.merged || picture.closed {
        return None;
    }
    let level = level::of(state_dir, repo, &picture.author);
    if level.level == "none" || !(kind.on)(&level) || !rules::auto_on(state_dir, rules, repo) {
        return None;
    }
    if rules.too_big(picture.size).is_some() {
        return None;
    }
    (kind.due)(picture)
}

/// Whether `kind` was queued for exactly this cause before: it does not go in line again for it.
pub fn done(conn: &Connection, kind: &Kind, key: &str, due: &str) -> bool {
    keep::note_get(conn, DONE, &format!("{}/{key}", kind.key))
        .ok()
        .flatten()
        .as_deref()
        == Some(due)
}

pub fn mark_done(
    ctx: &mut Ctx,
    kind: &Kind,
    key: &str,
    due: &str,
) -> Result<(), prw_core::wire::Failure> {
    keep::note_put(ctx.conn, DONE, &format!("{}/{key}", kind.key), due)
}

/// The note for `ReviewPass::queue_short`.
pub fn note(kind: &Kind, due: &str) -> String {
    format!("{}\t{due}", kind.key)
}
