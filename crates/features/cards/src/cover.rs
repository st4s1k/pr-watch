use prw_answers::myprs::Cover as CoverAnswer;
use prw_types::clock;
use serde_json::Value;

use crate::github::GithubKind;
use crate::pageheader::PageHeader;
use crate::teammate::RepoState;

pub struct Cover;

impl Cover {
    pub fn of(header: &PageHeader, repos: &[RepoState], now: i64) -> Option<Value> {
        Self::typed(header, repos, now).and_then(|cover| serde_json::to_value(cover).ok())
    }

    pub fn typed(header: &PageHeader, repos: &[RepoState], now: i64) -> Option<CoverAnswer> {
        let failed = Self::read_failed(repos);
        if header.loading || (!failed && !Self::all_slow(repos)) {
            return None;
        }
        let github = header.github.as_ref();
        let watcher = &header.watcher;
        let as_of = github
            .and_then(|github| github.as_of)
            .or_else(|| repos.iter().filter_map(|repo| repo.as_of).min());
        let last = match as_of {
            Some(at) => format!(
                "last read {} ({})",
                clock::when(at, now),
                clock::span((now - at).max(0))
            ),
            None => "no cards read yet".to_string(),
        };
        let hosts: Vec<&str> = github
            .map(|github| {
                github
                    .hosts
                    .iter()
                    .map(String::as_str)
                    .filter(|host| !host.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        let hosts = if hosts.is_empty() {
            "GitHub".to_string()
        } else {
            hosts.join(", ")
        };
        let kind = if failed {
            github.map_or(GithubKind::Error, |github| github.kind)
        } else {
            GithubKind::Slow
        };
        let until = github
            .and_then(|github| github.until)
            .map(|at| clock::when(at, now));
        let line = match kind {
            GithubKind::Offline => format!("Can't reach {hosts} · VPN or network?"),
            GithubKind::Auth => format!("GitHub is not signed in for {hosts}"),
            GithubKind::Down => format!("{hosts} is down"),
            GithubKind::Slow => "GitHub is slow".to_string(),
            GithubKind::Rate => match until {
                Some(when) => format!("GitHub's rate limit used up · goes on at {when}"),
                None => "GitHub's rate limit used up · goes on once it resets".to_string(),
            },
            GithubKind::Pause => match until {
                Some(when) => format!("GitHub asks for a pause · goes on at {when}"),
                None => "GitHub asks for a pause".to_string(),
            },
            GithubKind::Repo => "Repo not found or no access".to_string(),
            GithubKind::Error => "The check could not read GitHub".to_string(),
        };
        if watcher.checking {
            return Some(CoverAnswer {
                line,
                sub: format!("checking again now · {last}"),
                retry: false,
                spin: true,
            });
        }
        let next = if watcher.manual {
            "press Check now"
        } else {
            "checked again at the next check"
        };
        Some(CoverAnswer {
            line,
            sub: format!("{next} · {last}"),
            retry: true,
            spin: false,
        })
    }

    fn read_failed(repos: &[RepoState]) -> bool {
        !repos.is_empty()
            && repos
                .iter()
                .all(|repo| repo.error.as_deref().is_some_and(|e| !e.is_empty()))
    }

    fn all_slow(repos: &[RepoState]) -> bool {
        !repos.is_empty() && repos.iter().all(|repo| repo.slow)
    }
}

#[cfg(test)]
#[path = "tests/cover.rs"]
mod tests;
