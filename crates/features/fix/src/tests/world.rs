use std::path::PathBuf;

use prw_core::cli::provider::MockProvider;
use prw_core::config::Settings;
use prw_core::git::MockGit;
use prw_core::githost::MockGitHost;
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::sessions::MockSessions;
use prw_core::table::Who;
use prw_pr::engine::{Ctx, PR};
use prw_pr::event::PrEvent;
use prw_pr::item::ItemEvent;
use prw_pr::items::{ItemRow, PrItem, ITEM};
use prw_pr::picture::{Picture, Thread};
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_rebase::Rebases;
use prw_sessions::record::Record;
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store::{self, Db};
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;
use serde_json::json;

use crate::fixes::Fixes;

pub(crate) const KEY: &str = "orders#167";
pub(crate) const FIRST: &str = "orders#100";
pub(crate) const BRANCH: &str = "ORD-5-the-thing";
pub(crate) const NOW: i64 = 1_000_000;

pub(crate) fn picture() -> Picture {
    Picture {
        head: "aaaa111".parse().ok(),
        branch: BRANCH.into(),
        base: "main".into(),
        main: "main".into(),
        ..Picture::default()
    }
}

pub(crate) fn commented() -> Picture {
    Picture {
        threads: vec![Thread {
            id: "t-1".into(),
            by: "ann".into(),
            body: "why?".into(),
            ..Thread::default()
        }],
        ..picture()
    }
}

#[derive(Default)]
pub(crate) struct Mocks {
    pub git: MockGit,
    pub host: MockGitHost,
    pub sessions: MockSessions,
    pub programs: MockPrograms,
    pub claude: MockProvider,
    pub notifier: MockNotifier,
}

impl Mocks {
    pub fn fixes<'a>(&'a self, state_dir: &'a StateDir) -> Fixes<'a> {
        Fixes {
            state_dir,
            git: &self.git,
            host: &self.host,
            resolve_login: false,
            sessions: &self.sessions,
            programs: &self.programs,
            claude: &self.claude,
            notifier: &self.notifier,
            jira: None,
        }
    }

    pub fn rebases<'a>(&'a self, state_dir: &'a StateDir) -> Rebases<'a> {
        Rebases {
            state_dir,
            git: &self.git,
            host: &self.host,
            sessions: &self.sessions,
            programs: &self.programs,
            claude: &self.claude,
            notifier: &self.notifier,
        }
    }
}

pub(crate) struct World {
    pub folder: PathBuf,
    pub state_dir: StateDir,
    pub conn: Db,
    pub reg: Registry,
}

impl World {
    pub fn new(name: &str) -> World {
        let folder = std::env::temp_dir().join(format!("prw-fix-{}-{name}", std::process::id()));
        let state_dir = StateDir::new(&folder);
        std::env::set_var("HOME", &folder);
        std::env::set_var("CLAUDE_CONFIG_DIR", &folder);
        let conn = store::open(&state_dir.db()).unwrap();
        let config = json!({"me": "me", "notifications": false,
            "auto_fix": {"on": true}, "auto_push": {"on": true},
            "post_every_reply": {"on": true},
            "repos": [{"repo": "acme/orders", "name": "orders"}]});
        std::fs::write(state_dir.config(), config.to_string()).unwrap();
        let skill = state_dir
            .join("session-skills")
            .join("skills")
            .join("prw-pr-fix");
        std::fs::create_dir_all(&skill).unwrap();
        std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-fix\n---\n").unwrap();
        let mut reg = Registry::default();
        prw_pr::register(&mut reg);
        World {
            folder,
            state_dir,
            conn,
            reg,
        }
    }

    pub fn holding(name: &str, state: Pr, picture: Picture) -> World {
        let mut world = World::new(name);
        world.pr(state, picture);
        world
    }

    pub fn repo(&self) -> Repo {
        Settings::of(&self.state_dir)
            .repo(&"orders".parse().unwrap())
            .unwrap()
    }

    pub fn pr(&mut self, state: Pr, picture: Picture) {
        self.pr_at(KEY, state, picture);
    }

    pub fn pr_at(&mut self, key: &str, state: Pr, picture: Picture) {
        let picture = Picture {
            key: key.into(),
            mine: true,
            ..picture
        };
        let facts = serde_json::to_string(&picture).unwrap();
        keep::Keep::on(&self.conn)
            .put_picture(PR, key, NOW, &facts)
            .unwrap();
        let seen = PrEvent::SeenDraft;
        PullRequest::first_seen(&mut self.ctx(NOW), key, seen, Pr::Draft).unwrap();
        if state != Pr::Draft {
            self.enter_at(key, Pr::InReview, "set up");
            if state != Pr::InReview {
                self.enter_at(key, state, "set up");
            }
        }
    }

    pub fn unread_picture(&self, key: &str) {
        keep::Keep::on(&self.conn)
            .put_picture(PR, key, NOW, "not a picture")
            .unwrap();
    }

    pub fn session_kind(&self, id: &str, kind: &str) {
        self.conn
            .write(|tx| tx.exec("UPDATE sessions SET kind = ?2 WHERE id = ?1", [id, kind]))
            .unwrap();
    }

    pub fn enter(&mut self, to: Pr, why: &str) {
        self.enter_at(KEY, to, why);
    }

    pub fn enter_at(&mut self, key: &str, to: Pr, why: &str) {
        let mut ctx = self.ctx(NOW);
        let pr = PullRequest::load(&ctx, key).unwrap();
        pr.enter(&mut ctx, to, Who::App, why).unwrap();
    }

    pub fn auto_fix(&self) {
        keep::Keep::on(&self.conn)
            .put_switch(KEY, prw_pr::autofix::SWITCH, true)
            .unwrap();
    }

    pub fn unread_auto_fix(&self) {
        self.conn
            .write(|tx| {
                tx.exec(
                    "UPDATE switches SET value = 'not a switch' WHERE key = ?1 AND name = ?2",
                    [KEY, prw_pr::autofix::SWITCH],
                )
            })
            .unwrap();
    }

    pub fn found(&mut self, id: &str) {
        let job = self.job();
        PrItem::of(KEY, id)
            .of_kind(Some("finding"))
            .advance(&mut self.ctx(NOW), ItemEvent::Found, Who::App, &job)
            .unwrap();
    }

    pub fn item_state(&mut self, id: &str) -> String {
        let rows = ItemRow::list(&self.ctx(NOW), KEY).unwrap();
        rows.into_iter().find(|row| row.item == id).unwrap().state
    }

    pub fn events_of(&self, tbl: &str, key: &str) -> Vec<String> {
        self.conn
            .rx()
            .query_map(
                "SELECT event FROM moves WHERE tbl = ?1 AND key = ?2 ORDER BY id",
                [tbl, key],
                |row| row.get(0),
            )
            .unwrap()
    }

    pub fn item_events(&self, id: &str) -> Vec<String> {
        self.events_of(ITEM, &format!("{KEY}/{id}"))
    }

    pub fn note(&self, name: &str, key: &str) -> Option<String> {
        keep::Keep::on(&self.conn).note_get(name, key).unwrap()
    }

    pub fn said(&self, id: &str) -> Option<String> {
        self.note("said", &format!("{KEY}/{id}"))
    }

    pub fn sessions(&self) -> Vec<Record> {
        Record::all(&self.conn).unwrap()
    }

    pub fn picture(&mut self) -> Picture {
        self.ctx(NOW).picture(KEY).unwrap()
    }

    pub fn ctx(&mut self, now: i64) -> Ctx<'_> {
        let mut ctx = Ctx::at(&mut self.conn, &self.reg, &self.state_dir, now);
        ctx.auto_work.fix = true;
        ctx.auto_work.push = true;
        ctx
    }

    pub fn state(&mut self) -> Pr {
        PullRequest::load(&self.ctx(NOW), KEY).unwrap().state()
    }

    pub fn job(&mut self) -> String {
        let pr = PullRequest::load(&self.ctx(NOW), KEY).unwrap();
        pr.kept().job.clone()
    }

    pub fn why(&mut self) -> String {
        let pr = PullRequest::load(&self.ctx(NOW), KEY).unwrap();
        pr.kept().why.clone()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

impl World {
    pub fn already_there(&mut self, id: &str) {
        self.found(id);
        keep::Keep::on(&self.conn)
            .note_put(
                prw_pr::items::DETAIL,
                &format!("{KEY}/{id}"),
                &json!({"existing": true}).to_string(),
            )
            .unwrap();
    }
}
