use crate::parts::ReviewParts;
use crate::sessionworld::Mocks;
use prw_action::action::{Pass, PassMove};
use prw_action::wire::Args;
use prw_core::config::Settings;
use prw_core::githost::{Facts, MockGitHost, Wrote};
use prw_core::programs::MockPrograms;
use prw_core::session::Kind;
use prw_core::sessions::MockSessions;
use prw_core::ticketboard::MockTicketBoard;
use prw_pr::engine::Ctx;
use prw_sessions::record::Record;
use prw_store::registry::Registry;
use prw_store::store::{self, Db};
use prw_types::statedir::StateDir;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use super::*;

static RUN: AtomicU32 = AtomicU32::new(0);

const OWN_PR: &str = "orders#301";
const OTHER_SAME_REPO: &str = "orders#302";
const OTHER_REPO_PR: &str = "billing#9";
const SESSION_ID: &str = "rev-orders-301";
const NOW: i64 = 1_000_000;

struct World {
    dir: PathBuf,
    conn: Db,
    reg: Registry,
    host: MockGitHost,
    sessions: MockSessions,
    programs: MockPrograms,
    board: MockTicketBoard,
}

impl World {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "prw-rv-pw-{}-{}-{name}",
            std::process::id(),
            RUN.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let state_dir = StateDir::new(&dir);
        let conn = store::open(&state_dir.db()).unwrap();
        Settings::put(
            &state_dir,
            &["repos"],
            serde_json::json!([
                {"name": "orders", "repo": "acme/orders", "me": "me"},
                {"name": "billing", "repo": "acme/billing", "me": "me"}
            ]),
        )
        .unwrap();
        let mut reg = Registry::default();
        prw_pr::register(&mut reg);
        crate::register(&mut reg);
        Self {
            dir,
            conn,
            reg,
            host: MockGitHost::new(),
            sessions: MockSessions::new(),
            programs: MockPrograms::new(),
            board: MockTicketBoard::new(),
        }
    }

    fn record_for(&mut self, id: &str, pr: &str) {
        let sid: prw_types::SessionId = id.parse().unwrap();
        let record = Record {
            kind: Kind::Review,
            pr: pr.into(),
            host: Some(sid.clone()),
            since: NOW - 60,
            began: NOW - 60,
            state: "working".into(),
            ..Record::new(sid)
        };
        Record::claim(&mut self.conn, &record, false).unwrap();
    }

    fn file(&self, name: &str, text: &str) -> String {
        std::fs::create_dir_all(&self.dir).unwrap();
        let file = self.dir.join(name);
        std::fs::write(&file, text).unwrap();
        file.to_string_lossy().into_owned()
    }

    fn run(&mut self, said: Pass<'_>, args: &[&str]) -> Reply {
        let state_dir = StateDir::new(&self.dir);
        let raw: Vec<String> = args.iter().map(|s| (*s).to_string()).collect();
        let args = Args::parse(&raw).unwrap();
        let mocks = Mocks::default();
        let parts = ReviewParts {
            state_dir: &state_dir,
            host: Some(&self.host),
            git: None,
            board: Some(&self.board),
            sessions: &self.sessions,
            programs: &self.programs,
            claude: &mocks.claude,
            notifier: &mocks.notifier,
            resolve_login: true,
            include_mine: false,
        };
        let mut ctx = Ctx {
            conn: &mut self.conn,
            state_dir: &state_dir,
            reg: &self.reg,
            now: NOW,
            auto_work: prw_store::check::AutoWork {
                fix: false,
                push: false,
            },
            auto_branch: prw_store::check::AutoBranch {
                merge: false,
                rebase: false,
            },
        };
        PassWord::of(parts, None, Some("no git"), &args).run(&mut ctx, Ok(said))
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn review_session_words_refuse_other_pr_in_same_or_other_repo() {
    let mut w = World::new("other");
    w.record_for(SESSION_ID, OWN_PR);
    std::env::set_var("PR_WATCH_BACKGROUND", SESSION_ID);
    let body = w.file("body.md", "Finding.\n");

    let cases: Vec<(Pass<'_>, &[&str], &str)> = vec![
        (
            Pass::OnPr {
                repo: "orders",
                pr: "302",
                step: Ok(PassMove::Claim),
            },
            &["--full"],
            OTHER_SAME_REPO,
        ),
        (
            Pass::OnPr {
                repo: "orders",
                pr: "302",
                step: Ok(PassMove::StartPass),
            },
            &[],
            OTHER_SAME_REPO,
        ),
        (
            Pass::OnPr {
                repo: "orders",
                pr: "302",
                step: Ok(PassMove::Heartbeat),
            },
            &["--step", "2"],
            OTHER_SAME_REPO,
        ),
        (
            Pass::OnPr {
                repo: "orders",
                pr: "302",
                step: Ok(PassMove::Post(&body)),
            },
            &[],
            OTHER_SAME_REPO,
        ),
        (
            Pass::Reply {
                repo: "orders",
                pr: "302",
                thread: "t-1",
                file: &body,
            },
            &[],
            OTHER_SAME_REPO,
        ),
        (
            Pass::OnPr {
                repo: "orders",
                pr: "302",
                step: Ok(PassMove::Edit {
                    comment: "c-1",
                    file: &body,
                }),
            },
            &[],
            OTHER_SAME_REPO,
        ),
        (
            Pass::OnPr {
                repo: "orders",
                pr: "302",
                step: Ok(PassMove::EndPass),
            },
            &["--head", "abc1234", "--verdict", "approve"],
            OTHER_SAME_REPO,
        ),
        (
            Pass::OnPr {
                repo: "billing",
                pr: "9",
                step: Ok(PassMove::Claim),
            },
            &["--full"],
            OTHER_REPO_PR,
        ),
        (
            Pass::Reply {
                repo: "billing",
                pr: "9",
                thread: "t-1",
                file: &body,
            },
            &[],
            OTHER_REPO_PR,
        ),
    ];

    for (pass, args, expected_key) in cases {
        let err = w.run(pass, args).unwrap_err();
        assert_eq!(err.line, format!("{expected_key} is not your PR"));
    }
    assert!(SessionWords::pass_head(&w.conn, OTHER_SAME_REPO, SESSION_ID, NOW).is_none());
    assert!(SessionWords::pass_head(&w.conn, OTHER_REPO_PR, SESSION_ID, NOW).is_none());
    std::env::remove_var("PR_WATCH_BACKGROUND");
}

#[test]
fn review_session_words_allow_its_own_pr() {
    let mut w = World::new("own");
    w.record_for(SESSION_ID, OWN_PR);
    std::env::set_var("PR_WATCH_BACKGROUND", SESSION_ID);
    w.host.expect_facts().returning(|_, _| {
        Ok(Facts {
            open: true,
            head: "a000301".parse().unwrap(),
            author: "ann".parse().unwrap(),
            base: "main".into(),
            default_branch: "main".into(),
        })
    });
    w.host
        .expect_reply()
        .times(1)
        .returning(|_, _, _, _| Wrote::Done(String::new()));
    let body = w.file("reply.md", "Looks good.\n");

    let claimed = w.run(
        Pass::OnPr {
            repo: "orders",
            pr: "301",
            step: Ok(PassMove::Claim),
        },
        &["--full"],
    );
    assert!(claimed.is_ok(), "{claimed:?}");

    let replied = w.run(
        Pass::Reply {
            repo: "orders",
            pr: "301",
            thread: "t-1",
            file: &body,
        },
        &[],
    );
    assert!(replied.is_ok(), "{replied:?}");
    std::env::remove_var("PR_WATCH_BACKGROUND");
}

#[test]
fn reply_and_resolve_by_hand_without_background_env_pass() {
    let mut w = World::new("byhand");
    std::env::remove_var("PR_WATCH_BACKGROUND");
    w.host
        .expect_reply()
        .times(1)
        .returning(|_, _, _, _| Wrote::Done(String::new()));
    w.host
        .expect_thread_starter()
        .times(1)
        .returning(|_, _| Ok(Some("me".parse().unwrap())));
    w.host
        .expect_resolve()
        .times(1)
        .returning(|_, _| Wrote::Done(String::new()));
    let body = w.file("reply.md", "Done.\n");

    let replied = w.run(
        Pass::Reply {
            repo: "orders",
            pr: "302",
            thread: "t-1",
            file: &body,
        },
        &[],
    );
    assert!(replied.is_ok(), "{replied:?}");

    let resolved = w.run(
        Pass::Resolve {
            repo: "orders",
            thread: "t-1",
        },
        &[],
    );
    assert!(resolved.is_ok(), "{resolved:?}");
}

#[test]
fn unknown_background_session_is_refused() {
    let mut w = World::new("unknown");
    std::env::set_var("PR_WATCH_BACKGROUND", "no-such-session");
    let body = w.file("reply.md", "Hi.\n");

    let err = w
        .run(
            Pass::OnPr {
                repo: "orders",
                pr: "301",
                step: Ok(PassMove::Claim),
            },
            &["--full"],
        )
        .unwrap_err();
    assert_eq!(err.line, format!("{OWN_PR} is not your PR"));

    let err = w
        .run(
            Pass::Reply {
                repo: "orders",
                pr: "301",
                thread: "t-1",
                file: &body,
            },
            &[],
        )
        .unwrap_err();
    assert_eq!(err.line, format!("{OWN_PR} is not your PR"));

    let err = w
        .run(
            Pass::Resolve {
                repo: "orders",
                thread: "t-1",
            },
            &[],
        )
        .unwrap_err();
    assert_eq!(err.line, "orders is not your PR");
    std::env::remove_var("PR_WATCH_BACKGROUND");
}

#[test]
fn status_and_tidy_stay_open_for_other_pr() {
    let mut w = World::new("readonly");
    w.record_for(SESSION_ID, OWN_PR);
    std::env::set_var("PR_WATCH_BACKGROUND", SESSION_ID);

    let status = w.run(
        Pass::Status {
            repo: "orders",
            pr: "302",
        },
        &[],
    );
    assert!(status.is_ok(), "{status:?}");

    let tidy = w.run(Pass::Tidy, &[]);
    assert!(tidy.is_ok(), "{tidy:?}");
    std::env::remove_var("PR_WATCH_BACKGROUND");
}

#[test]
fn a_repo_with_no_name_in_the_config_takes_it_from_the_store_not_from_github() {
    prw_core::login::LoginCache::clear();
    let mut w = World::new("login-from-store");
    Settings::put(
        &StateDir::new(&w.dir),
        &["repos"],
        serde_json::json!([{"name": "ledger", "repo": "acme/ledger"}]),
    )
    .unwrap();
    prw_store::loginnote::LoginNote::on(&w.conn).keep(
        "github.com",
        &"alice".parse().unwrap(),
        NOW - 600,
    );
    w.host.expect_login().never();

    let status = w.run(
        Pass::Status {
            repo: "ledger",
            pr: "5",
        },
        &[],
    );
    assert!(status.is_ok(), "{status:?}");
}
