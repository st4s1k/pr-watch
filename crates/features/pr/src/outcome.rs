//! What an owner's done says. Each job lists its own outcomes (`Job::outcomes`); a word names one of them.

macro_rules! outcomes {
    ($name:ident { $($variant:ident = $word:literal),+ $(,)? }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $name {
            $($variant),+
        }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$variant),+];

            pub fn word(self) -> &'static str {
                match self {
                    $($name::$variant => $word),+
                }
            }
        }
    };
}

outcomes!(Outcome {
    ReviewFindings = "findings",
    ReviewNothing = "nothing",
    FixStaged = "fixes_staged",
    FixNothing = "nothing_to_fix",
    FixYourCall = "your_call",
    Pushed = "pushed",
    LeaseLost = "lease_lost",
    PushRefused = "push_refused",
    Rebased = "rebased",
    RebaseConflict = "conflict",
    RebaseYourCall = "your_call",
    RebaseLeaseLost = "lease_lost",
    Solved = "solved",
    ConflictYourCall = "your_call",
    ConflictLeaseLost = "lease_lost",
    CheckFixStaged = "fix_staged",
    CheckTold = "told_you",
    Merged = "merged",
    MergeRefused = "refused",
    BuildStaged = "fixes_staged",
    BuildYourCall = "your_call",
});
