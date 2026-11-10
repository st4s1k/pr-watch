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

    /// The outcome this job ends with when it says `word`.
    pub fn outcome(self, word: &str) -> Option<Outcome> {
        self.outcomes()
            .iter()
            .copied()
            .find(|outcome| outcome.word() == word)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_outcome_belongs_to_exactly_one_job() {
        for outcome in Outcome::ALL {
            let owners = Job::ALL
                .iter()
                .filter(|job| job.outcomes().contains(outcome))
                .count();
            assert_eq!(owners, 1, "{outcome:?}");
        }
    }

    #[test]
    fn every_job_has_a_state_and_a_kind_of_its_own() {
        for job in Job::ALL {
            assert_eq!(Job::of(job.state()), Some(job));
            assert_eq!(Job::parse(job.kind()), Some(job));
            assert!(!job.outcomes().is_empty(), "{job:?}");
        }
    }

    #[test]
    fn the_kind_of_each_state_is_what_it_was() {
        let old = [
            (Pr::InReview, Some("review")),
            (Pr::Fixing, Some("fix")),
            (Pr::Pushing, Some("push")),
            (Pr::BehindMain, Some("rebase")),
            (Pr::ConflictsWithMain, Some("conflict")),
            (Pr::CheckFailing, Some("check")),
            (Pr::Reworking, Some("build")),
            (Pr::Merging, Some("merge")),
            (Pr::Draft, None),
            (Pr::WaitsForGitHub, None),
            (Pr::Staged, None),
            (Pr::YourCall, None),
            (Pr::Held, None),
            (Pr::MergeRefused, None),
            (Pr::Merged, None),
            (Pr::Closed, None),
        ];
        assert_eq!(old.len(), Pr::ALL.len());
        for (state, kind) in old {
            assert_eq!(Job::kind_in(state), kind, "{state:?}");
        }
    }

    #[test]
    fn the_words_of_each_outcome_are_what_they_were() {
        let old = [
            ("review", "findings", Outcome::ReviewFindings),
            ("review", "nothing", Outcome::ReviewNothing),
            ("fix", "fixes_staged", Outcome::FixStaged),
            ("fix", "nothing_to_fix", Outcome::FixNothing),
            ("fix", "your_call", Outcome::FixYourCall),
            ("push", "pushed", Outcome::Pushed),
            ("push", "lease_lost", Outcome::LeaseLost),
            ("push", "push_refused", Outcome::PushRefused),
            ("rebase", "rebased", Outcome::Rebased),
            ("rebase", "conflict", Outcome::RebaseConflict),
            ("rebase", "your_call", Outcome::RebaseYourCall),
            ("rebase", "lease_lost", Outcome::RebaseLeaseLost),
            ("conflict", "solved", Outcome::Solved),
            ("conflict", "your_call", Outcome::ConflictYourCall),
            ("conflict", "lease_lost", Outcome::ConflictLeaseLost),
            ("check", "fix_staged", Outcome::CheckFixStaged),
            ("check", "told_you", Outcome::CheckTold),
            ("merge", "merged", Outcome::Merged),
            ("merge", "refused", Outcome::MergeRefused),
            ("build", "fixes_staged", Outcome::BuildStaged),
            ("build", "your_call", Outcome::BuildYourCall),
        ];
        assert_eq!(old.len(), Outcome::ALL.len());
        for (kind, word, outcome) in old {
            let job = Job::parse(kind).unwrap();
            assert_eq!(job.outcome(word), Some(outcome), "{kind} {word}");
        }
    }
}
