use std::path::PathBuf;

use prw_core::config::Settings;
use prw_core::git::MockGit;
use prw_core::githost::{MockGitHost, PrState, ThreadTalk};
use prw_core::programs::MockPrograms;
use prw_core::session::Kind;
use prw_core::sessions::MockSessions;
use prw_core::table::Who;
use prw_pr::engine::{Ctx, PR};
use prw_pr::event::PrEvent;
use prw_pr::item::ItemEvent;
use prw_pr::items::{ItemRow, PrItem};
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_sessions::record::Record;
use prw_store::keep::{self, Reply, SayEvent, SayMove};
use prw_store::registry::Registry;
use prw_store::store::{self, Db};
use prw_store::testhelp::TestDb;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;
use serde_json::json;

use crate::parts::PushParts;

pub(crate) const KEY: &str = "orders#167";
pub(crate) const BRANCH: &str = "ORD-5-the-thing";
pub(crate) const NOW: i64 = 1_000_000;

pub(crate) fn picture(head: &str) -> Picture {
    Picture {
        head: head.parse().ok(),
        branch: BRANCH.into(),
        base: "main".into(),
        main: "main".into(),
        ..Picture::default()
    }
}

pub(crate) fn no_local_branch(git: &mut MockGit) {
    git.expect_resolve().returning(|_, _| None);
    git.expect_worktrees().returning(|_| Ok(Vec::new()));
}

pub(crate) fn still(state: PrState) -> MockGitHost {
    let mut reads = MockGitHost::new();
    reads.expect_state().return_const(state);
    reads
}

pub(crate) fn quiet_thread() -> MockGitHost {
    let mut reads = still(PrState::Open);
    reads
        .expect_thread_talk()
        .returning(|_, _| Ok(Some(ThreadTalk::default())));
    reads
}

#[derive(Default)]
pub(crate) struct Mocks {
    pub git: MockGit,
    pub host: MockGitHost,
    pub sessions: MockSessions,
    pub programs: MockPrograms,
}

impl Mocks {
    pub fn parts(&self) -> PushParts<'_> {
        PushParts {
            git: &self.git,
            host: &self.host,
            sessions: &self.sessions,
            programs: &self.programs,
            resolve_login: false,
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
        let folder = std::env::temp_dir().join(format!("prw-push-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let state_dir = StateDir::new(&folder);
        let conn = store::open(&state_dir.db()).unwrap();
        let config = json!({"me": "me", "notifications": false,
            "post_every_reply": {"on": true},
            "repos": [{"repo": "acme/orders", "name": "orders", "folder": folder}]});
        std::fs::write(state_dir.config(), config.to_string()).unwrap();
        let mut reg = Registry::default();
        prw_pr::register(&mut reg);
        World {
            folder,
            state_dir,
            conn,
            reg,
        }
    }

    pub fn repo(&self) -> Repo {
        Settings::of(&self.state_dir)
            .repo(&"orders".parse().unwrap())
            .unwrap()
    }

    pub fn worktree(&self) -> PathBuf {
        let place = self.folder.join("worktree");
        std::fs::create_dir_all(place.join(".git")).unwrap();
        place
    }

    pub fn pr(&mut self, key: &str, state: Pr, picture: Picture) {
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
        self.enter(key, Pr::InReview);
        if state != Pr::InReview {
            self.enter(key, state);
        }
    }

    pub fn enter(&mut self, key: &str, to: Pr) {
        self.enter_because(key, to, "set up");
    }

    pub fn enter_because(&mut self, key: &str, to: Pr, why: &str) {
        let mut ctx = self.ctx(NOW);
        let pr = PullRequest::load(&ctx, key).unwrap();
        pr.enter(&mut ctx, to, Who::App, why).unwrap();
    }

    pub fn session(&mut self, id: &str, kind: Kind) {
        let sid: prw_types::SessionId = id.parse().unwrap();
        let record = Record {
            kind,
            pr: KEY.into(),
            host: Some(sid.clone()),
            ..Record::new(sid)
        };
        Record::claim(&mut self.conn, &record, false).unwrap();
    }

    pub fn item(&mut self, key: &str, id: &str, events: &[ItemEvent]) {
        let job = self.job(key);
        for event in events {
            let who = if matches!(event, ItemEvent::Found | ItemEvent::Push) {
                Who::App
            } else {
                Who::Session(&job)
            };
            PrItem::of(key, id)
                .of_kind(Some("finding"))
                .advance(&mut self.ctx(NOW), *event, who, &job)
                .unwrap();
        }
    }

    pub fn item_state(&mut self, key: &str, id: &str) -> String {
        let rows = ItemRow::list(&self.ctx(NOW), key).unwrap();
        rows.into_iter().find(|row| row.item == id).unwrap().state
    }

    pub fn end(&self, id: &str) {
        self.conn
            .write(|tx| tx.exec("UPDATE sessions SET state = 'ended' WHERE id = ?1", [id]))
            .unwrap();
    }

    pub fn sessions_unreadable(&self) {
        TestDb::rename_table(&self.state_dir.db(), "sessions", "sessions_gone").unwrap();
    }

    pub fn prs_unreadable(&self) {
        TestDb::rename_table(&self.state_dir.db(), "states", "states_gone").unwrap();
    }

    pub fn staged(&self, key: &str, head: &str, read: &str) {
        let staged = keep::Staged {
            folder: self.worktree().to_string_lossy().into_owned(),
            head: head.parse().ok(),
            read: read.parse().ok(),
        };
        keep::Keep::on(&self.conn)
            .put_staged(key, &staged, NOW)
            .unwrap();
    }

    pub fn staged_heads(&self, key: &str) -> Option<(String, String)> {
        let row = keep::Keep::on(&self.conn).staged(key).unwrap();
        row.map(|staged| {
            (
                staged.head.map(|sha| sha.to_string()).unwrap_or_default(),
                staged.read.map(|sha| sha.to_string()).unwrap_or_default(),
            )
        })
    }

    pub fn reply(&self, key: &str, thread: &str, text: &str) {
        keep::Replies::on(&self.conn)
            .put(&self.reg, key, thread, text, NOW)
            .unwrap();
    }

    pub fn move_reply(&self, id: i64, event: SayEvent) {
        let say = SayMove {
            event,
            who: Who::App,
            why: "set up",
        };
        let replies = keep::Replies::on(&self.conn);
        assert!(replies.move_to(&self.reg, id, &say, NOW).unwrap());
    }

    pub fn written(&self, key: &str) -> Vec<Reply> {
        keep::Replies::on(&self.conn).written(key).unwrap()
    }

    pub fn due(&self, key: &str) -> Vec<Reply> {
        keep::Replies::on(&self.conn).due(key).unwrap()
    }

    pub fn keep_note(&mut self, name: &str, key: &str, value: &str) {
        keep::Keep::on(&self.conn)
            .note_put(name, key, value)
            .unwrap();
    }

    pub fn note(&self, name: &str, key: &str) -> Option<String> {
        keep::Keep::on(&self.conn).note_get(name, key).unwrap()
    }

    pub fn ctx(&mut self, now: i64) -> Ctx<'_> {
        let mut ctx = Ctx::at(&mut self.conn, &self.reg, &self.state_dir, now);
        ctx.auto_work.fix = true;
        ctx.auto_work.push = true;
        ctx
    }

    pub fn state(&mut self, key: &str) -> Pr {
        PullRequest::load(&self.ctx(NOW), key).unwrap().state()
    }

    pub fn job(&mut self, key: &str) -> String {
        let pr = PullRequest::load(&self.ctx(NOW), key).unwrap();
        pr.kept().job.clone()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}
