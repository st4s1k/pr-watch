use serde_json::{json, Value};

use prw_store::checkouts;
use prw_types::clock;

use prw_pr::call;
use prw_pr::jobs::Job;
use prw_pr::missing::Missing;
use prw_pr::pr::Pr;
use prw_pr::presses;

use crate::asks::Asks;
use crate::card::Card;
use crate::mergeline::MergeLine;
use crate::minefold::SESSION_CALL;

pub(crate) fn tally(len: usize) -> u32 {
    u32::try_from(len).unwrap_or(u32::MAX)
}

pub(crate) fn plural(count: u32, one: &str) -> String {
    format!("{count} {one}{}", if count == 1 { "" } else { "s" })
}

pub(crate) fn capital(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

fn point(number: u32, kind: &str, say: &str, owner: &str, act: Option<&str>) -> Value {
    let mut item =
        json!({"point": number, "kind": kind, "say": format!("{say} · {owner}"), "owner": owner});
    if let Some(act) = act {
        item["act"] = json!(act);
    }
    item
}

fn counted(mut item: Value, rows: u32) -> Value {
    item["n"] = json!(rows);
    item
}

const MERGE_AGAIN: &str = "Try the merge again";
const MARK_READY: &str = "Mark it ready on GitHub";
const PUSH: &str = "Push";
const CALL_CHARS: usize = 300;
const BARE_CALL: &str = "Waits for your call · you";

fn press(word: &str, words: &str, tip: &str) -> Value {
    json!({"do": word, "words": words, "tip": tip})
}

fn plain(number: u32, kind: &str, say: &str, owner: &str) -> Value {
    json!({"point": number, "kind": kind, "say": say, "owner": owner})
}

fn line(items: &[Value]) -> Value {
    let kind = |item: &Value| item["kind"].as_str().unwrap_or_default().to_string();
    let only_approval = items
        .iter()
        .all(|item| ["approval", "running"].contains(&kind(item).as_str()))
        && items.iter().any(|item| kind(item) == "approval");
    let state = if items.is_empty() {
        "ready"
    } else if only_approval {
        "review"
    } else {
        "not"
    };
    json!({
        "state": state, "left": items.iter().map(|item| item["n"].as_u64().unwrap_or(1)).sum::<u64>(),
        "checks": items.iter().any(|item| kind(item) == "running"), "items": items,
    })
}

pub(crate) struct Ready<'a> {
    card: &'a Card,
}

impl<'a> Ready<'a> {
    pub(crate) fn new(card: &'a Card) -> Self {
        Self { card }
    }

    fn wait_points(&self) -> Vec<Value> {
        let mut found = Vec::new();
        for login in self.card.readers() {
            let say = format!("Waits for {login} to read your reply");
            found.push(plain(2, "readers", &say, login));
        }
        if self.card.pic.your_draft()
            || (self.card.pic.flags.draft && self.card.state == Pr::YourCall)
        {
            let mut item = point(4, "draft", "It is a draft", "you", Some(MARK_READY));
            item["again"] = press(
                "pr-ready",
                MARK_READY,
                "PR Watch marks the draft ready for review on GitHub now",
            );
            found.push(item);
        }
        if let Some(held) = &self.card.merge.held {
            match (&held.mark, &held.after) {
                (Some(mark), _) if held.yours => {
                    let mut go = plain(4, "go", "Your go", "you");
                    go["act"] = json!(if mark.what.is_empty() {
                        "Clear"
                    } else {
                        &mark.what
                    });
                    found.push(go);
                }
                (Some(mark), _) => found.push(plain(
                    4,
                    "wait",
                    &format!("Waits for {}", mark.who),
                    &mark.who,
                )),
                (None, Some(other)) if held.text.contains("closed unmerged") => {
                    found.push(point(
                        4,
                        "afterClosed",
                        &format!("{other} closed unmerged"),
                        "you",
                        Some("Clear"),
                    ));
                }
                (None, Some(other)) => {
                    found.push(plain(
                        4,
                        "after",
                        &format!("Waits for {other} to merge"),
                        other,
                    ));
                }
                (None, None) => {}
            }
        }
        if self.card.pic.base_pr.get() > 0 {
            let under = format!("#{}", self.card.pic.base_pr);
            found.push(plain(
                4,
                "base",
                &format!("Waits for {under} to merge"),
                &under,
            ));
        }
        found
    }

    fn question_points(&self) -> Option<Value> {
        let mut roles: Vec<String> = Vec::new();
        for role in &self.card.questions {
            let role = format!("the {role}");
            if !roles.contains(&role) {
                roles.push(role);
            }
        }
        let count = self.card.questions.len();
        let say = if count == 1 {
            "Waits for a decision".to_string()
        } else {
            format!("{count} wait for a decision")
        };
        (count > 0).then(|| {
            plain(
                5,
                "questions",
                &format!("{say} · {}", roles.join(", ")),
                &roles.join(", "),
            )
        })
    }

    fn missing_points(&self) -> Vec<Value> {
        let (pic, owner) = (&self.card.pic, self.card.owner_name());
        let fixer = if self.card.state == Pr::YourCall || !self.card.auto_fix {
            "you".to_string()
        } else {
            owner.clone()
        };
        let mut found = Vec::new();
        if self.card.review.waits() {
            found.push(plain(1, "reviewing", "Private review runs", "the review"));
        } else if !pic.reviewed() {
            found.push(json!({"point": 1, "kind": "unreviewed", "say": "No private review of this head", "owner": "the review"}));
        } else if self.card.open_findings() > 0 {
            found.push(counted(
                point(
                    1,
                    "findings",
                    &plural(self.card.open_findings(), "finding"),
                    &fixer,
                    Some("Send to my session"),
                ),
                self.card.open_findings(),
            ));
        }
        if !self.card.review.lock_live && pic.reviewed() && self.card.state == Pr::Staged {
            let (owner, act) = if pic.staged.hold_push {
                ("you", Some(PUSH))
            } else {
                ("PR Watch", None)
            };
            let mut item = point(1, "local", "Fixes not pushed", owner, act);
            if act.is_some() {
                item["again"] = press(
                    "pr-push",
                    PUSH,
                    "PR Watch pushes the staged fixes to the PR now",
                );
            }
            found.push(item);
        }
        if pic.teammate_comments > 0 {
            found.push(counted(
                point(
                    2,
                    "comments",
                    &format!("{} open", plural(pic.teammate_comments, "comment")),
                    &fixer,
                    Some("Send to my session"),
                ),
                pic.teammate_comments,
            ));
        }
        let changes = self.card.items.changes_alone();
        if changes > 0 {
            let say = format!("{} handed", plural(changes, "change"));
            found.push(counted(point(9, "change", &say, &fixer, None), changes));
        }
        found.extend(self.wait_points());
        found.extend(self.question_points());
        if pic.checks.failing > 0 {
            if pic.checks.rows.is_empty() {
                let say = plural(pic.checks.failing, "required check failing");
                found.push(point(6, "failing", &say, &fixer, None));
            } else {
                for row in &pic.checks.rows {
                    let act = presses::rerun(pic, row).is_ok().then_some("Re-run");
                    found.push(point(
                        6,
                        "failing",
                        &format!("{} failed", row.name),
                        &fixer,
                        act,
                    ));
                }
            }
        } else if pic.checks.pending > 0 {
            found.push(counted(
                point(6, "running", "Required checks run", "GitHub", None),
                pic.checks.pending,
            ));
        }
        if pic.main_diff.conflicts || pic.main_diff.behind_main {
            let (kind, say) = if pic.main_diff.conflicts {
                let base = if pic.base.is_empty() {
                    "main"
                } else {
                    &pic.base
                };
                ("conflict", format!("Conflicts with {base}"))
            } else {
                ("behind", "Behind main".to_string())
            };
            let act = presses::rebase_now(self.card.state, pic)
                .is_ok()
                .then_some("Rebase now");
            found.push(point(6, kind, &say, &owner, act));
        }
        found.extend(self.refused_point());
        let blocked = [
            (checkouts::FIX_STOPPED, "fix"),
            (checkouts::REBASE_STOPPED, "rebase"),
        ]
        .into_iter()
        .find(|(start, _)| self.card.why.starts_with(start));
        if let (true, Some((_, what)), true) = (
            self.card.state == Pr::YourCall,
            blocked,
            self.card.why.contains(checkouts::UNSAVED),
        ) {
            let mut item = plain(7, "calls", &checkouts::leftovers_block(what), "you");
            item["act"] = json!(checkouts::LEFTOVERS_ACT);
            found.push(item);
        } else if self.card.state.needs_your_call() || self.card.items.finding_for_you() {
            let call = self.call_point();
            if changes == 0 || call["say"] != BARE_CALL {
                found.push(call);
            }
        }
        found
    }

    fn refused_point(&self) -> Option<Value> {
        if self.card.state != Pr::MergeRefused {
            return None;
        }
        let why = self.card.merge.refused.as_str();
        if !self.card.merge.refused_yours {
            let say = if why.is_empty() {
                "Not merged · tried again at the next check".to_string()
            } else {
                format!("Not merged: {why} · tried again at the next check")
            };
            return Some(plain(7, "merge", &say, "GitHub"));
        }
        let say = if why.is_empty() {
            "Merge refused".to_string()
        } else {
            format!("Merge refused: {why}")
        };
        let mut item = point(7, "merge", &say, "you", Some(MERGE_AGAIN));
        item["again"] = press(
            "merge-again",
            MERGE_AGAIN,
            "PR Watch tries the merge again now",
        );
        Some(item)
    }

    fn merge_point(&self) -> Option<Value> {
        let missing = self
            .card
            .missing
            .iter()
            .find(|missing| **missing != Missing::Mergeable)?;
        let mover = self.card.owner_name();
        let (number, owner) = match missing {
            Missing::Blocked(_) | Missing::FirstCheck(_) | Missing::NotReadWhole(_) => {
                (6, "GitHub")
            }
            Missing::Compare | Missing::Main | Missing::Behind | Missing::Draft => (6, "PR Watch"),
            Missing::Base(_) | Missing::Held(_) => (4, "you"),
            Missing::Findings(_) => (1, "the review"),
            Missing::ChangeAsked => (9, mover.as_str()),
            Missing::PrivateReview
            | Missing::Push
            | Missing::Comments(_)
            | Missing::Reader(_)
            | Missing::ChangesRequested
            | Missing::Approval
            | Missing::NewApproval
            | Missing::Conflicts
            | Missing::CheckFailed
            | Missing::Checks
            | Missing::Mergeable => (6, mover.as_str()),
        };
        let say = capital(&MergeLine::words(missing));
        Some(plain(number, "merge", &say, owner))
    }

    fn call_point(&self) -> Value {
        if let Some(item) = self.session_call_point() {
            return item;
        }
        let reason = call::reason(&self.card.why);
        if self.card.state != Pr::YourCall || reason.is_empty() {
            return plain(7, "calls", BARE_CALL, "you");
        }
        let mut item = plain(7, "calls", &Self::call_say(self.card, reason), "you");
        if reason != self.card.why {
            item["words"] = json!(self.card.why);
        }
        if let Some(link) = self.open_comment() {
            item["link"] = link;
        }
        item
    }

    fn call_say(card: &Card, reason: &str) -> String {
        if reason.contains(call::ENDED_FIXES) {
            let count = (!card.ended_fixes.is_empty())
                .then_some(tally(card.ended_fixes.len()))
                .or(card.fix_starts);
            return match count {
                Some(count) => format!("{} ended", plural(count, "fix session")),
                None => "Fix sessions ended".to_string(),
            };
        }
        let written = reason.split_once(" done: ").and_then(|(id, outcome)| {
            let job = Job::of_id(id)?;
            Some(format!(
                "The {} session handed it to you: {outcome}",
                job.kind()
            ))
        });
        written.unwrap_or_else(|| {
            let line: String = reason
                .lines()
                .next()
                .unwrap_or_default()
                .chars()
                .take(CALL_CHARS)
                .collect();
            capital(&line)
        })
    }

    fn session_call_point(&self) -> Option<Value> {
        let (job, call) = self.card.session_call()?;
        let pic = &self.card.pic;
        let say = if job == Job::Conflict {
            format!(
                "The conflict session could not settle the conflict with {}",
                if pic.base.is_empty() {
                    "main"
                } else {
                    &pic.base
                }
            )
        } else {
            let names: Vec<&str> = pic
                .checks
                .rows
                .iter()
                .map(|row| row.name.as_str())
                .collect();
            format!(
                "The check session could not fix {}",
                if names.is_empty() {
                    "the check".to_string()
                } else {
                    names.join(", ")
                }
            )
        };
        let mut item = plain(7, SESSION_CALL, &say, "you");
        item["words"] = json!(call.why);
        item["again"] = if job == Job::Check {
            press(
                "check-again",
                "Try the fix again",
                "PR Watch takes up the check session again in its own conversation",
            )
        } else {
            Value::Null
        };
        Some(item)
    }

    fn open_comment(&self) -> Option<Value> {
        let first = self
            .card
            .pic
            .threads
            .iter()
            .filter(|thread| thread.open())
            .find(|thread| !thread.url.is_empty())?;
        let who = if first.name.is_empty() {
            &first.by
        } else {
            &first.name
        };
        let more = self
            .card
            .pic
            .threads
            .iter()
            .filter(|thread| thread.open())
            .count()
            .saturating_sub(1);
        let text = match more {
            0 => format!("{who}'s comment"),
            n => format!("{who}'s comment and {n} more"),
        };
        Some(json!({"text": text, "url": first.url}))
    }

    pub(crate) fn nothing_left(&self) -> bool {
        self.missing_points().is_empty()
    }

    pub(crate) fn json(&self) -> Value {
        let mut missing = self.missing_points();
        let approved = self.card.pic.approved();
        if missing.is_empty() && approved {
            missing.extend(self.merge_point());
        }
        let mut items = missing.clone();
        let mut said = Value::Null;
        if !approved {
            let asks = Asks::of(self.card);
            let people = asks.people();
            let since = asks.since(&people);
            said = json!({"say": asks.say(), "asked": people});
            items.push(json!({
                "point": 0, "kind": "approval", "say": said["say"], "owner": "a teammate",
                "asked": said["asked"], "since": since.map(clock::stamp),
            }));
        }
        let mut line = line(&items);
        if line["state"] == "review" {
            line["say"] = said["say"].clone();
            line["asked"] = said["asked"].clone();
        }
        let mut heads: Vec<String> = self.card.fix_fault.iter().cloned().collect();
        if self.card.pic.reviewed() {
            heads.extend(self.card.review.heads_up.iter().cloned());
        }
        json!({"ready": missing.is_empty(), "approval": approved, "missing": missing, "line": line, "headsUp": heads})
    }
}

#[cfg(test)]
#[path = "tests/ready.rs"]
mod tests;
