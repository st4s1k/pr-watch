use prw_core::branches::Branches;
use prw_types::failure::{usage, Failure};
use prw_types::settings::Repo;
use std::fmt::Write as _;

use crate::prtext::{login, text};

pub(crate) struct OpenPrs<'a> {
    pub(crate) branches: &'a dyn Branches,
}

impl OpenPrs<'_> {
    pub(crate) fn text(&self, repos: &[Repo]) -> Result<String, Failure> {
        let mut out = String::new();
        for one in repos {
            for pr in self
                .branches
                .open_prs(one)
                .map_err(|e| usage(e.to_string()))?
            {
                let _ = writeln!(
                    out,
                    "{} #{} · {} · {} · {}",
                    one.name,
                    pr["number"],
                    text(&pr, "title"),
                    login(&pr),
                    text(&pr, "headRefName")
                );
            }
        }
        Ok(out)
    }
}
