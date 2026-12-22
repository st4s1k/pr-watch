use prw_core::cli::provider::MockProvider;
use prw_core::config::Settings;
use prw_core::githost::{MockGitHost, Wrote};
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::session::ClientError;
use prw_core::session::Kind;
use prw_core::sessions::MockSessions;
use prw_core::table::Who;
use prw_pr::engine::{Ctx, PR};
use prw_pr::event::PrEvent;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_sessions::record::Record;
use prw_store::door::Call;
use prw_store::keep;
use prw_store::pass::PassEvent;
use prw_store::registry::Registry;
use prw_store::store::{self, Db};
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use crate::closes::Close;
use crate::lock::Lock;
use crate::parts::ReviewParts;
use crate::pass::ReviewPass;
use crate::rules::pass::ByHand;

#[derive(Default)]
pub(crate) struct Mocks {
    pub(crate) claude: MockProvider,
    pub(crate) notifier: MockNotifier,
    pub(crate) host: MockGitHost,
}

impl Mocks {
    pub(crate) fn reviews<'a>(
        &'a self,
        state_dir: &'a StateDir,
        sessions: &'a MockSessions,
        programs: &'a MockPrograms,
    ) -> ReviewParts<'a> {
        ReviewParts {
            state_dir,
            host: None,
            git: None,
            board: Err(prw_core::ticketboard::signedout::SignedOut::NothingSaved),
            sessions,
            programs,
            claude: &self.claude,
            notifier: &self.notifier,
            resolve_login: false,
            include_mine: false,
        }
    }
}

static RUN: AtomicU32 = AtomicU32::new(0);

pub(crate) const KEY: &str = "orders#301";
pub(crate) const RENAMED: &str = "shop#301";
pub(crate) const NOW: i64 = 1_000_000;

pub(crate) const PR_UNREAD: [&str; 2] = [
    "UPDATE states SET state = 'unread' WHERE tbl = 'pr' AND key = ?1",
    "UPDATE pictures SET facts = 'unread' WHERE tbl = 'pr' AND key = ?1",
];

pub(crate) fn repo() -> Repo {
    Repo {
        me: "me".parse().ok(),
        ..Repo::at("", "acme/orders".parse().unwrap())
    }
}

pub(crate) fn repo_on_github() -> Repo {
    Repo {
        me: "me".parse().ok(),
        ..Repo::at("github.com", "acme/orders".parse().unwrap())
    }
}

pub(crate) struct World {
    pub(crate) dir: PathBuf,
    pub(crate) conn: Db,
    pub(crate) reg: Registry,
    pub(crate) sessions: MockSessions,
    pub(crate) programs: MockPrograms,
}

impl World {
    pub(crate) fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "prw-rv-sw-{}-{}-{name}",
            std::process::id(),
            RUN.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let state_dir = StateDir::new(&dir);
        std::env::set_var("HOME", &dir);
        let conn = store::open(&state_dir.db()).unwrap();
        Settings::put(&state_dir, &["notifications"], serde_json::json!(false)).unwrap();
        let mut reg = Registry::default();
        prw_pr::register(&mut reg);
        crate::register(&mut reg);
        let (sessions, programs) = Self::fakes();
        Self {
            dir,
            conn,
            reg,
            sessions,
            programs,
        }
    }

    pub(crate) fn fakes() -> (MockSessions, MockPrograms) {
        let mut programs = MockPrograms::new();
        programs
            .expect_docker_prune()
            .returning(|_| Ok(String::new()));
        (MockSessions::new(), programs)
    }

    pub(crate) fn state_dir(&self) -> StateDir {
        StateDir::new(&self.dir)
    }

    pub(crate) fn live(&mut self, id: &str, kind: Kind, state: &str, event_at: i64) -> Record {
        let sid: prw_types::SessionId = id.parse().unwrap();
        let record = Record {
            kind,
            pr: KEY.into(),
            host: Some(sid.clone()),
            since: NOW - 600,
            began: NOW - 600,
            state: "starting".into(),
            ..Record::new(sid.clone())
        };
        Record::claim(&mut self.conn, &record, false).unwrap();
        self.seen(id, state, event_at);
        Record::get(&self.conn, &sid).unwrap().unwrap()
    }

    pub(crate) fn live_again(&mut self, id: &str, event_at: i64) {
        self.seen(id, "working", event_at);
    }

    fn seen(&mut self, id: &str, state: &str, event_at: i64) {
        self.conn
            .write(|tx| {
                tx.exec(
                    &format!(
                    "UPDATE sessions SET state = '{state}', event_at = {event_at} WHERE id = '{id}'"
                ),
                    [],
                )
            })
            .unwrap();
    }

    pub(crate) fn picture(&self, picture: &Picture) {
        keep::Keep::on(&self.conn)
            .put_picture(
                PR,
                &picture.key,
                NOW,
                &serde_json::to_string(&picture).unwrap(),
            )
            .unwrap();
    }

    pub(crate) fn pr_unread(&mut self, sql: &str) {
        self.conn.write(|tx| tx.exec(sql, [KEY])).unwrap();
    }

    pub(crate) fn runs_unread(&mut self, id: &str) {
        self.conn
            .write(|tx| tx.exec("UPDATE sessions SET kind = 'unread' WHERE id = ?1", [id]))
            .unwrap();
        let host: prw_types::SessionId = id.parse().unwrap();
        self.sessions
            .expect_info()
            .with(mockall::predicate::eq(host))
            .returning(|_| Ok(serde_json::json!({ "attached": false })));
    }

    pub(crate) fn gone_on_end(&mut self) {
        self.sessions
            .expect_info()
            .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    }

    pub(crate) fn detached_until_ended(&mut self, host: &str) {
        let ended = Arc::new(AtomicBool::new(false));
        let seen = Arc::clone(&ended);
        self.sessions.expect_info().returning(move |id| {
            if seen.load(Ordering::SeqCst) {
                Err(ClientError::NotRunning(id.to_string()))
            } else {
                Ok(serde_json::json!({ "attached": false }))
            }
        });
        let host: prw_types::SessionId = host.parse().unwrap();
        self.sessions
            .expect_end()
            .with(mockall::predicate::eq(host))
            .times(1)
            .returning(move |_| {
                ended.store(true, Ordering::SeqCst);
                Ok(())
            });
    }

    pub(crate) fn ends(&mut self, host: &str, times: usize) {
        let host: prw_types::SessionId = host.parse().unwrap();
        self.sessions
            .expect_end()
            .with(mockall::predicate::eq(host))
            .times(times)
            .returning(|_| Ok(()));
    }

    pub(crate) fn watched(&mut self) {
        let state_dir = self.state_dir();
        Settings::put(
            &state_dir,
            &["repos"],
            serde_json::json!([{"name": "orders", "repo": "acme/orders"}]),
        )
        .unwrap();
        self.picture(&Picture {
            key: KEY.into(),
            head: "abc1230".parse().ok(),
            ..Picture::default()
        });
    }

    pub(crate) fn repo_gets_a_new_short_name(&mut self) {
        Settings::put(
            &self.state_dir(),
            &["repos"],
            serde_json::json!([{"name": "shop", "repo": "acme/orders"}]),
        )
        .unwrap();
        let shop = Repo {
            name: "shop".parse().unwrap(),
            ..repo()
        };
        self.ctx(|_, _, _, ctx| ctx.fold_old_rows(&[shop]).unwrap());
    }

    pub(crate) fn queued(&mut self) {
        self.opened();
        self.ctx(|_, _, _, ctx| ReviewPass::of(KEY).queue(ctx).unwrap());
    }

    pub(crate) fn opened(&mut self) {
        for (event, by) in [("seen_draft", "check"), ("new_head", "app")] {
            Call {
                tbl: "pr",
                key: KEY,
                event,
                by,
                version: None,
                why: Some(event),
                job_kind: None,
            }
            .send(&mut self.conn, &self.reg, NOW)
            .unwrap();
        }
    }

    pub(crate) fn running(&mut self, id: &str) {
        self.queued();
        let id = id.to_string();
        self.ctx(|_, _, _, ctx| {
            let pass = ReviewPass::of(KEY);
            pass.advance(ctx, PassEvent::Start, Who::App).unwrap();
            pass.started(ctx, &id, ByHand::No).unwrap();
        });
    }

    pub(crate) fn locked_by(&mut self, session: &str) {
        Settings::put(&self.state_dir(), &["me"], serde_json::json!("me")).unwrap();
        Lock {
            id: "old-lock".into(),
            session: session.into(),
            head: "abc1230".into(),
            step: 3,
            began: NOW - 600,
            at: NOW - 60,
            ..Lock::default()
        }
        .put(&mut self.conn, KEY)
        .unwrap();
    }

    pub(crate) fn swept_bodies(&mut self) -> Vec<String> {
        let mut mocks = Mocks::default();
        let bodies = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&bodies);
        mocks.host.expect_review_off().returning(|_, _, _| false);
        mocks
            .host
            .expect_edit_review()
            .returning(move |_, _, id, body| {
                kept.lock().unwrap().push(body.to_string());
                Wrote::Done(id.to_string())
            });
        mocks
            .host
            .expect_dismiss()
            .returning(|_, _, id, _| Wrote::Done(id.to_string()));
        self.ctx(|state_dir, sessions, programs, ctx| {
            let close = Close::of(state_dir, sessions, programs);
            let parts = ReviewParts {
                host: Some(&mocks.host),
                ..mocks.reviews(state_dir, sessions, programs)
            };
            parts.session_words(&mocks.host, &close).sweep(ctx)
        });
        let bodies = bodies.lock().unwrap();
        bodies.clone()
    }

    pub(crate) fn other_runs(&mut self) {
        let key = "orders#302";
        let id = "orders-302-review";
        self.picture(&Picture {
            key: key.into(),
            head: "def4560".parse().ok(),
            ..Picture::default()
        });
        self.ctx(|_, _, _, ctx| {
            PullRequest::first_seen(ctx, key, PrEvent::SeenOpen, Pr::WaitsForApproval).unwrap();
            let pass = ReviewPass::of(key);
            pass.queue(ctx).unwrap();
            pass.advance(ctx, PassEvent::Start, Who::App).unwrap();
            pass.started(ctx, id, ByHand::No).unwrap();
        });
        self.live(id, Kind::Review, "working", NOW - 60);
        self.conn
            .write(|tx| tx.exec("UPDATE sessions SET pr = ?1 WHERE id = ?2", [key, id]))
            .unwrap();
    }

    pub(crate) fn ctx<T>(
        &mut self,
        act: impl FnOnce(&StateDir, &MockSessions, &MockPrograms, &mut Ctx) -> T,
    ) -> T {
        let state_dir = StateDir::new(&self.dir);
        let mut ctx = Ctx::at(&mut self.conn, &self.reg, &state_dir, NOW);
        act(&state_dir, &self.sessions, &self.programs, &mut ctx)
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}
