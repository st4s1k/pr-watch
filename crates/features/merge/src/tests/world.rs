use std::path::PathBuf;

use prw_core::cli::provider::MockProvider;
use prw_core::git::MockGit;
use prw_core::githost::MockGitHost;
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::session::Kind;
use prw_core::sessions::MockSessions;
use prw_core::table::Who;
use prw_pr::engine::{Ctx, PR};
use prw_pr::event::PrEvent;
use prw_pr::picture::{MergeFacts, Picture, Review};
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_sessions::record::Record;
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store::{self, Db};
use prw_types::statedir::StateDir;
use serde_json::json;

use crate::parts::MergeParts;

const SEEN: i64 = 1_000_000;

pub(crate) fn approved(head: &str) -> Picture {
    Picture {
        head: head.parse().ok(),
        base: "main".into(),
        main: "main".into(),
        approvals: 1,
        reviews: vec![
            Review {
                mine: true,
                head: head.parse().ok(),
                ..Default::default()
            },
            Review {
                by: "ann".into(),
                state: "APPROVED".into(),
                head: head.parse().ok(),
                by_a_person: true,
                ..Default::default()
            },
        ],
        merge_facts: MergeFacts {
            review_decision: "APPROVED".into(),
            ..Default::default()
        },
        ..Picture::default()
    }
}

#[derive(Default)]
pub(crate) struct Mocks {
    pub host: MockGitHost,
    pub git: MockGit,
    pub sessions: MockSessions,
    pub programs: MockPrograms,
    pub claude: MockProvider,
    pub notifier: MockNotifier,
}

impl Mocks {
    pub fn merge(&self) -> MergeParts<'_> {
        MergeParts {
            host: &self.host,
            git: Some(&self.git),
            sessions: &self.sessions,
            programs: &self.programs,
            claude: &self.claude,
            notifier: &self.notifier,
            jira: None,
        }
    }
}

pub(crate) struct World {
    folder: PathBuf,
    pub state_dir: StateDir,
    pub conn: Db,
    pub reg: Registry,
}

impl World {
    pub fn new(name: &str) -> World {
        let folder = std::env::temp_dir().join(format!("prw-merge-{}-{name}", std::process::id()));
        let state_dir = StateDir::new(&folder);
        let conn = store::open(&state_dir.db()).unwrap();
        let mut reg = Registry::default();
        prw_pr::register(&mut reg);
        let world = World {
            folder,
            state_dir,
            conn,
            reg,
        };
        world.watch(&["orders"]);
        world
    }

    pub fn watch(&self, names: &[&str]) {
        let repos: Vec<_> = names
            .iter()
            .map(|name| json!({"repo": format!("acme/{name}"), "name": name}))
            .collect();
        let config = json!({"me": "me", "repos": repos,
            "auto_merge": {"on": true}, "notifications": false});
        std::fs::write(self.state_dir.config(), config.to_string()).unwrap();
    }

    pub fn pr(&mut self, key: &str, state: Pr, picture: Picture) {
        self.picture(key, picture);
        let seen = PrEvent::SeenDraft;
        PullRequest::first_seen(&mut self.ctx(SEEN), key, seen, Pr::Draft).unwrap();
        self.enter(key, Pr::InReview);
        if state != Pr::InReview {
            self.enter(key, state);
        }
    }

    pub fn enter(&mut self, key: &str, to: Pr) {
        let who = if to.has_ended() { Who::Check } else { Who::App };
        let mut ctx = self.ctx(SEEN);
        let pr = PullRequest::load(&ctx, key).unwrap();
        pr.enter(&mut ctx, to, who, "set up").unwrap();
    }

    pub fn picture(&mut self, key: &str, picture: Picture) {
        let picture = Picture {
            key: key.into(),
            mine: true,
            ..picture
        };
        let facts = serde_json::to_string(&picture).unwrap();
        keep::Keep::on(&self.conn)
            .put_picture(PR, key, SEEN, &facts)
            .unwrap();
    }

    pub fn damage_picture(&self, key: &str) {
        keep::Keep::on(&self.conn)
            .put_picture(PR, key, SEEN, "{")
            .unwrap();
    }

    pub fn ticket_session(&mut self, ticket: &str) {
        let sid: prw_types::SessionId = format!("{ticket}-build").parse().unwrap();
        let record = Record {
            kind: Kind::Build,
            key: prw_sessions::SessionKey::parse(ticket),
            host: Some(sid.clone()),
            ..Record::new(sid)
        };
        Record::claim(&mut self.conn, &record, false).unwrap();
    }

    pub fn ctx(&mut self, now: i64) -> Ctx<'_> {
        let mut ctx = Ctx::at(&mut self.conn, &self.reg, &self.state_dir, now);
        ctx.auto_work.fix = true;
        ctx.auto_work.push = true;
        ctx.auto_branch.merge = true;
        ctx
    }

    pub fn state(&mut self, key: &str) -> Pr {
        PullRequest::load(&self.ctx(SEEN), key).unwrap().state()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}
