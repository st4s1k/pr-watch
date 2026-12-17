use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::Failure;

use crate::missing::Missing;
use crate::picture::Picture;
use crate::pr::Pr;

pub const LAST_FACT: &str = "last_fact";
pub const BEFORE_FACT: &str = "before_fact";
pub const CALLED_FOR: &str = "called_for";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fact {
    Merged,
    Closed,
    Conflicts,
    StagedUnread,
    StagedHeld,
    StagedPush,
    Unsure,
    Behind,
    ChangeAsked,
    ChecksRed,
    Answered,
    Findings,
    Unreviewed,
    ChecksRunning,
    ReadyToMerge,
    ReadyToMergeHeld,
    WaitsForApproval,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Take,
    Owner,
    Yours,
    Wait,
    Twice,
}

impl Answer {
    pub fn moves(self) -> bool {
        matches!(self, Answer::Take | Answer::Twice)
    }
}

impl Fact {
    pub const ALL: [Fact; 17] = [
        Fact::Merged,
        Fact::Closed,
        Fact::Conflicts,
        Fact::StagedUnread,
        Fact::StagedHeld,
        Fact::StagedPush,
        Fact::Unsure,
        Fact::Behind,
        Fact::ChangeAsked,
        Fact::ChecksRed,
        Fact::Answered,
        Fact::Findings,
        Fact::Unreviewed,
        Fact::ChecksRunning,
        Fact::ReadyToMerge,
        Fact::ReadyToMergeHeld,
        Fact::WaitsForApproval,
    ];

    pub fn first(picture: &Picture) -> Fact {
        if picture.sure() {
            Fact::known(picture)
        } else {
            Fact::Unsure
        }
    }

    pub(crate) fn known(p: &Picture) -> Fact {
        if p.merged {
            return Fact::Merged;
        }
        if p.closed {
            return Fact::Closed;
        }
        if !p.mine {
            return if p.pass.active && !p.reviewed() {
                Fact::Unreviewed
            } else if p.checks_pending() {
                Fact::ChecksRunning
            } else {
                Fact::WaitsForApproval
            };
        }
        if p.main_diff.conflicts {
            Fact::Conflicts
        } else if p.staged.fixes {
            if p.staged.unread {
                Fact::StagedUnread
            } else if p.staged.hold_push {
                Fact::StagedHeld
            } else {
                Fact::StagedPush
            }
        } else if p.main_diff.behind_main {
            Fact::Behind
        } else if p.talk.change_asked {
            Fact::ChangeAsked
        } else if p.checks.failing > 0 && !p.check_flags.rerun_due && !p.check_flags.main_red {
            Fact::ChecksRed
        } else if p.talk.debate_unread {
            Fact::Answered
        } else if p.findings > 0 || p.teammate_comments > 0 || p.handed > 0 {
            Fact::Findings
        } else if !p.reviewed() && (p.pass.active || p.pass.coming) {
            Fact::Unreviewed
        } else if p.checks_pending() {
            Fact::ChecksRunning
        } else {
            match Missing::of(p).first() {
                Some(missing) => missing.fact(),
                None if p.merge_flags.hold => Fact::ReadyToMergeHeld,
                None => Fact::ReadyToMerge,
            }
        }
    }

    pub fn is_gone(self, noted: Fact) -> bool {
        self != Fact::Unsure && self != noted
    }

    pub fn awaits_second_check(self, p: &Picture) -> bool {
        matches!(self, Fact::Conflicts | Fact::Behind) && p.last_fact != Some(self)
    }

    pub fn parse(word: &str) -> Option<Fact> {
        Fact::ALL
            .into_iter()
            .find(|fact| format!("{fact:?}") == word)
    }

    pub fn noted(conn: &Db, kind: &str, key: &str, since: i64) -> Result<Option<Fact>, Failure> {
        let kept = keep::Keep::on(conn).note_get(kind, key)?;
        Ok(kept.and_then(|note| {
            let (at, word) = note.split_once(' ')?;
            (at.parse() == Ok(since))
                .then(|| Fact::parse(word))
                .flatten()
        }))
    }

    pub fn checked(self, conn: &Db, key: &str, since: i64) -> Result<Option<Fact>, Failure> {
        let before = Fact::noted(conn, LAST_FACT, key, since)?;
        match before {
            Some(fact) => fact.note(conn, BEFORE_FACT, key, since)?,
            None => keep::Keep::on(conn).note_del(BEFORE_FACT, key)?,
        }
        self.note(conn, LAST_FACT, key, since)?;
        Ok(before)
    }

    pub fn note(self, conn: &Db, kind: &str, key: &str, since: i64) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(kind, key, &format!("{since} {self:?}"))
    }

    pub fn state(self) -> Pr {
        match self {
            Fact::Merged => Pr::Merged,
            Fact::Closed => Pr::Closed,
            Fact::Conflicts => Pr::ConflictsWithMain,
            Fact::StagedUnread | Fact::Answered | Fact::Unreviewed => Pr::InReview,
            Fact::StagedHeld => Pr::Staged,
            Fact::StagedPush => Pr::Pushing,
            Fact::Behind => Pr::BehindMain,
            Fact::ChangeAsked => Pr::Reworking,
            Fact::ChecksRed => Pr::CheckFailing,
            Fact::Findings => Pr::Fixing,
            Fact::ChecksRunning => Pr::ChecksRunning,
            Fact::ReadyToMerge => Pr::Merging,
            Fact::ReadyToMergeHeld => Pr::ReadyToMerge,
            Fact::Unsure | Fact::WaitsForApproval => Pr::WaitsForApproval,
        }
    }
}

#[cfg(test)]
#[path = "tests/fact.rs"]
mod tests;
