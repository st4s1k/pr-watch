use crate::ask::Ask;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelfActing {
    Rebase,
    Merge,
}

impl SelfActing {
    const ALL: [SelfActing; 2] = [SelfActing::Rebase, SelfActing::Merge];

    pub fn of(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|switch| switch.key() == key)
    }

    pub fn key(self) -> &'static str {
        match self {
            SelfActing::Rebase => "auto_rebase.on",
            SelfActing::Merge => "auto_merge.on",
        }
    }

    pub fn question(self) -> Ask<Self> {
        let (title, sub) = match self {
            SelfActing::Rebase => (
                "Turn on Auto-rebase?",
                "From then on PR Watch rebases your PRs that fall behind main and force-pushes them. A push may drop approvals.",
            ),
            SelfActing::Merge => (
                "Turn on Auto-merge?",
                "From then on PR Watch merges each of your approved PRs with green checks and nothing open. A merge cannot be undone here.",
            ),
        };
        Ask::new(title, sub, "Turn on", self)
    }
}
