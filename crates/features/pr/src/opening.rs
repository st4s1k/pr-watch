use prw_store::keep::Keep;
use prw_store::store::Db;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;

use crate::engine::APP_DRAFT;
use crate::picture::Picture;

const NOTE: &str = "pr-opening";

pub struct Opening<'a> {
    conn: &'a Db,
}

impl<'a> Opening<'a> {
    pub fn on(conn: &'a Db) -> Self {
        Self { conn }
    }

    fn value(repo: &str, branch: &str) -> String {
        format!("{repo} {branch}")
    }

    pub fn keep(&self, unit: &str, repo: &str, branch: &str) -> Result<(), Failure> {
        Keep::on(self.conn).note_put(NOTE, unit, &Self::value(repo, branch))
    }

    pub fn forget(&self, unit: &str) -> Result<(), Failure> {
        Keep::on(self.conn).note_del(NOTE, unit)
    }

    pub fn claim(&self, repo: &str, branch: &str) -> Result<bool, Failure> {
        let value = Self::value(repo, branch);
        let held: Vec<String> = Keep::on(self.conn)
            .notes(NOTE)?
            .into_iter()
            .filter(|(_, kept)| *kept == value)
            .map(|(unit, _)| unit)
            .collect();
        for unit in &held {
            self.forget(unit)?;
        }
        Ok(!held.is_empty())
    }

    pub fn adopt(&self, picture: &Picture) -> Result<(), Failure> {
        if !(picture.mine && picture.flags.draft) {
            return Ok(());
        }
        let Some(repo) = picture
            .key
            .parse::<PrKey>()
            .ok()
            .and_then(|key| key.repo_name())
        else {
            return Ok(());
        };
        if self.claim(repo.as_str(), &picture.branch)? {
            Keep::on(self.conn).note_put(APP_DRAFT, &picture.key, "1")?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/opening.rs"]
mod tests;
