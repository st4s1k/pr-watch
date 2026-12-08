use std::collections::BTreeMap;

use prw_core::config::Settings;
use prw_pr::engine::{ASKED, REBASED_SAME};
use prw_store::keep;
use prw_store::store::Connection;
use prw_types::failure::Failure;
use prw_types::RepoName;

#[derive(Default)]
pub struct DefaultGroup {
    pub name: String,
    pub logins: Vec<String>,
    pub own: bool,
}

#[derive(Default)]
pub struct AskNotes {
    pub same_heads: String,
    pub asked: String,
    pub groups: BTreeMap<String, Vec<String>>,
    pub default: Option<DefaultGroup>,
}

impl AskNotes {
    pub(crate) fn of(conn: &Connection, key: &str, head: &str) -> Result<Self, Failure> {
        Ok(Self {
            same_heads: keep::Keep::on(conn)
                .note_get(REBASED_SAME, &format!("{key}/{head}"))?
                .unwrap_or_default(),
            asked: keep::Keep::on(conn)
                .note_get(ASKED, key)?
                .unwrap_or_default(),
            ..Self::default()
        })
    }

    pub(crate) fn set_groups(&mut self, settings: &Settings, repo: &str) {
        self.groups = settings.reviewer_groups();
        self.default = repo.parse::<RepoName>().ok().and_then(|repo| {
            let (name, logins) = settings.reviewer_group(&repo)?;
            let own = settings.own_reviewer_group(&repo);
            Some(DefaultGroup { name, logins, own })
        });
    }
}
