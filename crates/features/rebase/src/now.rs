use prw_core::git;
use prw_core::table::Who;
use prw_pr::engine::Ctx;
use prw_pr::lane::CtxLane;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::presses::{self, RebaseRefusal};
use prw_pr::request::PullRequest;
use prw_store::checkouts;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use serde_json::{json, Value};
use std::fmt::Write as _;

use crate::conflict::ConflictJob;
use crate::followers::Followers;
use crate::rebase::{By, Rebase};
use crate::rebases::Rebases;
use crate::retarget::Under;
use crate::rules::rebase::RebaseRule;
use crate::waiting::Waiting;
use crate::Error;

const MOST: usize = 20;

enum Outcome {
    Found(Value),
    Said(String),
    Refused(String),
}

pub struct Pressed<'a> {
    rebases: Rebases<'a>,
    pub key: &'a str,
    pub nice: &'a str,
}

impl Pressed<'_> {
    fn no_press(message: &str) -> (bool, Value) {
        (false, json!({"ok": false, "message": message}))
    }

    pub fn press_in(
        lane: &impl CtxLane,
        rebases: Result<Rebases<'_>, &str>,
        keys: &[&str],
        ask: bool,
    ) -> (bool, Value) {
        if keys.is_empty() {
            return Self::no_press("which PR?");
        }
        match rebases {
            Ok(rebases) => Self::all(lane, rebases, keys, ask),
            Err(why) => Self::no_press(why),
        }
    }

    fn one(&self, lane: &impl CtxLane, ask: bool) -> Outcome {
        let nice = self.nice;
        let lost = |why: Failure| Outcome::Refused(format!("{nice}: {}", why.line));
        let under = self.under_in(lane);
        let (refused, version) = match lane.read(|ctx| {
            (
                self.refusal(ctx, &under),
                PullRequest::load(ctx, self.key).ok().map(|pr| pr.version()),
            )
        }) {
            Ok(found) => found,
            Err(why) => return lost(why),
        };
        if let Some(why) = refused {
            return Outcome::Refused(format!("{nice}: {why}"));
        }
        if ask {
            return match self.facts_in(lane) {
                Ok(fact) => Outcome::Found(fact),
                Err(why) => Outcome::Refused(format!("{nice}: {why}")),
            };
        }
        match self.rebased_in(lane, under.ok().flatten(), version) {
            Ok(line) => Outcome::Said(line),
            Err(line) => Outcome::Refused(line.to_string()),
        }
    }

    fn all(lane: &impl CtxLane, rebases: Rebases, keys: &[&str], ask: bool) -> (bool, Value) {
        let (mut found, mut refused, mut said) = (Vec::new(), Vec::new(), Vec::new());
        for key in keys.iter().take(MOST) {
            let nice = PrKey::shown_of(key);
            let pressed = Pressed {
                rebases,
                key,
                nice: &nice,
            };
            match pressed.one(lane, ask) {
                Outcome::Found(fact) => found.push(fact),
                Outcome::Said(line) => said.push(line),
                Outcome::Refused(line) => refused.push(line),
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

    fn rebased_in(
        &self,
        lane: &impl CtxLane,
        under: Option<Under>,
        version: Option<i64>,
    ) -> Result<String, Error> {
        let (key, nice) = (self.key, self.nice);
        Ok(
            match self
                .lift_in(lane, under.is_some(), version)
                .and_then(|()| self.rebases.run_under_in(lane, key, under, By::Press, true))
            {
                Ok(ran) => {
                    if let Some(said) = RebaseRule::pressed_message(&ran, nice) {
                        said
                    } else {
                        let conflict = ConflictJob {
                            rebases: self.rebases,
                        };
                        match conflict.start_in(lane, key) {
                            Ok(started) => format!("{nice}: {started}"),
                            Err(why) => {
                                return Err(Error::NoConflictSession {
                                    nice: nice.into(),
                                    why: Box::new(why),
                                })
                            }
                        }
                    }
                }
                Err(why) if why.is_stale() => {
                    return Err(Error::Stored(format!("{nice}: {}", why.line)));
                }
                Err(why) => format!("{nice}: {}", why.line),
            },
        )
    }

    fn refusal(&self, ctx: &Ctx, under: &Result<Option<Under>, Failure>) -> Option<String> {
        let key = self.key;
        let state = match PullRequest::read(ctx, key) {
            Ok(Some(pr)) => pr.state(),
            Ok(None) => return Some("not one of your open PRs".into()),
            Err(why) => return Some(why.line),
        };
        let picture = match ctx.picture(key) {
            Ok(picture) => picture,
            Err(why) => return Some(why.line),
        };
        let merged_under = match (state, under) {
            (Pr::ConflictsWithMain, Err(why)) => return Some(why.line.clone()),
            (Pr::ConflictsWithMain, Ok(found)) => found.is_some(),
            _ => false,
        };
        let leftovers = || {
            let pr: PrKey = key.parse().ok()?;
            let tree = self.rebases.worktree(&pr);
            match tree.blocks(ctx, picture.head_str()) {
                Ok(blocked) => blocked.then(|| {
                    format!(
                        "{}: {}",
                        checkouts::leftovers_block("rebase"),
                        checkouts::LEFTOVERS_ACT
                    )
                }),
                Err(why) => Some(why.line),
            }
        };
        let who_is_on = || {
            let pr: PrKey = key.parse().ok()?;
            Some(self.rebases.worktree(&pr).who_is_on(ctx))
        };
        match presses::rebase_now(state, &picture) {
            Ok(()) => leftovers(),
            Err(RebaseRefusal::NotYours) => Some("not one of your open PRs".into()),
            Err(RebaseRefusal::Fork) => Some("its branch lives in a fork: rebase it there".into()),
            Err(RebaseRefusal::Staged) => Some("fixes are staged: the push comes first".into()),
            Err(RebaseRefusal::Busy | RebaseRefusal::NotBehind)
                if state == Pr::ConflictsWithMain && merged_under =>
            {
                leftovers()
            }
            Err(RebaseRefusal::Busy) => Some(format!(
                "its card is {}, so no rebase can start now: {}",
                ctx.word(state.id()),
                match state {
                    Pr::ConflictsWithMain => who_is_on()?,
                    other => Self::what_to_press(other).into(),
                }
            )),
            Err(RebaseRefusal::NotBehind) => {
                Some(format!("not behind main, it is {}", ctx.word(state.id())))
            }
        }
    }

    fn under_in(&self, lane: &impl CtxLane) -> Result<Option<Under>, Failure> {
        let key = self.key;
        let eligible = lane.read(|ctx| {
            let Ok(pr) = PullRequest::load(ctx, key) else {
                return Ok::<_, Failure>(false);
            };
            let picture = ctx.picture(key)?;
            if pr.state() != Pr::ConflictsWithMain
                || !picture.mine
                || picture.merged
                || picture.closed
                || picture.branch_state.fork
            {
                return Ok(false);
            }
            let held = prw_sessions::record::Record::of_pr(ctx.conn, key)
                .map_err(prw_types::failure::usage)?;
            Ok(held.is_none())
        })??;
        if !eligible {
            return Ok(None);
        }
        Under::in_history_in(lane, self.rebases, key)
    }

    fn what_to_press(state: Pr) -> &'static str {
        match state {
            Pr::Fixing => "wait for its fix session to end, or stop it",
            _ => "wait until it leaves that state",
        }
    }

    fn lift_in(
        &self,
        lane: &impl CtxLane,
        merged: bool,
        version: Option<i64>,
    ) -> Result<(), Failure> {
        let key = self.key.to_string();
        lane.write(move |ctx| {
            if let Some(expected) = version {
                PullRequest::assert_version(ctx, &key, expected)?;
            }
            Waiting { above: &key }.end(ctx.conn)?;
            let pr = PullRequest::load(ctx, &key)?;
            let in_conflict = merged && pr.state() == Pr::ConflictsWithMain;
            if pr.is_your_call() || pr.is_merge_refused() || pr.is_waiting() || in_conflict {
                pr.fall_behind(ctx, Who::You, "Rebase now")?;
            }
            Ok(())
        })?
    }

    fn facts_in(&self, lane: &impl CtxLane) -> Result<Value, Error> {
        let (state_dir, git) = (self.rebases.state_dir, self.rebases.git);
        let key = self.key;
        let picture = lane.read(|ctx| ctx.picture(key))??;
        let follow = self.follow(lane, &picture)?;
        let (repo, _) = Rebase::repo_of(state_dir, key, Some(self.rebases.host))?;
        let clone = self
            .rebases
            .checkouts()
            .clone_fetch(&repo, &[&picture.base, &picture.branch])?;
        let base = format!("refs/remotes/origin/{}", picture.base);
        let main = git
            .resolve(&clone, &base)
            .ok_or_else(|| Error::Git(format!("no {base} in the checkout")))?;
        let behind = git
            .count(&clone, picture.head_str(), &base)
            .map_err(|why| Error::Git(git::said(why)))?;
        let (name, number) = PrKey::parts_of(key);
        Ok(json!({
            "key": key, "repo": name, "number": number,
            "branch": picture.branch, "head": Rebase::short(picture.head_str()), "base": picture.base,
            "main": Rebase::short(main.as_str()), "behind": behind,
            "approvals": Self::approvals(&picture), "follow": follow,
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

    fn follow(&self, lane: &impl CtxLane, picture: &Picture) -> Result<Vec<Value>, Failure> {
        Ok(Followers::new(self.rebases)
            .free(lane, picture)?
            .into_iter()
            .map(|other| json!({"key": other.key, "branch": other.branch}))
            .collect())
    }
}

#[cfg(test)]
#[path = "tests/now.rs"]
mod tests;
