use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PrWork {
    Push,
    Rebase,
    Conflict,
    ConflictPush,
    Fix,
    Review { resuming: bool },
    Check,
}

impl PrWork {
    pub fn word(self) -> &'static str {
        match self {
            PrWork::Push => "push",
            PrWork::Rebase => "rebase",
            PrWork::Conflict => "conflict session",
            PrWork::ConflictPush => "push of the solved conflict",
            PrWork::Fix => "fix session",
            PrWork::Review { .. } => "review",
            PrWork::Check => "check session",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Enqueued {
    Started,
    AlreadyRunning,
    Closing,
}

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
pub trait JobSpawning: Send + Sync {
    fn running(&self) -> HashSet<String>;

    fn is_running(&self, key: &str) -> bool;

    fn spawn(&self, key: &str, work: PrWork) -> Option<Enqueued>;
}

#[cfg(any(test, feature = "mocks"))]
impl MockJobSpawning {
    fn idle() -> Self {
        let mut jobs = Self::new();
        jobs.expect_running().returning(HashSet::new);
        jobs.expect_is_running().return_const(false);
        jobs
    }

    pub fn starts_none() -> Self {
        let mut jobs = Self::idle();
        jobs.expect_spawn().never();
        jobs
    }

    pub fn starts_any() -> Self {
        let mut jobs = Self::idle();
        jobs.expect_spawn()
            .returning(|_, _| Some(Enqueued::Started));
        jobs
    }

    pub fn starts_once(key: &'static str, work: PrWork) -> Self {
        let mut jobs = Self::idle();
        jobs.expect_spawn()
            .withf(move |at, asked| at == key && *asked == work)
            .times(1)
            .returning(|_, _| Some(Enqueued::Started));
        jobs
    }

    pub fn runs(key: &'static str) -> Self {
        let mut jobs = Self::new();
        jobs.expect_running()
            .returning(move || HashSet::from([key.to_string()]));
        jobs.expect_is_running().returning(move |at| at == key);
        jobs.expect_spawn().never();
        jobs
    }
}
