use crate::outcome::Outcome;
use crate::pr::Pr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    Review,
    Fix,
    Push,
    Rebase,
    Conflict,
    Check,
    Build,
    Merge,
}

impl Job {
    pub const ALL: [Job; 8] = [
        Job::Review,
        Job::Fix,
        Job::Push,
        Job::Rebase,
        Job::Conflict,
        Job::Check,
        Job::Build,
        Job::Merge,
    ];

    pub fn kind(self) -> &'static str {
        match self {
            Job::Review => "review",
            Job::Fix => "fix",
            Job::Push => "push",
            Job::Rebase => "rebase",
            Job::Conflict => "conflict",
            Job::Check => "check",
            Job::Build => "build",
            Job::Merge => "merge",
        }
    }

    pub fn state(self) -> Pr {
        match self {
            Job::Review => Pr::InReview,
            Job::Fix => Pr::Fixing,
            Job::Push => Pr::Pushing,
            Job::Rebase => Pr::BehindMain,
            Job::Conflict => Pr::ConflictsWithMain,
            Job::Check => Pr::CheckFailing,
            Job::Build => Pr::Reworking,
            Job::Merge => Pr::Merging,
        }
    }

    pub fn outcomes(self) -> &'static [Outcome] {
        match self {
            Job::Review => &[Outcome::ReviewFindings, Outcome::ReviewNothing],
            Job::Fix => &[
                Outcome::FixStaged,
                Outcome::FixNothing,
                Outcome::FixYourCall,
            ],
            Job::Push => &[Outcome::Pushed, Outcome::LeaseLost, Outcome::PushRefused],
            Job::Rebase => &[
                Outcome::Rebased,
                Outcome::RebaseConflict,
                Outcome::RebaseYourCall,
                Outcome::RebaseLeaseLost,
            ],
            Job::Conflict => &[
                Outcome::Solved,
                Outcome::ConflictYourCall,
                Outcome::ConflictLeaseLost,
            ],
            Job::Check => &[Outcome::CheckFixStaged, Outcome::CheckTold],
            Job::Build => &[Outcome::BuildStaged, Outcome::BuildYourCall],
            Job::Merge => &[Outcome::Merged, Outcome::MergeRefused],
        }
    }

    pub fn of(state: Pr) -> Option<Job> {
        Self::ALL.into_iter().find(|job| job.state() == state)
    }

    pub fn kind_in(state: Pr) -> Option<&'static str> {
        Self::of(state).map(Job::kind)
    }

    pub fn parse(kind: &str) -> Option<Job> {
        Self::ALL.into_iter().find(|job| job.kind() == kind)
    }

    pub fn of_id(id: &str) -> Option<Job> {
        Self::parse(id.split('-').next().unwrap_or(id))
    }

    pub fn of_call(why: &str) -> Option<Job> {
        Self::of_id(why.split(' ').next()?).filter(|job| matches!(job, Job::Check | Job::Conflict))
    }

    pub fn outcome(self, word: &str) -> Option<Outcome> {
        self.outcomes()
            .iter()
            .copied()
            .find(|outcome| outcome.word() == word)
    }
}

#[cfg(test)]
#[path = "tests/jobs.rs"]
mod tests;
