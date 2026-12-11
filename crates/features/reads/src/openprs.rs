use prw_core::githost::GitHost;
use prw_types::failure::{usage, Failure};
use prw_types::settings::Repo;
use std::fmt::Write as _;

pub(crate) struct OpenPrs<'a> {
    pub(crate) branches: &'a dyn GitHost,
}

impl OpenPrs<'_> {
    pub(crate) fn text_for(
        &self,
        repos: &[Repo],
        state: Option<&str>,
        search: Option<&str>,
    ) -> Result<String, Failure> {
        let mut out = String::new();
        for one in repos {
            let list = if state.is_none() && search.is_none() {
                self.branches.open_prs(one)
            } else {
                self.branches
                    .search_prs(one, state.unwrap_or("open"), search.map(String::from))
            }
            .map_err(|e| usage(e.to_string()))?;
            for pr in list {
                let state_tag = if !pr.state.is_empty() && pr.state != "OPEN" {
                    format!(" · {}", pr.state)
                } else {
                    String::new()
                };
                let base_tag = if !pr.base.is_empty() && pr.base != "main" {
                    format!(" → {}", pr.base)
                } else {
                    String::new()
                };
                let _ = writeln!(
                    out,
                    "{} #{} · {} · {} · {}{base_tag}{state_tag}",
                    one.name, pr.number, pr.title, pr.by, pr.head
                );
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
#[path = "tests/openprs.rs"]
mod tests;
