//! What a job is, in one place: its kind (its id starts with it), the state it runs in, and the outcomes it can end
//! with. An enum, not a trait: the eight jobs differ only by this data, so a table of methods says it in less code.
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

    /// The word that starts the job's id, stored and logged.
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

    /// The state this job runs in.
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

    /// What the job can end with.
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

    /// The job a state runs; None: the state runs none.
    pub fn of(state: Pr) -> Option<Job> {
        Self::ALL.into_iter().find(|job| job.state() == state)
    }

    /// The kind of job a state runs, as text; None: the state runs none.
    pub fn kind_in(state: Pr) -> Option<&'static str> {
        Self::of(state).map(Job::kind)
    }

    /// The job whose id starts with `kind`.
    pub fn parse(kind: &str) -> Option<Job> {
        Self::ALL.into_iter().find(|job| job.kind() == kind)
    }

    /// The job an id names: its kind starts it.
    pub fn of_id(id: &str) -> Option<Job> {
        Self::parse(id.split('-').next().unwrap_or(id))
    }

    /// Who made the call a PR in Your call holds: the id of its move's why starts with the job; only the check
    /// session and the conflict session make one.
    pub fn of_call(why: &str) -> Option<Job> {
        Self::of_id(why.split(' ').next()?).filter(|job| matches!(job, Job::Check | Job::Conflict))
    }

    /// The outcome this job ends with when it says `word`.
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
