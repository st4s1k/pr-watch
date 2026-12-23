use std::path::PathBuf;

use prw_core::githost::GitHost;
use prw_core::table::Who;
use prw_pr::engine::{Ctx, PR};
use prw_pr::event::PrEvent;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store::{self, Db};
use prw_types::statedir::StateDir;
use prw_types::{clock, fresh_dir};
use serde_json::{json, Value};

use crate::status::Status;

pub(crate) struct Seeded {
    dir: PathBuf,
    pub(crate) state_dir: StateDir,
    pub(crate) conn: Db,
    pub(crate) reg: Registry,
}

impl Seeded {
    pub(crate) const NOW: &str = "2026-12-06T12:00:00Z";

    pub(crate) fn now() -> i64 {
        clock::parse(Self::NOW).unwrap()
    }

    pub(crate) fn watching(name: &str, config: &Value) -> Seeded {
        let dir = fresh_dir(name);
        let state_dir = StateDir::new(&dir);
        std::fs::write(state_dir.config(), config.to_string()).unwrap();
        let conn = store::open(&state_dir.db()).unwrap();
        let mut reg = Registry::default();
        prw_pr::register(&mut reg);
        Seeded {
            dir,
            state_dir,
            conn,
            reg,
        }
    }

    pub(crate) fn watching_repos(name: &str, repos: &[&str]) -> Seeded {
        let listed: Vec<_> = repos
            .iter()
            .map(|one| json!({"repo": format!("acme/{one}"), "name": one}))
            .collect();
        Self::watching(name, &json!({"repos": listed}))
    }

    pub(crate) fn config(&self, config: &Value) {
        std::fs::write(self.state_dir.config(), config.to_string()).unwrap();
    }

    pub(crate) fn keep(&self) -> keep::Keep<'_> {
        keep::Keep::on(&self.conn)
    }

    pub(crate) fn ctx(&mut self, at: i64) -> Ctx<'_> {
        Ctx::at(&mut self.conn, &self.reg, &self.state_dir, at)
    }

    fn seed(&mut self, pic: &Picture, at: i64, event: PrEvent, state: Pr) {
        let key = &pic.key;
        self.keep()
            .put_picture(PR, key, at, &serde_json::to_string(pic).unwrap())
            .unwrap();
        let mut ctx = self.ctx(at);
        PullRequest::first_seen(&mut ctx, key, event, state).unwrap();
    }

    pub(crate) fn seen(&mut self, pic: &Picture, at: i64) {
        self.seed(pic, at, PrEvent::SeenDraft, Pr::Draft);
    }

    pub(crate) fn seen_open(&mut self, pic: &Picture, at: i64) {
        self.seed(pic, at, PrEvent::SeenOpen, Pr::InReview);
    }

    pub(crate) fn entered(&mut self, pic: &Picture, at: i64, steps: &[(Pr, Who)]) {
        self.seen(pic, at);
        let mut ctx = self.ctx(at);
        for &(to, who) in steps {
            let pr = PullRequest::load(&ctx, &pic.key).unwrap();
            pr.enter(&mut ctx, to, who, "step").unwrap();
        }
    }

    pub(crate) fn status(&self) -> Status<'_> {
        Status::of(&self.state_dir, &self.conn, &self.reg)
    }

    pub(crate) fn status_state(&self, now: i64, account: Option<&dyn GitHost>) -> crate::PageState {
        self.status().json(now, account, &|_| Vec::new()).unwrap()
    }

    pub(crate) fn status_json(&self, now: i64, account: Option<&dyn GitHost>) -> Value {
        self.status_state(now, account).json()
    }
}

impl Drop for Seeded {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}
