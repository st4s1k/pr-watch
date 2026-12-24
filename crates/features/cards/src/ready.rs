use serde_json::Value;

use prw_store::checkouts;
use prw_types::capital::capital;
use prw_types::clock;

use prw_pr::call;
use prw_pr::jobs::Job;
use prw_pr::missing::Missing;
use prw_pr::pr::Pr;
use prw_pr::presses;

use crate::asks::Asks;
use crate::card::Card;
use crate::mergeline::MergeLine;
pub use crate::readystate::{
    ReadyAgain, ReadyKind, ReadyLine, ReadyLineState, ReadyLink, ReadyOwner, ReadyPoint,
    ReadyPress, ReadyState,
};

pub(crate) fn tally(len: usize) -> u32 {
    u32::try_from(len).unwrap_or(u32::MAX)
}

pub(crate) fn plural(count: u32, one: &str) -> String {
    format!("{count} {one}{}", if count == 1 { "" } else { "s" })
}

fn plain(number: u32, kind: ReadyKind, say: String, owner: ReadyOwner) -> ReadyPoint {
    ReadyPoint {
        point: number,
        kind,
        say,
        owner,
        act: None,
        n: None,
        again: ReadyAgain::None,
        words: None,
        link: None,
        asked: None,
        since: None,
        ac: None,
        short: None,
    }
}

fn point(
    number: u32,
    kind: ReadyKind,
    say: &str,
    owner: ReadyOwner,
    act: Option<&str>,
) -> ReadyPoint {
    let label = format!("{say} · {}", owner.as_str());
    let mut item = plain(number, kind, label, owner);
    item.act = act.map(str::to_string);
    item
}

fn counted(mut item: ReadyPoint, rows: u32) -> ReadyPoint {
    item.n = Some(rows);
    item
}

const MERGE_AGAIN: &str = "Try the merge again";
const MARK_READY: &str = "Mark it ready on GitHub";
const PUSH: &str = "Push";
const CALL_CHARS: usize = 300;
const BARE_CALL: &str = "Waits for your call · you";

fn press(word: &'static str, words: &'static str, tip: &'static str) -> ReadyAgain {
    ReadyAgain::Press(ReadyPress { word, words, tip })
}

fn line(items: Vec<ReadyPoint>) -> ReadyLine {
    let only_approval = items.iter().all(|item| {
        matches!(
            item.kind,
            ReadyKind::Approval | ReadyKind::Running | ReadyKind::TeammateReviewing
        )
    }) && items.iter().any(|item| {
        matches!(
            item.kind,
            ReadyKind::Approval | ReadyKind::TeammateReviewing
        )
    });
    let state = if items.is_empty() {
        ReadyLineState::Ready
    } else if only_approval {
        ReadyLineState::Review
    } else {
        ReadyLineState::Not
    };
    let left = items
        .iter()
        .map(|item| u64::from(item.n.unwrap_or(1)))
        .sum();
    let checks = items.iter().any(|item| item.kind == ReadyKind::Running);
    ReadyLine {
        state,
        left,
        checks,
        items,
        say: None,
        asked: None,
    }
}

pub struct Ready<'a> {
    card: &'a Card,
    solver: Option<&'a str>,
}

impl<'a> Ready<'a> {
    pub fn new(card: &'a Card) -> Self {
        Self { card, solver: None }
    }

    #[must_use]
    pub fn with_solver(mut self, solver: Option<&'a str>) -> Self {
        self.solver = solver;
        self
    }

    fn wait_points(&self) -> Vec<ReadyPoint> {
        let mut found = Vec::new();
        for lock in self.card.pic.teammate_locks() {
            let kind = if lock.stopped {
                ReadyKind::TeammateStopped
            } else {
                ReadyKind::TeammateReviewing
            };
            found.push(plain(0, kind, lock.wait_text(), ReadyOwner::of(&lock.by)));
        }
        for login in self.card.readers() {
            let say = format!("Waits for {login} to read your reply");
            found.push(plain(2, ReadyKind::Readers, say, ReadyOwner::of(login)));
        }
        if self.card.pic.your_draft()
            || (self.card.pic.flags.draft && self.card.state == Pr::YourCall)
        {
            let mut item = point(
                4,
                ReadyKind::Draft,
                "It is a draft",
                ReadyOwner::You,
                Some(MARK_READY),
            );
            item.again = press(
                "pr-ready",
                MARK_READY,
                "PR Watch marks the draft ready for review on GitHub now",
            );
            found.push(item);
        }
        if let Some(held) = &self.card.merge.held {
            match (&held.mark, &held.after) {
                (Some(mark), _) if held.yours => {
                    let mut go = plain(4, ReadyKind::Go, "Your go".into(), ReadyOwner::You);
                    go.act = Some(if mark.what.is_empty() {
                        "Clear".into()
                    } else {
                        mark.what.clone()
                    });
                    found.push(go);
                }
                (Some(mark), _) => found.push(plain(
                    4,
                    ReadyKind::Wait,
                    format!("Waits for {}", mark.who),
                    ReadyOwner::of(&mark.who),
                )),
                (None, Some(other)) if held.text.contains("closed unmerged") => {
                    found.push(point(
                        4,
                        ReadyKind::AfterClosed,
                        &format!("{other} closed unmerged"),
                        ReadyOwner::You,
                        Some("Clear"),
                    ));
                }
                (None, Some(other)) => {
                    found.push(plain(
                        4,
                        ReadyKind::After,
                        format!("Waits for {other} to merge"),
                        ReadyOwner::of(other),
                    ));
                }
                (None, None) => {}
            }
        }
        if self.card.pic.base_pr.get() > 0 {
            let under = format!("#{}", self.card.pic.base_pr);
            found.push(plain(
                4,
                ReadyKind::Base,
                format!("Waits for {under} to merge"),
                ReadyOwner::Named(under),
            ));
        }
        found
    }

    fn question_points(&self) -> Option<ReadyPoint> {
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
            let joined = roles.join(", ");
            plain(
                5,
                ReadyKind::Questions,
                format!("{say} · {joined}"),
                ReadyOwner::Named(joined),
            )
        })
    }

    fn review_points(&self, fixer: &ReadyOwner, found: &mut Vec<ReadyPoint>) {
        let pic = &self.card.pic;
        if self.card.review.waits() {
            found.push(plain(
                1,
                ReadyKind::Reviewing,
                "Private review runs".into(),
                ReadyOwner::TheReview,
            ));
        } else if !pic.reviewed() && self.card.review.by_itself {
            found.push(plain(
                1,
                ReadyKind::Unreviewed,
                "No private review of this head".into(),
                ReadyOwner::TheReview,
            ));
        } else if self.card.open_findings() > 0 {
            found.push(counted(
                point(
                    1,
                    ReadyKind::Findings,
                    &plural(self.card.open_findings(), "finding"),
                    fixer.clone(),
                    Some("Send to my session"),
                ),
                self.card.open_findings(),
            ));
        }
        if !self.card.review.lock_live && pic.reviewed() && self.card.state == Pr::Staged {
            let (who, act) = if pic.staged.hold_push {
                (ReadyOwner::You, Some(PUSH))
            } else {
                (ReadyOwner::PrWatch, None)
            };
            let mut item = point(1, ReadyKind::Local, "Fixes not pushed", who, act);
            if act.is_some() {
                item.again = press(
                    "pr-push",
                    PUSH,
                    "PR Watch pushes the staged fixes to the PR now",
                );
            }
            found.push(item);
        }
    }

    fn check_and_diff_points(&self, owner: &str, fixer: &ReadyOwner, found: &mut Vec<ReadyPoint>) {
        let pic = &self.card.pic;
        if pic.checks.failing > 0 {
            if pic.checks.rows.is_empty() {
                let say = plural(pic.checks.failing, "required check failing");
                found.push(point(6, ReadyKind::Failing, &say, fixer.clone(), None));
            } else {
                for row in &pic.checks.rows {
                    let act = presses::rerun(pic, row).is_ok().then_some("Re-run");
                    found.push(point(
                        6,
                        ReadyKind::Failing,
                        &format!("{} failed", row.name),
                        fixer.clone(),
                        act,
                    ));
                }
            }
        } else if pic.checks.pending > 0 {
            found.push(counted(
                point(
                    6,
                    ReadyKind::Running,
                    "Required checks run",
                    ReadyOwner::GitHub,
                    None,
                ),
                pic.checks.pending,
            ));
        }
        if pic.main_diff.conflicts || pic.main_diff.behind_main {
            let (kind, say, who) = if pic.main_diff.conflicts {
                let base = if pic.base.is_empty() {
                    "main"
                } else {
                    &pic.base
                };
                let who = self.solver.unwrap_or(owner);
                (
                    ReadyKind::Conflict,
                    format!("Conflicts with {base}"),
                    ReadyOwner::of(who),
                )
            } else {
                (
                    ReadyKind::Behind,
                    "Behind main".to_string(),
                    ReadyOwner::of(owner),
                )
            };
            let act = presses::rebase_now(self.card.state, pic)
                .is_ok()
                .then_some("Rebase now");
            found.push(point(6, kind, &say, who, act));
        }
    }

    fn missing_points(&self) -> Vec<ReadyPoint> {
        let (pic, owner) = (&self.card.pic, self.card.owner_name());
        let fixer = if self.card.state == Pr::YourCall || !self.card.auto_fix {
            ReadyOwner::You
        } else {
            ReadyOwner::of(&owner)
        };
        let mut found = Vec::new();
        self.review_points(&fixer, &mut found);
        if pic.teammate_comments > 0 {
            found.push(counted(
                point(
                    2,
                    ReadyKind::Comments,
                    &format!("{} open", plural(pic.teammate_comments, "comment")),
                    fixer.clone(),
                    Some("Send to my session"),
                ),
                pic.teammate_comments,
            ));
        }
        let changes = self.card.items.changes_alone();
        if changes > 0 {
            let say = format!("{} handed", plural(changes, "change"));
            found.push(counted(
                point(9, ReadyKind::Change, &say, fixer.clone(), None),
                changes,
            ));
        }
        found.extend(self.wait_points());
        found.extend(self.question_points());
        self.check_and_diff_points(&owner, &fixer, &mut found);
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
            let mut item = plain(
                7,
                ReadyKind::Calls,
                checkouts::leftovers_block(what),
                ReadyOwner::You,
            );
            item.act = Some(checkouts::LEFTOVERS_ACT.into());
            found.push(item);
        } else if self.card.state.needs_your_call() || self.card.items.finding_for_you() {
            let call = self.call_point();
            if changes == 0 || call.say != BARE_CALL {
                found.push(call);
            }
        }
        found
    }

    fn refused_point(&self) -> Option<ReadyPoint> {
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
            return Some(plain(7, ReadyKind::Merge, say, ReadyOwner::GitHub));
        }
        let say = if why.is_empty() {
            "Merge refused".to_string()
        } else {
            format!("Merge refused: {why}")
        };
        let mut item = point(
            7,
            ReadyKind::Merge,
            &say,
            ReadyOwner::You,
            Some(MERGE_AGAIN),
        );
        item.again = press(
            "merge-again",
            MERGE_AGAIN,
            "PR Watch tries the merge again now",
        );
        Some(item)
    }

    fn merge_point(&self) -> Option<ReadyPoint> {
        let missing = self
            .card
            .missing
            .iter()
            .find(|missing| **missing != Missing::Mergeable)?;
        let mover = self.card.owner_name();
        let (number, owner) = match missing {
            Missing::Blocked(_) | Missing::FirstCheck(_) | Missing::NotReadWhole(_) => {
                (6, ReadyOwner::GitHub)
            }
            Missing::Compare | Missing::Main | Missing::Behind | Missing::Draft => {
                (6, ReadyOwner::PrWatch)
            }
            Missing::Base(_) | Missing::Held(_) => (4, ReadyOwner::You),
            Missing::Findings(_) => (1, ReadyOwner::TheReview),
            Missing::ChangeAsked => (9, ReadyOwner::of(&mover)),
            Missing::PrivateReview
            | Missing::Push
            | Missing::Comments(_)
            | Missing::Reader(_)
            | Missing::ChangesRequested
            | Missing::TeammateReviewing(_)
            | Missing::TeammateStopped(_)
            | Missing::Approval
            | Missing::NewApproval
            | Missing::Conflicts
            | Missing::CheckFailed
            | Missing::Checks
            | Missing::Mergeable => (6, ReadyOwner::of(&mover)),
        };
        let say = capital(&MergeLine::words(missing));
        Some(plain(number, ReadyKind::Merge, say, owner))
    }

    fn call_point(&self) -> ReadyPoint {
        if let Some(item) = self.session_call_point() {
            return item;
        }
        let reason = call::reason(&self.card.why);
        if self.card.state != Pr::YourCall || reason.is_empty() {
            return plain(7, ReadyKind::Calls, BARE_CALL.into(), ReadyOwner::You);
        }
        let mut item = plain(
            7,
            ReadyKind::Calls,
            Self::call_say(self.card, reason),
            ReadyOwner::You,
        );
        if reason != self.card.why {
            item.words = Some(self.card.why.clone());
        }
        item.link = self.open_comment();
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

    fn session_call_point(&self) -> Option<ReadyPoint> {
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
        let mut item = plain(7, ReadyKind::SessionCall, say, ReadyOwner::You);
        item.words = Some(call.why.clone());
        item.again = if job == Job::Check {
            press(
                "check-again",
                "Try the fix again",
                "PR Watch takes up the check session again in its own conversation",
            )
        } else {
            ReadyAgain::Null
        };
        Some(item)
    }

    fn open_comment(&self) -> Option<ReadyLink> {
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
        Some(ReadyLink {
            text,
            url: first.url.clone(),
        })
    }

    pub fn nothing_left(&self) -> bool {
        self.missing_points().is_empty()
    }

    pub fn build(&self) -> ReadyState {
        let mut missing = self.missing_points();
        let approved = self.card.pic.approved();
        if missing.is_empty() && approved {
            missing.extend(self.merge_point());
        }
        let mut items = missing.clone();
        let mut said_review: Option<(String, Vec<String>)> = None;
        if !approved {
            let asks = Asks::of(self.card);
            let people = asks.people();
            let since = asks.since(&people).map(clock::stamp);
            let say = asks.say();
            let mut approval = plain(0, ReadyKind::Approval, say.clone(), ReadyOwner::Teammate);
            approval.asked = Some(people.clone());
            approval.since = Some(since);
            items.push(approval);
            said_review = Some((say, people));
        }
        let mut ready_line = line(items);
        if ready_line.state == ReadyLineState::Review {
            let reviewing = ready_line
                .items
                .iter()
                .find(|item| item.kind == ReadyKind::TeammateReviewing)
                .map(|item| item.say.clone());
            if let Some((say, asked)) = said_review {
                ready_line.say = Some(reviewing.unwrap_or(say));
                ready_line.asked = Some(asked);
            } else if let Some(say) = reviewing {
                ready_line.say = Some(say);
            }
        }
        let mut heads_up: Vec<String> = self.card.fix_fault.iter().cloned().collect();
        if self.card.pic.reviewed() {
            heads_up.extend(self.card.review.heads_up.iter().cloned());
        }
        ReadyState {
            ready: missing.is_empty(),
            approval: approved,
            missing,
            line: ready_line,
            heads_up,
        }
    }

    pub fn json(&self) -> Value {
        self.build().json()
    }
}

#[cfg(test)]
#[path = "tests/ready.rs"]
mod tests;
