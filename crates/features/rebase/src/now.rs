//! Rebase now, `POST /api/action {"action": "rebase-now", "prs": ["api#199", ...]}`: the rebase of the PRs you pressed
//! it on, whatever the switches say. With `ask`, it only says what it would do, for the dialog that asks first. A PR it
//! would not rebase is named with why. A rebase that stops on a clash starts the conflict session at once, whatever
//! the Solve conflicts switch says.
use std::path::Path;

use prw_core::checkouts;
use prw_core::prkey::PrKey;
use prw_core::table::Who;
use prw_core::wire::Failure;
use prw_pr::engine::Ctx;
use prw_pr::picture::Picture;
use prw_pr::pictures::open_keys;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use serde_json::{json, Value};

use crate::conflict;
use crate::rebase::{self, tools, By, Ran};
use crate::unsaved::Worktree;

/// PRs in one press.
const MOST: usize = 20;

/// The answer to a press: (did it, the body).
pub fn press(ctx: &mut Ctx, state_dir: &Path, request: &Value) -> (bool, Value) {
    let keys: Vec<String> = request["prs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|key| key.as_str().map(String::from))
        .take(MOST)
        .collect();
    if keys.is_empty() {
        return (false, json!({"ok": false, "message": "which PR?"}));
    }
    let ask = request["ask"] == true;
    let (mut found, mut refused, mut said) = (Vec::new(), Vec::new(), Vec::new());
    for key in &keys {
        let nice = PrKey::shown_of(key);
        match refusal(ctx, state_dir, key) {
            Some(why) => refused.push(format!("{nice}: {why}")),
            None if ask => match facts(ctx, state_dir, key) {
                Ok(fact) => found.push(fact),
                Err(why) => refused.push(format!("{nice}: {why}")),
            },
            None => match (Pressed { key, nice: &nice }).rebased(ctx, state_dir) {
                Ok(line) => said.push(line),
                Err(line) => refused.push(line),
            },
        }
    }
    let ok = if ask {
        !found.is_empty()
    } else {
        !said.is_empty()
    };
    let message = if !refused.is_empty() {
        refused.join("; ")
    } else if ask {
        format!("{} to rebase", found.len())
    } else {
        said.join("; ")
    };
    let mut body = json!({"ok": ok, "message": message, "refused": refused});
    if ask {
        body["prs"] = json!(found);
    } else if !said.is_empty() {
        body["message"] = json!(if refused.is_empty() {
            said.join("; ")
        } else {
            format!("{}; {}", said.join("; "), refused.join("; "))
        });
    }
    (ok, body)
}

/// One PR of a press: its key and how the toast names it.
struct Pressed<'a> {
    key: &'a str,
    nice: &'a str,
}

impl Pressed<'_> {
    /// One pressed PR rebased: what the toast says of it. A clash starts the conflict session, as Solve does; a start
    /// that fails is the refusal, and the PR stays in Conflicts with main.
    fn rebased(&self, ctx: &mut Ctx, state_dir: &Path) -> Result<String, String> {
        let (key, nice) = (self.key, self.nice);
        Ok(
            match lift(ctx, key).and_then(|()| rebase::run(ctx, state_dir, key, By::Press)) {
                Ok(Ran::Done(_, "rebased")) => format!("Rebased {nice}"),
                Ok(Ran::Done(_, "conflict")) => match conflict::start(ctx, state_dir, key) {
                    Ok(started) => format!("{nice}: {started}"),
                    Err(why) => {
                        return Err(format!(
                        "{nice} conflicts with main, and its conflict session did not start: {why}"
                    ))
                    }
                },
                Ok(Ran::Done(..)) => format!("{nice}: someone pushed meanwhile, nothing pushed"),
                Ok(Ran::Waits(why)) => format!("{nice} waits: {why}"),
                Ok(Ran::Skipped(why)) => format!("{nice}: not rebased: {why}"),
                Err(why) => format!("{nice}: {}", why.line),
            },
        )
    }
}

/// Why Rebase now leaves this PR alone, or None.
fn refusal(ctx: &Ctx, state_dir: &Path, key: &str) -> Option<String> {
    let Ok(state) = PullRequest::load(ctx, key).map(|pr| pr.state()) else {
        return Some("not one of your open PRs".into());
    };
    let picture = ctx.picture(key).ok()?;
    if !picture.mine || picture.merged || picture.closed {
        return Some("not one of your open PRs".into());
    }
    let staged = "fixes are staged: the push comes first";
    // real leftover files: refused here, before `lift`, so the PR never goes to Behind main and back
    let leftovers = || {
        let pr: PrKey = key.parse().ok()?;
        let tree = Worktree { state_dir, pr: &pr };
        tree.blocks(ctx, &picture.head).then(|| {
            format!(
                "{}: {}",
                checkouts::leftovers_block("rebase"),
                checkouts::LEFTOVERS_ACT
            )
        })
    };
    // in Conflicts with main the refusal names who is on the PR
    let who_is_on = || {
        let pr: PrKey = key.parse().ok()?;
        Some((Worktree { state_dir, pr: &pr }).who_is_on(ctx))
    };
    match state {
        Pr::BehindMain => leftovers(),
        Pr::Staged | Pr::Pushing => Some(staged.into()),
        Pr::YourCall if picture.staged_fixes => Some(staged.into()),
        Pr::YourCall if picture.behind_main => leftovers(),
        other if picture.behind_main => Some(format!(
            "its card is {}, so no rebase can start now: {}",
            ctx.word(other.id()),
            match other {
                Pr::ConflictsWithMain => who_is_on()?,
                other => what_to_press(other).into(),
            }
        )),
        other => Some(format!("not behind main, it is {}", ctx.word(other.id()))),
    }
}

/// What to do when a PR behind main sits in a state Rebase now does not take.
fn what_to_press(state: Pr) -> &'static str {
    match state {
        Pr::Fixing => "wait for its fix session to end, or stop it",
        _ => "wait until it leaves that state",
    }
}

/// A PR in Your call goes to Behind main first, as you (`rebase_again`); in any other state nothing moves.
fn lift(ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
    let pr = PullRequest::load(ctx, key)?;
    if pr.is_your_call() {
        pr.fall_behind(ctx, Who::You, "Rebase now")?;
    }
    Ok(())
}

/// What Rebase now would do to one PR, for the dialog: the branch and its head, main and how far the branch is behind
/// it, the approvals a push may drop, and the PRs of yours built on it that follow.
fn facts(ctx: &Ctx, state_dir: &Path, key: &str) -> Result<Value, String> {
    let picture = ctx.picture(key).map_err(|why| why.line)?;
    let (repo, git, _) = tools(state_dir, key).map_err(|why| why.line)?;
    let clone = checkouts::clone_fetch(&git, state_dir, &repo, &[&picture.base, &picture.branch])?;
    let base = format!("refs/remotes/origin/{}", picture.base);
    let main = git
        .run(&clone, &["rev-parse", &base])
        .map_err(prw_core::git::said)?;
    let range = format!("{}..{base}", picture.head);
    let behind = git
        .run(&clone, &["rev-list", "--count", &range])
        .map_err(prw_core::git::said)?;
    let (name, number) = PrKey::parts_of(key);
    Ok(json!({
        "key": key, "repo": name, "number": number,
        "branch": picture.branch, "head": short(&picture.head), "base": picture.base,
        "main": short(&main), "behind": behind.parse::<u64>().unwrap_or(0),
        "approvals": approvals(&picture), "follow": follow(ctx, &picture),
    }))
}

fn short(sha: &str) -> &str {
    sha.get(..7).unwrap_or(sha)
}

fn approvals(picture: &Picture) -> Vec<&str> {
    let mut by: Vec<&str> = picture
        .reviews
        .iter()
        .filter(|review| review.state == "APPROVED")
        .map(|review| review.by.as_str())
        .collect();
    by.sort_unstable();
    by.dedup();
    by
}

/// Your open PRs built on this one's branch.
fn follow(ctx: &Ctx, picture: &Picture) -> Vec<Value> {
    open_keys(ctx)
        .unwrap_or_default()
        .into_iter()
        .filter(|key| *key != picture.key)
        .filter_map(|key| {
            let other = ctx.picture(&key).ok()?;
            (other.base == picture.branch && other.mine)
                .then(|| json!({"key": key, "branch": other.branch}))
        })
        .collect()
}
