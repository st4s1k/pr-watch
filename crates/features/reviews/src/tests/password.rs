use crate::parts::ReviewParts;
use crate::sessionworld::Mocks;
use prw_action::action::{Pass, PassMove};
use prw_action::wire::Args;
use prw_core::config::Settings;
use prw_core::githost::{Facts, MockGitHost, Wrote};
use prw_core::session::Kind;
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
    sw: crate::sessionworld::World,
    dir: PathBuf,
    conn: Db,
    reg: Registry,
    host: MockGitHost,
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
            sw: crate::sessionworld::World::new(name),
            dir,
            conn,
            reg,
            host: MockGitHost::new(),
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
            board: Err(prw_core::ticketboard::signedout::SignedOut::NothingSaved),
            sessions: &self.sw.sessions,
            programs: &self.sw.programs,
            claude: &mocks.claude,
            notifier: &mocks.notifier,
            resolve_login: true,
            include_mine: false,
        };
        let mut ctx = Ctx::at(&mut self.conn, &self.reg, &state_dir, NOW);
        PassWord::of(parts, Some("no git"), &args).run(&mut ctx, Ok(said))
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

#[test]
fn review_plan_commands_refuse_blocked_tool_names_and_do_not_save() {
    let mut w = World::new("plan-outward");
    w.record_for(SESSION_ID, OWN_PR);
    std::env::set_var("PR_WATCH_BACKGROUND", SESSION_ID);

    let run_plan = |w: &mut World, word: prw_action::action::PlanWord<'_>| {
        w.run(
            Pass::OnPr {
                repo: "orders",
                pr: "301",
                step: Ok(PassMove::Plan(Ok(word))),
            },
            &[],
        )
    };

    let err = run_plan(
        &mut w,
        prw_action::action::PlanWord::Limit("skipped because pr-watch lacked a checkout"),
    )
    .unwrap_err();
    assert_eq!(err.code, 1);
    assert!(err.line.contains("pr-watch"), "{}", err.line);

    let err = run_plan(
        &mut w,
        prw_action::action::PlanWord::Ask {
            source: "PR Watch notes",
            question: "Does it retry?",
        },
    )
    .unwrap_err();
    assert_eq!(err.code, 1);
    assert!(err.line.contains("PR Watch"), "{}", err.line);

    let err = run_plan(
        &mut w,
        prw_action::action::PlanWord::Ask {
            source: "diff",
            question: "Did Claude check migrations?",
        },
    )
    .unwrap_err();
    assert_eq!(err.code, 1);
    assert!(err.line.contains("Claude"), "{}", err.line);

    run_plan(
        &mut w,
        prw_action::action::PlanWord::Ask {
            source: "diff",
            question: "Does it retry?",
        },
    )
    .unwrap();

    let err = run_plan(
        &mut w,
        prw_action::action::PlanWord::Answer {
            n: 1,
            ok: true,
            words: "Verified in Antigravity",
            link: None,
        },
    )
    .unwrap_err();
    assert_eq!(err.code, 1);
    assert!(err.line.contains("Antigravity"), "{}", err.line);

    let err = run_plan(
        &mut w,
        prw_action::action::PlanWord::Searched {
            files: 2,
            lines: 40,
            found: 0,
            earlier: Some("Already noted by ticket-workflow"),
        },
    )
    .unwrap_err();
    assert_eq!(err.code, 1);
    assert!(err.line.contains("ticket-workflow"), "{}", err.line);

    let saved = Plan::load(&w.conn, OWN_PR).unwrap();
    assert_eq!(saved.limits, Vec::<String>::new());
    assert!(saved.searched.is_none());
    assert_eq!(saved.questions.len(), 1);
    assert_eq!(saved.questions[0].ok, None);
    assert_eq!(saved.questions[0].answer, "");
    std::env::remove_var("PR_WATCH_BACKGROUND");
}

#[test]
fn review_plan_commands_allow_pr_watch_names_on_pr_watch_repos() {
    let mut w = World::new("plan-outward-self");
    Settings::put(
        &StateDir::new(&w.dir),
        &["repos"],
        serde_json::json!([
            {"name": "pr-watch", "repo": "acme/pr-watch", "me": "me"}
        ]),
    )
    .unwrap();
    w.record_for("rev-prw-7", "pr-watch#7");
    std::env::set_var("PR_WATCH_BACKGROUND", "rev-prw-7");

    let out = w.run(
        Pass::OnPr {
            repo: "pr-watch",
            pr: "7",
            step: Ok(PassMove::Plan(Ok(prw_action::action::PlanWord::Limit(
                "checked pr-watch lock handling",
            )))),
        },
        &[],
    );
    assert!(out.is_ok(), "{out:?}");
    let saved = Plan::load(&w.conn, "pr-watch#7").unwrap();
    assert_eq!(saved.limits, vec!["checked pr-watch lock handling"]);
    std::env::remove_var("PR_WATCH_BACKGROUND");
}

#[test]
fn parallel_review_plan_updates_keep_every_question_and_edit() {
    use prw_action::action::PlanWord;
    use std::collections::BTreeSet;
    use std::sync::{Arc, Barrier};

    let dir = prw_types::fresh_dir("prw-rv-plan-parallel");
    let db_path = StateDir::new(&dir).db();
    let _init = store::open(&db_path).unwrap();
    let repo = crate::sessionworld::repo_on_github();

    let ask_count = 8usize;
    let limit_count = 3usize;
    let barrier = Arc::new(Barrier::new(ask_count + limit_count + 1));

    let mut ask_handles = Vec::new();
    for i in 0..ask_count {
        let path = db_path.clone();
        let repo = repo.clone();
        let barrier = Arc::clone(&barrier);
        ask_handles.push(std::thread::spawn(move || {
            let mut conn = store::open(&path).unwrap();
            let q = format!("Does path {i} handle retries?");
            barrier.wait();
            Plan::command(
                &mut conn,
                &repo,
                OWN_PR,
                Ok(PlanWord::Ask {
                    source: "diff",
                    question: &q,
                }),
            )
            .unwrap()
        }));
    }

    let mut other_handles = Vec::new();
    for i in 0..limit_count {
        let path = db_path.clone();
        let repo = repo.clone();
        let barrier = Arc::clone(&barrier);
        other_handles.push(std::thread::spawn(move || {
            let mut conn = store::open(&path).unwrap();
            let note = format!("limit {i} could not be checked");
            barrier.wait();
            Plan::command(&mut conn, &repo, OWN_PR, Ok(PlanWord::Limit(&note))).unwrap()
        }));
    }

    {
        let path = db_path.clone();
        let repo = repo.clone();
        let barrier = Arc::clone(&barrier);
        other_handles.push(std::thread::spawn(move || {
            let mut conn = store::open(&path).unwrap();
            barrier.wait();
            Plan::command(
                &mut conn,
                &repo,
                OWN_PR,
                Ok(PlanWord::Searched {
                    files: 4,
                    lines: 80,
                    found: 0,
                    earlier: None,
                }),
            )
            .unwrap()
        }));
    }

    let mut replies = BTreeSet::new();
    for handle in ask_handles {
        replies.insert(handle.join().unwrap());
    }
    for handle in other_handles {
        handle.join().unwrap();
    }

    let expected_replies: BTreeSet<String> = (1..=ask_count)
        .map(|n| format!("question {n} asked\n"))
        .collect();
    assert_eq!(replies, expected_replies);

    let conn = store::open(&db_path).unwrap();
    let saved = Plan::load(&conn, OWN_PR).unwrap();
    assert_eq!(saved.questions.len(), ask_count);
    let questions: BTreeSet<String> = saved.questions.iter().map(|q| q.q.clone()).collect();
    let expected_questions: BTreeSet<String> = (0..ask_count)
        .map(|i| format!("Does path {i} handle retries?"))
        .collect();
    assert_eq!(questions, expected_questions);
    assert_eq!(saved.limits.len(), limit_count);
    assert_eq!(saved.searched.as_ref().map(|s| s.files), Some(4));

    let ans_barrier = Arc::new(Barrier::new(ask_count));
    let mut ans_handles = Vec::new();
    for n in 1..=ask_count {
        let path = db_path.clone();
        let repo = repo.clone();
        let barrier = Arc::clone(&ans_barrier);
        ans_handles.push(std::thread::spawn(move || {
            let mut conn = store::open(&path).unwrap();
            let words = format!("checked question {n}");
            barrier.wait();
            Plan::command(
                &mut conn,
                &repo,
                OWN_PR,
                Ok(PlanWord::Answer {
                    n,
                    ok: true,
                    words: &words,
                    link: None,
                }),
            )
            .unwrap()
        }));
    }
    for handle in ans_handles {
        handle.join().unwrap();
    }

    let answered = Plan::load(&conn, OWN_PR).unwrap();
    for (idx, q) in answered.questions.iter().enumerate() {
        assert_eq!(q.ok, Some(true));
        assert_eq!(q.answer, format!("checked question {}", idx + 1));
    }
    let _ = std::fs::remove_dir_all(&dir);
}
