use prw_core::checkouts::{self, Checkouts};
use prw_core::git;
use prw_core::gitcli::GitCli;
use prw_core::github::Github;
use prw_core::prkey::PrKey;
use prw_core::programs::HostPrograms;
use prw_core::statedir::StateDir;
use prw_core::table::Who;
use prw_core::wire::Failure;
use prw_pr::engine::Ctx;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use serde_json::{json, Value};
use std::fmt::Write as _;

use crate::conflict::ConflictJob;
use crate::rebase::{By, Ran, Rebase};
use crate::rebases::Rebases;
use crate::retarget::Under;
use crate::Error;

const MOST: usize = 20;

pub struct Pressed<'a> {
    rebases: Rebases<'a>,
    pub key: &'a str,
    pub nice: &'a str,
}

impl Pressed<'_> {
    fn no_press(message: &str) -> (bool, Value) {
        (false, json!({"ok": false, "message": message}))
    }

    pub fn press(ctx: &mut Ctx, state_dir: &StateDir, keys: &[&str], ask: bool) -> (bool, Value) {
        if keys.is_empty() {
            return Self::no_press("which PR?");
        }
        let git = match GitCli::find() {
            Ok(git) => git,
            Err(why) => return Self::no_press(&why.to_string()),
        };
        let github = match Github::find() {
            Ok(github) => github,
            Err(why) => return Self::no_press(&why.to_string()),
        };
        let rebases = Rebases::of(state_dir, &git, &github, &HostPrograms);
        Self::all(ctx, rebases, keys, ask)
    }

    fn all(ctx: &mut Ctx, rebases: Rebases, keys: &[&str], ask: bool) -> (bool, Value) {
        let (mut found, mut refused, mut said) = (Vec::new(), Vec::new(), Vec::new());
        for key in keys.iter().take(MOST) {
            let nice = PrKey::shown_of(key);
            let pressed = Pressed {
                rebases,
                key,
                nice: &nice,
            };
            let under = pressed.under(ctx);
            match pressed.refusal(ctx, &under) {
                Some(why) => refused.push(format!("{nice}: {why}")),
                None if ask => match pressed.facts(ctx) {
                    Ok(fact) => found.push(fact),
                    Err(why) => refused.push(format!("{nice}: {why}")),
                },
                None => match pressed.rebased(ctx, under.ok().flatten()) {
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
            let _ = write!(
                line,
                " · may drop the approvals of {}",
                approvals.join(", ")
            );
        }
        let followers: Vec<String> = list("follow").map(named).collect();
        if !followers.is_empty() {
            let _ = write!(line, " · followed by {}", followers.join(", "));
        }
        line
    }

    fn rebased(&self, ctx: &mut Ctx, under: Option<Under>) -> Result<String, Error> {
        let (key, nice) = (self.key, self.nice);
        Ok(
            match self
                .lift(ctx, under.is_some())
                .and_then(|()| self.rebases.run_under(ctx, key, under, By::Press))
            {
                Ok(Ran::Done(_, "rebased")) => format!("Rebased {nice}"),
                Ok(Ran::Done(_, "conflict")) => {
                    let conflict = ConflictJob {
                        rebases: self.rebases,
                    };
                    match conflict.start(ctx, key) {
                        Ok(started) => format!("{nice}: {started}"),
                        Err(why) => {
                            return Err(Error::NoConflictSession {
                                nice: nice.into(),
                                why: Box::new(why),
                            })
                        }
                    }
                }
                Ok(Ran::Done(..)) => format!("{nice}: someone pushed meanwhile, nothing pushed"),
                Ok(Ran::Waits(why)) => format!("{nice} waits: {why}"),
                Ok(Ran::Skipped(why)) => format!("{nice}: not rebased: {why}"),
                Err(why) => format!("{nice}: {}", why.line),
            },
        )
    }

    fn refusal(&self, ctx: &Ctx, under: &Result<Option<Under>, Failure>) -> Option<String> {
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
        let leftovers = || {
            let pr: PrKey = key.parse().ok()?;
            let tree = self.rebases.worktree(&pr);
            tree.blocks(ctx, &picture.head).then(|| {
                format!(
                    "{}: {}",
                    checkouts::leftovers_block("rebase"),
                    checkouts::LEFTOVERS_ACT
                )
            })
        };
        let who_is_on = || {
            let pr: PrKey = key.parse().ok()?;
            Some(self.rebases.worktree(&pr).who_is_on(ctx))
        };
        match state {
            Pr::BehindMain => leftovers(),
            Pr::Staged | Pr::Pushing => Some(staged.into()),
            Pr::YourCall if picture.staged.fixes => Some(staged.into()),
            Pr::YourCall | Pr::MergeRefused if picture.main_diff.behind_main => leftovers(),
            Pr::ConflictsWithMain if merged_under => leftovers(),
            other if picture.main_diff.behind_main => Some(format!(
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

    fn under(&self, ctx: &mut Ctx) -> Result<Option<Under>, Failure> {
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
        Under::in_history(ctx, self.rebases, self.key)
    }

    fn what_to_press(state: Pr) -> &'static str {
        match state {
            Pr::Fixing => "wait for its fix session to end, or stop it",
            _ => "wait until it leaves that state",
        }
    }

    fn lift(&self, ctx: &mut Ctx, merged: bool) -> Result<(), Failure> {
        let key = self.key;
        let pr = PullRequest::load(ctx, key)?;
        let in_conflict = merged && pr.state() == Pr::ConflictsWithMain;
        if pr.is_your_call() || pr.is_merge_refused() || in_conflict {
            pr.fall_behind(ctx, Who::You, "Rebase now")?;
        }
        Ok(())
    }

    fn facts(&self, ctx: &Ctx) -> Result<Value, Error> {
        let Rebases {
            state_dir,
            git,
            branches,
            ..
        } = self.rebases;
        let key = self.key;
        let picture = ctx.picture(key)?;
        let (repo, _) = Rebase::repo_of(state_dir, key)?;
        let clone = Checkouts::new(state_dir, git, branches)
            .clone_fetch(&repo, &[&picture.base, &picture.branch])?;
        let base = format!("refs/remotes/origin/{}", picture.base);
        let main = git
            .resolve(&clone, &base)
            .ok_or_else(|| Error::Git(format!("no {base} in the checkout")))?;
        let behind = git
            .count(&clone, &picture.head, &base)
            .map_err(|why| Error::Git(git::said(why)))?;
        let (name, number) = PrKey::parts_of(key);
        Ok(json!({
            "key": key, "repo": name, "number": number,
            "branch": picture.branch, "head": Rebase::short(&picture.head), "base": picture.base,
            "main": Rebase::short(&main), "behind": behind,
            "approvals": Self::approvals(&picture), "follow": Self::follow(ctx, &picture),
        }))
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

#[cfg(test)]
#[path = "tests/now.rs"]
mod tests;
