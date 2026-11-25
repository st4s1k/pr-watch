//! Rebase now, `POST /api/action {"action": "rebase-now", "prs": ["api#199", ...]}`: the rebase of the PRs you pressed
//! it on, whatever the switches say. With `ask`, it only says what it would do, for the dialog that asks first. A PR it
//! would not rebase is named with why. A rebase that stops on a clash starts the conflict session at once, whatever
//! the Solve conflicts switch says.

use prw_core::checkouts;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use prw_core::table::Who;
use prw_core::wire::Failure;
use prw_pr::engine::Ctx;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use serde_json::{json, Value};

use crate::conflict::ConflictJob;
use crate::rebase::{By, Ran, Rebase};
use crate::retarget::Under;
use crate::unsaved::Worktree;
use crate::Error;

/// PRs in one press.
const MOST: usize = 20;

/// One PR of a press: its key and how the toast names it.
pub struct Pressed<'a> {
    pub key: &'a str,
    pub nice: &'a str,
}

impl Pressed<'_> {
    /// The answer to a press on the PRs of `keys`: (did it, the body). With `ask` it only says what it would do.
    pub fn press(ctx: &mut Ctx, state_dir: &StateDir, keys: &[&str], ask: bool) -> (bool, Value) {
        if keys.is_empty() {
            return (false, json!({"ok": false, "message": "which PR?"}));
        }
        let (mut found, mut refused, mut said) = (Vec::new(), Vec::new(), Vec::new());
        for key in keys.iter().take(MOST) {
            let nice = PrKey::shown_of(key);
            let pressed = Pressed { key, nice: &nice };
            let under = pressed.under(ctx, state_dir);
            match pressed.refusal(ctx, state_dir, &under) {
                Some(why) => refused.push(format!("{nice}: {why}")),
                None if ask => match pressed.facts(ctx, state_dir) {
                    Ok(fact) => found.push(fact),
                    Err(why) => refused.push(format!("{nice}: {why}")),
                },
                None => match pressed.rebased(ctx, state_dir, under.ok().flatten()) {
                    Ok(line) => said.push(line),
                    Err(line) => refused.push(line.to_string()),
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

    pub fn would(body: &Value) -> Vec<String> {
        body["prs"]
            .as_array()
            .into_iter()
            .flatten()
            .map(Self::would_line)
            .collect()
    }

    fn would_line(fact: &Value) -> String {
        let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
        let named = |one: &Value| PrKey::shown_of(&text(&one["key"]));
        let list = |name: &str| fact[name].as_array().into_iter().flatten();
        let mut line = format!(
            "would rebase {} · {} on {} · behind {}",
            named(fact),
            text(&fact["branch"]),
            text(&fact["base"]),
            fact["behind"]
        );
        let approvals: Vec<String> = list("approvals").map(text).collect();
        if !approvals.is_empty() {
            line += &format!(" · may drop the approvals of {}", approvals.join(", "));
        }
        let followers: Vec<String> = list("follow").map(named).collect();
        if !followers.is_empty() {
            line += &format!(" · followed by {}", followers.join(", "));
        }
        line
    }

    /// One pressed PR rebased: what the toast says of it. A clash starts the conflict session, as Solve does; a start
    /// that fails is the refusal, and the PR stays in Conflicts with main.
    fn rebased(
        &self,
        ctx: &mut Ctx,
        state_dir: &StateDir,
        under: Option<Under>,
    ) -> Result<String, Error> {
        let (key, nice) = (self.key, self.nice);
        Ok(
            match self
                .lift(ctx, under.is_some())
                .and_then(|()| Rebase::run_under(ctx, state_dir, key, under, By::Press))
            {
                Ok(Ran::Done(_, "rebased")) => format!("Rebased {nice}"),
                Ok(Ran::Done(_, "conflict")) => match ConflictJob::start(ctx, state_dir, key) {
                    Ok(started) => format!("{nice}: {started}"),
                    Err(why) => {
                        return Err(Error::NoConflictSession {
                            nice: nice.into(),
                            why: Box::new(why),
                        })
                    }
                },
                Ok(Ran::Done(..)) => format!("{nice}: someone pushed meanwhile, nothing pushed"),
                Ok(Ran::Waits(why)) => format!("{nice} waits: {why}"),
                Ok(Ran::Skipped(why)) => format!("{nice}: not rebased: {why}"),
                Err(why) => format!("{nice}: {}", why.line),
            },
        )
    }

    /// Why Rebase now leaves this PR alone, or None.
    fn refusal(
        &self,
        ctx: &Ctx,
        state_dir: &StateDir,
        under: &Result<Option<Under>, Failure>,
    ) -> Option<String> {
        let key = self.key;
        let Ok(state) = PullRequest::load(ctx, key).map(|pr| pr.state()) else {
            return Some("not one of your open PRs".into());
        };
        let picture = ctx.picture(key).ok()?;
        if !picture.mine || picture.merged || picture.closed {
            return Some("not one of your open PRs".into());
        }
        let merged_under = match (state, under) {
            (Pr::ConflictsWithMain, Err(why)) => return Some(why.line.clone()),
            (Pr::ConflictsWithMain, Ok(found)) => found.is_some(),
            _ => false,
        };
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
            Pr::YourCall | Pr::MergeRefused if picture.behind_main => leftovers(),
            Pr::ConflictsWithMain if merged_under => leftovers(),
            other if picture.behind_main => Some(format!(
                "its card is {}, so no rebase can start now: {}",
                ctx.word(other.id()),
                match other {
                    Pr::ConflictsWithMain => who_is_on()?,
                    other => Self::what_to_press(other).into(),
                }
            )),
            other => Some(format!("not behind main, it is {}", ctx.word(other.id()))),
        }
    }

    /// The squash-merged PR of yours in the history of a PR on main in Conflicts with main, when no session holds it.
    /// None: no such PR. An error: no answer about it (the refusal says so). Nothing is written to GitHub.
    fn under(&self, ctx: &mut Ctx, state_dir: &StateDir) -> Result<Option<Under>, Failure> {
        let Ok(pr) = PullRequest::load(ctx, self.key) else {
            return Ok(None);
        };
        let picture = ctx.picture(self.key)?;
        if pr.state() != Pr::ConflictsWithMain || !picture.mine || picture.merged || picture.closed
        {
            return Ok(None);
        }
        let held = prw_sessions::record::Record::of_pr(ctx.conn, self.key)
            .map_err(prw_core::wire::usage)?;
        if held.is_some() {
            return Ok(None);
        }
        Under::in_history(ctx, state_dir, self.key)
    }

    /// What to do when a PR behind main sits in a state Rebase now does not take.
    fn what_to_press(state: Pr) -> &'static str {
        match state {
            Pr::Fixing => "wait for its fix session to end, or stop it",
            _ => "wait until it leaves that state",
        }
    }

    /// A PR in Your call or Merge refused goes to Behind main first, as you (`rebase_again`); so does one in Conflicts
    /// with main that has a merged PR of yours in its history (`merged`); in any other state nothing moves.
    fn lift(&self, ctx: &mut Ctx, merged: bool) -> Result<(), Failure> {
        let key = self.key;
        let pr = PullRequest::load(ctx, key)?;
        let in_conflict = merged && pr.state() == Pr::ConflictsWithMain;
        if pr.is_your_call() || pr.is_merge_refused() || in_conflict {
            pr.fall_behind(ctx, Who::You, "Rebase now")?;
        }
        Ok(())
    }

    /// What Rebase now would do to one PR, for the dialog: the branch and its head, main and how far the branch is behind
    /// it, the approvals a push may drop, and the PRs of yours built on it that follow.
    fn facts(&self, ctx: &Ctx, state_dir: &StateDir) -> Result<Value, Error> {
        let key = self.key;
        let picture = ctx.picture(key)?;
        let (repo, git, _) = Rebase::tools(state_dir, key)?;
        let clone = checkouts::Checkouts::new(state_dir).clone_fetch(
            &git,
            &repo,
            &[&picture.base, &picture.branch],
        )?;
        let base = format!("refs/remotes/origin/{}", picture.base);
        let main = git
            .run(&clone, &["rev-parse", &base])
            .map_err(|why| Error::Git(prw_core::git::said(why)))?;
        let range = format!("{}..{base}", picture.head);
        let behind = git
            .run(&clone, &["rev-list", "--count", &range])
            .map_err(|why| Error::Git(prw_core::git::said(why)))?;
        let (name, number) = PrKey::parts_of(key);
        Ok(json!({
            "key": key, "repo": name, "number": number,
            "branch": picture.branch, "head": Self::short(&picture.head), "base": picture.base,
            "main": Self::short(&main), "behind": behind.parse::<u64>().unwrap_or(0),
            "approvals": Self::approvals(&picture), "follow": Self::follow(ctx, &picture),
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
        PullRequest::open_keys(ctx)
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
}
