use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use prw_core::cli::provider::MockProvider;
use prw_core::config::Settings;
use prw_core::git::{Failed, MockGit};
use prw_core::githost::{MockGitHost, PrState, Wrote};
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::session::Kind;
use prw_core::sessions::MockSessions;
use prw_core::state::table_of;
use prw_core::table::Who;
use prw_pr::engine::{Ctx, PASS, PR};
use prw_pr::event::PrEvent;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_sessions::record::Record;
use prw_store::door::Call;
use prw_store::keep;
use prw_store::pass::Pass;
use prw_store::registry::Registry;
use prw_store::store::{self, Db};
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::rebases::Rebases;

pub(crate) const KEY: &str = "orders#167";
pub(crate) const BRANCH: &str = "ORD-5-the-thing";
pub(crate) const UPSTREAM: &str = "refs/remotes/origin/main";
pub(crate) const PARENT_BRANCH: &str = "ORD-4-the-parent";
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

pub(crate) fn letters(heard: &Mutex<Vec<String>>) -> Vec<String> {
    let heard = heard.lock().unwrap();
    let between = |sent: &String| {
        let letter = sent.split("\n-----").nth(1).unwrap();
        letter.trim_start().to_string()
    };
    heard.iter().map(between).collect()
}

pub(crate) const QUEUED: &[(&str, &str)] = &[("queue", "app")];
pub(crate) const RUNNING: &[(&str, &str)] = &[("queue", "app"), ("start", "app")];
pub(crate) const PAUSED: &[(&str, &str)] = &[("queue", "app"), ("start", "app"), ("pause", "app")];
pub(crate) const ENDING: &[(&str, &str)] = &[
    ("queue", "app"),
    ("start", "app"),
    ("end", "session:review"),
];

pub(crate) fn send_pass(conn: &mut Db, key: &str, events: &[(&str, &str)], at: i64) {
    let mut reg = Registry::default();
    reg.add(table_of::<Pass>());
    for &(event, by) in events {
        Call {
            tbl: PASS,
            key,
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(conn, &reg, at)
        .unwrap();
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

    pub fn hears(&mut self) -> Arc<Mutex<Vec<String>>> {
        let heard = Arc::new(Mutex::new(Vec::new()));
        let sent = Arc::clone(&heard);
        self.claude.expect_message().returning(move |_, text, _| {
            sent.lock().unwrap().push(text.to_string());
            Ok("SENT".into())
        });
        heard
    }

    pub fn signed_in(&mut self, login: &'static str) {
        self.host
            .expect_login()
            .returning(move |_| Ok(login.parse().unwrap()));
    }

    pub fn rebases_and_lands(&mut self, since: Option<&'static str>, said: &'static str) {
        self.rebases_and_lands_with(since, said, || {});
    }

    pub fn rebases_and_lands_with(
        &mut self,
        since: Option<&'static str>,
        said: &'static str,
        on_rebase: impl Fn() + Send + Sync + 'static,
    ) {
        let rebased = Arc::new(AtomicBool::new(false));
        let seen = Arc::clone(&rebased);
        self.git.expect_head().returning(move |_| {
            let moved = seen.load(Ordering::SeqCst);
            Ok(if moved { "bbbb222" } else { "0000111" }.parse().unwrap())
        });
        self.git
            .expect_rebase_onto()
            .withf(move |_, upstream, onto| upstream == UPSTREAM && onto.as_deref() == since)
            .times(1)
            .returning(move |_, _, _| {
                on_rebase();
                rebased.store(true, Ordering::SeqCst);
                Ok(())
            });
        self.signed_in("me");
        self.checked_out("0000111");
        self.git.expect_files().returning(|_, _| Ok(Vec::new()));
        self.host.expect_state().return_const(PrState::Open);
        self.host.expect_commits().returning(|_, _| {
            Ok(vec![prw_core::githost::CommitAuthor {
                login: "me".parse().ok(),
                email: "me@example.test".into(),
            }])
        });
        self.git
            .expect_is_ancestor()
            .returning(|_, old, new| old == "aaaa166" && new == "0000111");
        self.git
            .expect_merge_base()
            .returning(|_, _, _| Ok("aaaa166".parse().unwrap()));
        self.git
            .expect_range_diff()
            .returning(|_, _, _, _, _| Err(Failed::Said("no pairs".into())));
        self.git
            .expect_push_leased()
            .withf(|_, branch, read| branch == BRANCH && read.as_str() == "0000111")
            .times(1)
            .returning(|_, _, _| Ok(()));
        self.host
            .expect_comment_once()
            .withf(move |_, number, body| {
                *number == prw_types::PrNumber::new(167) && body.contains(said)
            })
            .times(1)
            .returning(|_, _, _| Wrote::Done(String::new()));
        self.host.expect_set_base().never();
    }

    pub fn solved_in(&mut self, folder: &Solved) {
        let Solved { head, rebase_open } = *folder;
        self.host.expect_state().return_const(PrState::Open);
        self.signed_in("me");
        self.git
            .expect_rebase_open()
            .returning(move |_| Ok(rebase_open));
        self.git
            .expect_head()
            .returning(move |_| Ok(head.parse().unwrap()));
        self.git.expect_detach().never();
        self.git.expect_rebase_onto().never();
    }

    pub fn pushes_the_solved_conflict_once(&mut self) {
        self.git
            .expect_push_leased()
            .withf(|_, branch, read| branch == BRANCH && read.as_str() == "0000111")
            .times(1)
            .returning(|_, _, _| Ok(()));
    }

    pub fn push_fails_once(&mut self) {
        let offline = || Failed::Said("no network".into());
        self.git
            .expect_push_leased()
            .times(1)
            .returning(move |_, _, _| Err(offline()));
        self.git
            .expect_remote_head()
            .returning(move |_, _| Err(offline()));
    }

    pub fn squash_merged(&mut self) {
        self.host.expect_merged_into().returning(|_, _| {
            Ok(vec![(
                prw_types::PrNumber::new(166),
                "aaaa166".parse().unwrap(),
            )])
        });
    }

    pub fn stands_on_the_merged_head(&mut self) {
        self.git
            .expect_commits_between()
            .withf(|_, main, head| main == UPSTREAM && head == "0000111")
            .returning(|_, _, _| {
                Ok(["0000111", "aaaa166"]
                    .map(|sha| sha.parse().unwrap())
                    .into())
            });
    }

    pub fn checked_out(&mut self, head: &'static str) {
        self.git
            .expect_default_branch()
            .returning(|_| "main".into());
        self.git.expect_rebasing().returning(|_| false);
        self.git.expect_rebase_open().returning(|_| Ok(false));
        self.git.expect_fetch().returning(|_, _| Ok(()));
        self.git.expect_has_commit().returning(|_, _| true);
        self.git
            .expect_resolve()
            .returning(move |_, name| match name {
                UPSTREAM => "aaaa111".parse().ok(),
                "HEAD" => "bbbb222".parse().ok(),
                _ => head.parse().ok(),
            });
    }
}

pub(crate) struct Solved {
    pub head: &'static str,
    pub rebase_open: bool,
}

impl Default for Solved {
    fn default() -> Solved {
        Solved {
            head: "bbbb222",
            rebase_open: false,
        }
    }
}

static WORLDS: AtomicUsize = AtomicUsize::new(0);

struct OwnedFolder(PathBuf);

impl Drop for OwnedFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub(crate) struct World {
    pub folder: PathBuf,
    pub state_dir: StateDir,
    pub conn: Db,
    pub reg: Registry,
    _owned: OwnedFolder,
}

impl World {
    pub fn new(name: &str) -> World {
        let n = WORLDS.fetch_add(1, Ordering::Relaxed);
        let folder =
            std::env::temp_dir().join(format!("prw-rebase-{}-{n}-{name}", std::process::id()));
        let state_dir = StateDir::new(&folder);
        std::env::set_var("HOME", &folder);
        std::env::set_var("CLAUDE_CONFIG_DIR", &folder);
        let conn = store::open(&state_dir.db()).unwrap();
        let mut reg = Registry::default();
        prw_pr::register(&mut reg);
        let owned = OwnedFolder(folder.clone());
        let world = World {
            folder,
            state_dir,
            conn,
            reg,
            _owned: owned,
        };
        let skill = world
            .state_dir
            .join("session-skills")
            .join("skills")
            .join("prw-pr-conflict");
        std::fs::create_dir_all(&skill).unwrap();
        std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-conflict\n---\n").unwrap();
        world.watches(&json!({"repo": "acme/orders", "name": "orders"}));
        world
    }

    pub fn behind(name: &str) -> World {
        let mut world = World::new(name);
        world.pr(KEY, Pr::BehindMain, picture("0000111"));
        world
    }

    pub fn moved_by_you(&self, event: &str) -> i64 {
        self.conn
            .rx()
            .query_row(
                "SELECT count(*) FROM moves WHERE key = ?1 AND event = ?2 AND \"by\" = 'you'",
                [KEY, event],
                |row| row.get(0),
            )
            .unwrap()
    }

    pub fn moves(&self, key: &str) -> i64 {
        self.conn
            .rx()
            .query_row("SELECT count(*) FROM moves WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .unwrap()
    }

    pub fn sessions(&self) -> usize {
        Record::all(&self.conn).unwrap().len()
    }

    pub fn watches(&self, repo: &Value) {
        let config = json!({"me": "me", "notifications": false,
            "auto_fix": {"on": true}, "solve_conflicts": {"on": true},
            "repos": [repo]});
        std::fs::write(self.state_dir.config(), config.to_string()).unwrap();
    }

    pub fn repo(&self) -> Repo {
        let mut repo = Settings::of(&self.state_dir)
            .repo(&"orders".parse().unwrap())
            .unwrap();
        repo.me = Some("me".parse().unwrap());
        repo
    }

    pub fn worktree(&self) -> PathBuf {
        let pr: PrKey = KEY.parse().unwrap();
        let place = self.state_dir.pr_worktree(&pr);
        let clone = self.state_dir.checkouts().join(".repos").join("orders");
        std::fs::create_dir_all(place.join(".git")).unwrap();
        std::fs::create_dir_all(clone.join(".git")).unwrap();
        place
    }

    pub fn pr(&mut self, key: &str, state: Pr, picture: Picture) {
        self.picture(key, picture);
        let seen = PrEvent::SeenDraft;
        PullRequest::first_seen(&mut self.ctx(NOW), key, seen, Pr::Draft).unwrap();
        self.enter(key, Pr::InReview);
        if state != Pr::InReview {
            self.enter(key, state);
        }
    }

    pub fn enter(&mut self, key: &str, to: Pr) {
        self.enter_by(key, to, Who::App);
    }

    pub fn enter_by(&mut self, key: &str, to: Pr, who: Who) {
        let mut ctx = self.ctx(NOW);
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
            .put_picture(PR, key, NOW, &facts)
            .unwrap();
    }

    pub fn damage_picture(&self, key: &str) {
        let damaged = self
            .conn
            .write(|tx| {
                tx.exec(
                    "UPDATE pictures SET facts = '{' WHERE tbl = ?1 AND key = ?2",
                    [PR, key],
                )
            })
            .unwrap();
        assert_eq!(damaged, 1, "no picture of {key} is kept");
    }

    pub fn damage_state(&self, key: &str) {
        self.damage(PR, key);
    }

    pub fn damage_pass(&self, key: &str) {
        self.damage(PASS, key);
    }

    fn damage(&self, tbl: &str, key: &str) {
        let damaged = self
            .conn
            .write(|tx| {
                tx.exec(
                    "UPDATE states SET state = 'no_such_state' WHERE tbl = ?1 AND key = ?2",
                    [tbl, key],
                )
            })
            .unwrap();
        assert_eq!(damaged, 1, "no {tbl} state of {key} is kept");
    }

    pub fn pictured(&mut self, key: &str) -> Picture {
        self.ctx(NOW).picture(key).unwrap()
    }

    pub fn your_session(&self, name: &str) {
        let sessions = self.folder.join("sessions");
        std::fs::create_dir_all(&sessions).unwrap();
        let listed = json!({
            "pid": std::process::id(),
            "sessionId": "yours-1",
            "cwd": "/w",
            "name": name,
            "status": "idle",
            "messagingSocketPath": "/run/claude/yours-1.sock",
        });
        std::fs::write(sessions.join("1.json"), listed.to_string()).unwrap();
    }

    pub fn your_session_ends(&self) {
        std::fs::remove_file(self.folder.join("sessions/1.json")).unwrap();
    }

    pub fn session(&mut self, folder: &str) {
        self.works_in(KEY, Kind::Fix, folder.into());
    }

    pub fn conflict_session(&mut self) {
        self.worktree();
        self.session_on(KEY, Kind::Conflict);
    }

    pub fn session_on(&mut self, key: &str, kind: Kind) {
        let place = self.state_dir.pr_worktree(&key.parse().unwrap());
        self.works_in(key, kind, place.to_string_lossy().into_owned());
    }

    fn works_in(&mut self, key: &str, kind: Kind, folder: String) {
        let pr: PrKey = key.parse().unwrap();
        let sid: prw_types::SessionId = format!("{}{}", kind.word(), pr.number()).parse().unwrap();
        let record = Record {
            kind,
            pr: key.into(),
            host: Some(sid.clone()),
            folder,
            ..Record::new(sid)
        };
        Record::claim(&mut self.conn, &record, false).unwrap();
    }

    pub fn started(&mut self) {
        self.keep_note("rebase-start", KEY, &format!("0000111 aaaa111 {UPSTREAM}"));
    }

    pub fn solved_at(&mut self, head: &str) {
        let note = format!("0000111 aaaa111 {UPSTREAM} {head}");
        self.keep_note("rebase-start", KEY, &note);
    }

    pub fn keep_note(&mut self, name: &str, key: &str, value: &str) {
        keep::Keep::on(&self.conn)
            .note_put(name, key, value)
            .unwrap();
    }

    pub fn break_note(&self, name: &str, key: &str) {
        self.cast_note(name, key, "BLOB");
    }

    pub fn mend_note(&self, name: &str, key: &str) {
        self.cast_note(name, key, "TEXT");
    }

    fn cast_note(&self, name: &str, key: &str, kind: &str) {
        let cast = format!("UPDATE serve SET value = CAST(value AS {kind}) WHERE name = ?1");
        let changed = self
            .conn
            .write(|tx| tx.exec(&cast, [format!("note:{name}:{key}")]))
            .unwrap();
        assert_eq!(changed, 1, "no {name} note of {key} is kept");
    }

    pub fn note(&self, name: &str, key: &str) -> Option<String> {
        keep::Keep::on(&self.conn).note_get(name, key).unwrap()
    }

    pub fn text_of_note(&self, name: &str, key: &str) -> String {
        self.conn
            .rx()
            .query_row(
                "SELECT CAST(value AS TEXT) FROM serve WHERE name = ?1",
                [format!("note:{name}:{key}")],
                |row| row.get(0),
            )
            .unwrap()
    }

    pub fn ctx(&mut self, now: i64) -> Ctx<'_> {
        let mut ctx = Ctx::at(&mut self.conn, &self.reg, &self.state_dir, now);
        ctx.auto_work.fix = true;
        ctx.auto_work.push = true;
        ctx.auto_branch.rebase = true;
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
