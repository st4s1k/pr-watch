use prw_answers::myprs::Watched as WatchedRepo;
use serde_json::Value;

use crate::teammate::RepoState;

pub struct Watched;

impl Watched {
    pub fn of(repos: &[RepoState]) -> Value {
        serde_json::to_value(Self::typed(repos)).unwrap_or_else(|_| Value::Array(Vec::new()))
    }

    pub fn typed(repos: &[RepoState]) -> Vec<WatchedRepo> {
        repos
            .iter()
            .map(|repo| WatchedRepo {
                name: repo.name.clone(),
                host: repo.host.clone(),
                repo: repo.repo.clone(),
                branch: repo.branch.clone(),
                auto_review: repo.auto_review,
                waiting: repo.waiting,
                error: repo.error.clone().unwrap_or_default(),
                main_ci: repo.main_ci.clone(),
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "tests/watched.rs"]
mod tests;
