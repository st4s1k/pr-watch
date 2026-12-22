use std::collections::HashMap;

use prw_core::githost::MainRuns;
use prw_core::notify::Notice;
use prw_store::check::FailedRepo;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::settings::Repo;

use super::ci::Ci;
use super::Main;

#[derive(Default)]
pub enum MainRead {
    #[default]
    Unchanged,
    Read(MainRuns),
}

pub struct Reads<'a> {
    mains: &'a HashMap<String, MainRead>,
    unread: &'a [FailedRepo],
}

impl<'a> Reads<'a> {
    pub fn of(mains: &'a HashMap<String, MainRead>, unread: &'a [FailedRepo]) -> Reads<'a> {
        Reads { mains, unread }
    }

    pub fn check(&self, conn: &mut Db, repos: &[Repo], now: i64) -> Vec<Notice> {
        let _part =
            tracing::info_span!(target: "spans", "check.part", step = "github", part = "main_ci")
                .entered();
        let stamp = clock::stamp(now);
        let at = stamp.as_str();
        repos
            .iter()
            .filter_map(|repo| {
                let main = Main::of(repo.name.as_str());
                let before = main.ci(conn);
                let ci = Ci::at(before.as_ref(), at);
                let ci = match self.mains.get(repo.name.as_str()) {
                    Some(MainRead::Unchanged) => ci.unchanged(),
                    Some(MainRead::Read(MainRuns(got))) => ci.settle(got),
                    None => ci.unread(self.unread, repo),
                };
                main.turn(conn, repo, &ci, at)
            })
            .collect()
    }
}
