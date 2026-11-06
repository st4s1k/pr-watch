//! What an owner's done says. Each kind of job has its own outcomes; a word names one of them.

macro_rules! outcomes {
    ($name:ident { $($variant:ident = $kind:literal $word:literal),+ $(,)? }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $name {
            $($variant),+
        }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$variant),+];

            /// The kind of job this outcome ends.
            pub fn kind(self) -> &'static str {
                match self {
                    $($name::$variant => $kind),+
                }
            }

            pub fn word(self) -> &'static str {
                match self {
                    $($name::$variant => $word),+
                }
            }

            /// The outcome a job of `kind` ends with when it says `word`.
            pub fn parse(kind: &str, word: &str) -> Option<$name> {
                Self::ALL
                    .iter()
                    .copied()
                    .find(|outcome| outcome.kind() == kind && outcome.word() == word)
            }
        }
    };
}

outcomes!(Outcome {
    ReviewFindings = "review" "findings",
    ReviewNothing = "review" "nothing",
    FixStaged = "fix" "fixes_staged",
    FixNothing = "fix" "nothing_to_fix",
    FixYourCall = "fix" "your_call",
    Pushed = "push" "pushed",
    LeaseLost = "push" "lease_lost",
    PushRefused = "push" "push_refused",
    Rebased = "rebase" "rebased",
    RebaseConflict = "rebase" "conflict",
    RebaseYourCall = "rebase" "your_call",
    RebaseLeaseLost = "rebase" "lease_lost",
    Solved = "conflict" "solved",
    ConflictYourCall = "conflict" "your_call",
    ConflictLeaseLost = "conflict" "lease_lost",
    CheckFixStaged = "check" "fix_staged",
    CheckTold = "check" "told_you",
    Merged = "merge" "merged",
    MergeRefused = "merge" "refused",
    BuildStaged = "build" "fixes_staged",
    BuildYourCall = "build" "your_call",
});
