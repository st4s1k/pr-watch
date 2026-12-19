use super::*;
use crate::claim::Triage;
use prw_core::githost::MockGitHost;
use prw_core::githost::{Facts, HostReview, Why};
use prw_core::programs::MockPrograms;
use prw_core::session::ClientError;
use prw_core::sessions::MockSessions;
use prw_store::door::Call;
use prw_store::registry::Registry;
use prw_store::store;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

fn thread(link: &str, resolved: bool) -> Thread {
    Thread {
        id: "t".into(),
        resolved_by: resolved.then(|| "ann".parse().unwrap()),
        outdated: false,
        place: "a.rs:1".into(),
        link: format!("https://x/pull/1#{link}"),
        urls: Vec::new(),
        comments: vec![],
    }
}

#[test]
fn a_line_is_left_out_only_when_every_thread_it_links_is_resolved() {
    let threads = [
        thread("discussion_r1", true),
        thread("discussion_r2", false),
    ];
    let left_out = |line: &str| Thread::all_resolved(&threads, line);
    assert!(left_out("- [a](https://x/pull/1#discussion_r1) fixed"));
    assert!(!left_out(
        "- [a](https://x/pull/1#discussion_r1) and [b](https://x/pull/1#discussion_r2)"
    ));
    assert!(!left_out("- [c](https://x/pull/1#discussion_r3) unknown"));
    assert!(!left_out(
        "- [a](https://x/pull/1#discussion_r11) longer number"
    ));
    assert!(!left_out("- a plain line"));
}

#[test]
fn a_head_left_with_only_blank_lines_goes_with_its_resolved_lines() {
    let threads = [thread("discussion_r11", true)];
    let note =
        "**Still open:**\n\n- [x](https://x/pull/1#discussion_r11) resolved\n\n**Spec**\n- ask";
    assert_eq!(EndPass::without_resolved(note, &threads), "**Spec**\n- ask");
}

#[test]
fn the_triage_note_starts_with_the_line_pr_watch_builds_and_the_sessions_file_goes_under_it() {
    let head = "abc1234def5678";
    assert_eq!(
        EndPass::framed(head, false, "Fixed in `def5678`.\n"),
        "**Triage: head `abc1234`.** Nothing outstanding.\n\nFixed in `def5678`."
    );
    assert_eq!(
        EndPass::framed(head, false, ""),
        "**Triage: head `abc1234`.** Nothing outstanding."
    );
    assert_eq!(
        EndPass::framed(head, true, "Fix the guard."),
        "**Triage: head `abc1234`.**\n\nFix the guard."
    );
}

#[test]
fn the_built_first_line_passes_the_writing_check() {
    for open in [true, false] {
        let note = EndPass::framed("abc1234def", open, "");
        let (lines, _) = prw_writing::Check {
            path: "note",
            text: &note,
        }
        .report();
        assert!(
            !lines.iter().any(|l| l.contains("unslop 13")),
            "{note}: {lines:?}"
        );
    }
}

#[test]
fn a_triage_line_the_session_wrote_itself_is_dropped_so_the_note_has_one_first_line() {
    let head = "abc1234def5678";
    let text = "**Triage: head `abc1234`.** Nothing outstanding.\n\n- a point";
    assert_eq!(
        EndPass::framed(head, false, text),
        "**Triage: head `abc1234`.** Nothing outstanding.\n\n- a point"
    );
    assert_eq!(
        EndPass::framed(
            head,
            false,
            "**Triage: head `abc1234`.** Nothing outstanding.\n"
        ),
        "**Triage: head `abc1234`.** Nothing outstanding."
    );
}

#[test]
fn text_without_a_triage_line_is_unchanged() {
    let text = "- a point\n- **Triage: head `abc1234`.** later line stays";
    assert_eq!(
        EndPass::framed("abc1234def5678", true, text),
        format!("**Triage: head `abc1234`.**\n\n{text}")
    );
}

#[test]
fn a_head_line_in_any_form_and_a_first_nothing_outstanding_are_dropped_once() {
    let text = "Head [2601473](https://example.test/c/2601473)\n\nNothing outstanding. The new commit adds a blank line only.";
    assert_eq!(
        EndPass::framed("2601473abcdef", false, text),
        "**Triage: head `2601473`.** Nothing outstanding.\n\nThe new commit adds a blank line only."
    );
    for line in [
        "**Head `2601473`**",
        "head: 2601473",
        "Triage: head 2601473.",
    ] {
        assert_eq!(
            EndPass::framed("2601473abcdef", true, &format!("{line}\nFix it.")),
            "**Triage: head `2601473`.**\n\nFix it."
        );
    }
}

#[test]
fn with_a_thread_open_the_sessions_nothing_outstanding_stays() {
    assert_eq!(
        EndPass::framed("abc1234def", true, "Nothing outstanding."),
        "**Triage: head `abc1234`.**\n\nNothing outstanding."
    );
}

#[test]
fn a_first_line_that_only_starts_with_head_stays() {
    assert_eq!(
        EndPass::framed("abc1234def", true, "Headers are wrong."),
        "**Triage: head `abc1234`.**\n\nHeaders are wrong."
    );
}

static RUN: AtomicU32 = AtomicU32::new(0);

const KEY: &str = "orders#301";
const NOW: i64 = 1_000_000;

struct World {
    dir: PathBuf,
    conn: Db,
    reg: Registry,
    host: MockGitHost,
    programs: MockPrograms,
    sessions: MockSessions,
    listed: Arc<Mutex<Vec<HostReview>>>,
}

impl World {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "prw-rv-endpass-{}-{}",
            std::process::id(),
            RUN.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let conn = store::open(&StateDir::new(&dir).db()).unwrap();
        let mut reg = Registry::default();
        prw_pr::register(&mut reg);
        crate::register(&mut reg);
        let mut w = Self {
            dir,
            conn,
            reg,
            host: MockGitHost::new(),
            programs: MockPrograms::new(),
            sessions: Self::sessions(),
            listed: Arc::new(Mutex::new(vec![HostReview {
                id: 9001,
                by: Some("me".into()),
                state: "DISMISSED".into(),
                commit: "a000301".into(),
                body: "**Reviewed** · a000301 · finished 10:00 UTC".into(),
                ..HostReview::default()
            }])),
        };
        w.running();
        w
    }

    fn running(&mut self) {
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
        self.run(|_, ctx| {
            let pass = ReviewPass::of(KEY);
            pass.queue(ctx).unwrap();
            pass.advance(ctx, PassEvent::Start, Who::App).unwrap();
            pass.started(ctx, "s1", false).unwrap();
        });
        Claim::take(
            &mut self.conn,
            KEY,
            &Claim::new("s1", "a000301", "ann", NOW),
            false,
        )
        .unwrap();
        Plan {
            limits: vec!["checked nothing more".into()],
            ..Plan::default()
        }
        .save(&mut self.conn, KEY)
        .unwrap();
        Lock {
            id: "9001".into(),
            session: "s1".into(),
            head: "a000301".into(),
            step: 6,
            began: NOW - 600,
            at: NOW - 60,
            ..Lock::default()
        }
        .put(&mut self.conn, KEY)
        .unwrap();
    }

    fn facts(&mut self, head: &str, base: &str) {
        let (head, base) = (head.to_string(), base.to_string());
        self.host.expect_facts().returning(move |_, _| {
            Ok(Facts {
                open: true,
                head: head.parse().unwrap(),
                author: "ann".parse().unwrap(),
                base: base.clone(),
                default_branch: "main".into(),
            })
        });
    }

    fn full(&self) {
        std::fs::write(
            StateDir::new(&self.dir).config(),
            r#"{"me": "me", "review_level": "full", "auto_approve": true,
                "repos": [{"repo": "acme/orders", "name": "orders"}]}"#,
        )
        .unwrap();
    }

    fn no_threads(&mut self) {
        self.host.expect_threads().returning(|_, _| Ok(vec![]));
    }

    fn list(&self, review: HostReview) {
        self.listed.lock().unwrap().push(review);
    }

    fn approved_before(&self) {
        self.list(HostReview {
            id: 1,
            by: Some("me".into()),
            state: "APPROVED".into(),
            commit: "a000301".into(),
            ..HostReview::default()
        });
    }

    fn lock_comes_off(&mut self) {
        let listed = Arc::clone(&self.listed);
        self.host
            .expect_reviews()
            .returning(move |_, _| Ok(listed.lock().unwrap().clone()));
        self.host.expect_review_off().returning(|_, _, _| false);
        self.host
            .expect_edit_review()
            .withf(|_, _, id, _| id == "9001")
            .times(1)
            .returning(|_, _, _, _| Wrote::Done("9001".into()));
        self.host
            .expect_dismiss()
            .withf(|_, _, id, _| id == "9001")
            .times(1)
            .returning(|_, _, _, _| Wrote::Done(String::new()));
    }

    fn sessions() -> MockSessions {
        let mut sessions = MockSessions::new();
        sessions
            .expect_info()
            .returning(|id| Err(ClientError::NotRunning(id.to_string())));
        sessions
    }

    fn run<T>(&mut self, act: impl FnOnce(&EndPass, &mut Ctx) -> T) -> T {
        let state_dir = StateDir::new(&self.dir);
        let mocks = crate::sessionworld::Mocks::default();
        let close = Close::of(&state_dir, &self.sessions, &self.programs);
        let parts = ReviewParts {
            host: Some(&self.host),
            ..mocks.reviews(&state_dir, &self.sessions, &self.programs)
        };
        let end = parts.end_pass(&self.host, &close);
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
        act(&end, &mut ctx)
    }

    fn end(&mut self, verdict: &str) -> Result<String, Failure> {
        self.run(|end, ctx| {
            end.run(
                ctx,
                &repo(),
                &pr(),
                &Ask {
                    session: "s1",
                    head: "a000301",
                    verdict,
                    note: None,
                    no_mark: false,
                },
            )
        })
    }

    fn asked(&mut self) {
        self.asked_as("comment", false);
    }

    fn asked_as(&mut self, verdict: &str, no_mark: bool) {
        self.programs
            .expect_prw()
            .returning(|_, _| Err(std::io::Error::other("not here")));
        let _ = self.run(|end, ctx| {
            end.run(
                ctx,
                &repo(),
                &pr(),
                &Ask {
                    session: "s1",
                    head: "a000301",
                    verdict,
                    note: None,
                    no_mark,
                },
            )
        });
    }

    fn approves(&mut self, times: usize) {
        self.host
            .expect_approve()
            .withf(|_, number, head| {
                *number == prw_types::PrNumber::new(301) && head.as_str() == "a000301"
            })
            .times(times)
            .returning(|_, _, _| Wrote::Done("5503".into()));
    }

    fn finish(&mut self) {
        self.run(|end, ctx| end.finish(ctx, &repo(), &pr()))
            .unwrap();
    }

    fn reviewed(&self) -> Option<String> {
        Claim::reviewed(&self.conn, KEY).unwrap()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn repo() -> Repo {
    Repo {
        repo: "acme/orders".parse().unwrap(),
        name: "orders".parse().unwrap(),
        host: "github.com".into(),
        me: "me".parse().ok(),
        folder: String::new(),
    }
}

fn pr() -> PrKey {
    KEY.parse().unwrap()
}

const NOTHING_OUT: &str = "**Triage: head `a000301`.** Nothing outstanding.";

#[test]
fn an_approval_off_the_default_branch_is_refused_and_nothing_starts() {
    let mut w = World::new();
    w.full();
    w.facts("a000301", "release");
    w.no_threads();
    let said = w.end("approve");
    assert!(said
        .unwrap_err()
        .line
        .contains("Base is not the default branch"));
}

#[test]
fn a_request_when_every_open_finding_is_already_there_is_refused() {
    let mut w = World::new();
    w.full();
    w.host.expect_threads().returning(|_, _| {
        Ok(vec![Thread {
            comments: vec![("me".into(), format!("{}Drop this.", Thread::EXISTING))],
            ..thread("a", false)
        }])
    });
    let said = w.end("request");
    assert!(said.unwrap_err().line.contains("Already there"));
}

#[test]
fn an_end_starts_the_posting_once_with_its_pr_and_state_folder() {
    let mut w = World::new();
    let folder = w.dir.to_string_lossy().into_owned();
    w.programs
        .expect_prw()
        .withf(move |tool, args| {
            *tool == prw_core::session::Tool::PrWatch
                && args
                    == [
                        "review",
                        "finish",
                        "orders",
                        "301",
                        "--state-dir",
                        folder.as_str(),
                    ]
        })
        .times(1)
        .returning(|_, _| Err(std::io::Error::other("not here")));
    let said = w.end("comment");
    assert_eq!(said.unwrap_err().line, "the posting cannot start: not here");
}

#[test]
fn a_comment_end_posts_one_verdict_takes_the_lock_off_and_marks_the_head() {
    let mut w = World::new();
    w.asked();
    w.facts("a000301", "main");
    w.no_threads();
    w.lock_comes_off();
    w.host
        .expect_review()
        .withf(|_, number, event, head, body, inline| {
            *number == prw_types::PrNumber::new(301)
                && *event == ReviewEvent::Comment
                && head.as_str() == "a000301"
                && body == NOTHING_OUT
                && inline.is_empty()
        })
        .times(1)
        .returning(|_, _, _, _, _, _| Wrote::Done("5502".into()));
    w.finish();
    assert_eq!(w.reviewed(), Some("a000301".into()));
    assert_eq!(
        Triage::get(&w.conn, KEY).unwrap(),
        Some(Triage {
            id: "5502".into(),
            review: true
        })
    );
    assert!(Lock::get(&w.conn, KEY).unwrap().is_none());
}

#[test]
fn a_head_that_moved_gets_no_verdict_and_the_read_head_is_marked() {
    let mut w = World::new();
    w.asked();
    w.facts("a000302", "main");
    w.lock_comes_off();
    w.finish();
    assert_eq!(w.reviewed(), Some("a000301".into()));
}

#[test]
fn a_comment_review_that_timed_out_but_landed_is_found_and_not_posted_twice() {
    let mut w = World::new();
    w.asked();
    w.facts("a000301", "main");
    w.no_threads();
    w.lock_comes_off();
    w.host
        .expect_review()
        .times(1)
        .returning(|_, _, _, _, _, _| Wrote::Unsure(Why("timed out".into())));
    w.list(HostReview {
        id: 5503,
        by: Some("me".into()),
        state: "COMMENTED".into(),
        commit: "a000301".into(),
        body: NOTHING_OUT.into(),
        ..HostReview::default()
    });
    w.finish();
    assert_eq!(
        Triage::get(&w.conn, KEY).unwrap().map(|triage| triage.id),
        Some("5503".into())
    );
    assert_eq!(w.reviewed(), Some("a000301".into()));
}

#[test]
fn a_triage_from_an_earlier_pass_is_folded_once_when_the_next_one_lands() {
    let mut w = World::new();
    Triage {
        id: "4400".into(),
        review: true,
    }
    .put(&mut w.conn, KEY)
    .unwrap();
    w.asked();
    w.facts("a000301", "main");
    w.no_threads();
    w.lock_comes_off();
    w.host
        .expect_review()
        .times(1)
        .returning(|_, _, _, _, _, _| Wrote::Done("5502".into()));
    w.host
        .expect_hide_review()
        .withf(|_, number, id| *number == prw_types::PrNumber::new(301) && id == "4400")
        .times(1)
        .returning(|_, _, _| Wrote::Done(String::new()));
    w.finish();
    assert_eq!(w.reviewed(), Some("a000301".into()));
}

#[test]
fn a_deleted_old_triage_note_does_not_fail_the_end() {
    let mut w = World::new();
    Triage {
        id: "7001".into(),
        review: false,
    }
    .put(&mut w.conn, KEY)
    .unwrap();
    w.asked();
    w.facts("a000301", "main");
    w.no_threads();
    w.lock_comes_off();
    w.host
        .expect_review()
        .times(1)
        .returning(|_, _, _, _, _, _| Wrote::Done("5502".into()));
    w.host
        .expect_delete_comment()
        .withf(|_, id| id == "7001")
        .times(1)
        .returning(|_, _| Wrote::Refused(Why("HTTP 404".into())));
    w.finish();
    assert_eq!(w.reviewed(), Some("a000301".into()));
}

#[test]
fn resume_finishes_stuck_end_pass_without_me_in_config() {
    let mut w = World::new();
    std::fs::write(
        StateDir::new(&w.dir).config(),
        r#"{"repos": [{"repo": "acme/orders", "name": "orders"}]}"#,
    )
    .unwrap();
    w.asked();
    w.facts("a000301", "main");
    w.no_threads();
    w.lock_comes_off();
    w.host
        .expect_review()
        .withf(|repo, _, _, _, _, _| {
            repo.me.as_ref().map(prw_types::GitLogin::as_str) == Some("me")
        })
        .times(1)
        .returning(|_, _, _, _, _, _| Wrote::Done("5502".into()));
    w.host
        .expect_login()
        .withf(|host| host == "github.com")
        .returning(|_| Ok("me".parse().unwrap()));
    let state_dir = StateDir::new(&w.dir);
    let mocks = crate::sessionworld::Mocks::default();
    let close = Close::of(&state_dir, &w.sessions, &w.programs);
    let parts = ReviewParts {
        host: Some(&w.host),
        resolve_login: true,
        ..mocks.reviews(&state_dir, &w.sessions, &w.programs)
    };
    let end = parts.end_pass(&w.host, &close);
    let mut ctx = Ctx {
        conn: &mut w.conn,
        state_dir: &state_dir,
        reg: &w.reg,
        now: NOW + ABANDONED + 10,
        auto_work: prw_store::check::AutoWork {
            fix: false,
            push: false,
        },
        auto_branch: prw_store::check::AutoBranch {
            merge: false,
            rebase: false,
        },
    };
    end.resume(&mut ctx);
    assert_eq!(w.reviewed(), Some("a000301".into()));
}

#[test]
fn a_clean_full_pass_off_the_default_base_offers() {
    let mut w = World::new();
    w.full();
    w.asked();
    w.facts("a000301", "release");
    w.no_threads();
    w.lock_comes_off();
    w.host
        .expect_review()
        .times(1)
        .returning(|_, _, _, _, _, _| Wrote::Done("5502".into()));
    w.finish();
    assert_eq!(
        Claim::offered(&w.conn, KEY).unwrap(),
        Some("a000301".into())
    );
}

#[test]
fn no_mark_keeps_the_last_finished_head() {
    let mut w = World::new();
    prw_pr::engine::PassEnded::keep(&w.conn, KEY, "old0001", NOW - 100).unwrap();
    w.programs
        .expect_prw()
        .returning(|_, _| Err(std::io::Error::other("not here")));
    let _ = w.run(|end, ctx| {
        end.run(
            ctx,
            &repo(),
            &pr(),
            &Ask {
                session: "s1",
                head: "a000301",
                verdict: "none",
                note: None,
                no_mark: true,
            },
        )
    });
    w.facts("a000301", "main");
    w.lock_comes_off();
    w.finish();
    assert_eq!(
        prw_store::keep::Keep::on(&w.conn)
            .note_get(prw_pr::engine::PASS_ENDED, KEY)
            .unwrap(),
        Some("old0001".into())
    );
}

#[test]
fn a_clean_rereview_on_the_same_head_restores_the_dropped_approval() {
    let mut w = World::new();
    std::fs::write(
        StateDir::new(&w.dir).config(),
        r#"{"me": "me", "review_level": "full", "auto_approve": false,
            "repos": [{"repo": "acme/orders", "name": "orders"}]}"#,
    )
    .unwrap();
    Claim::drop_approval(&mut w.conn, KEY, Some("a000301")).unwrap();
    w.asked();
    w.facts("a000301", "main");
    w.no_threads();
    w.lock_comes_off();
    w.approved_before();
    w.host
        .expect_review()
        .times(1)
        .returning(|_, _, _, _, _, _| Wrote::Done("5502".into()));
    w.approves(1);
    w.finish();
    assert_eq!(Claim::dropped(&w.conn, KEY).unwrap(), None);
    assert_eq!(Claim::offered(&w.conn, KEY).unwrap(), None);
}

#[test]
fn a_rereview_with_findings_holding_approval_keeps_the_dropped_approval() {
    let mut w = World::new();
    std::fs::write(
        StateDir::new(&w.dir).config(),
        r#"{"me": "me", "review_level": "full", "auto_approve": false,
            "repos": [{"repo": "acme/orders", "name": "orders"}]}"#,
    )
    .unwrap();
    Claim::drop_approval(&mut w.conn, KEY, Some("a000301")).unwrap();
    w.programs
        .expect_prw()
        .returning(|_, _| Err(std::io::Error::other("not here")));
    let _ = w.run(|end, ctx| {
        end.run(
            ctx,
            &repo(),
            &pr(),
            &Ask {
                session: "s1",
                head: "a000301",
                verdict: "comment",
                note: Some("**Spec**\n- missing check".into()),
                no_mark: false,
            },
        )
    });
    w.facts("a000301", "main");
    w.no_threads();
    w.lock_comes_off();
    w.approved_before();
    w.approves(0);
    w.host
        .expect_review()
        .times(1)
        .returning(|_, _, _, _, _, _| Wrote::Done("5502".into()));
    w.finish();
    assert_eq!(
        Claim::dropped(&w.conn, KEY).unwrap(),
        Some("a000301".into())
    );
    assert_eq!(Claim::offered(&w.conn, KEY).unwrap(), None);
}

#[test]
fn a_clean_rereview_on_a_moved_head_does_not_restore_the_dropped_approval() {
    let mut w = World::new();
    std::fs::write(
        StateDir::new(&w.dir).config(),
        r#"{"me": "me", "review_level": "full", "auto_approve": false,
            "repos": [{"repo": "acme/orders", "name": "orders"}]}"#,
    )
    .unwrap();
    Claim::drop_approval(&mut w.conn, KEY, Some("a000300")).unwrap();
    w.asked();
    w.facts("a000301", "main");
    w.no_threads();
    w.lock_comes_off();
    w.list(HostReview {
        id: 1,
        by: Some("me".into()),
        state: "APPROVED".into(),
        commit: "a000300".into(),
        ..HostReview::default()
    });
    w.approves(0);
    w.host
        .expect_review()
        .times(1)
        .returning(|_, _, _, _, _, _| Wrote::Done("5502".into()));
    w.finish();
    assert_eq!(Claim::dropped(&w.conn, KEY).unwrap(), None);
    assert_eq!(
        Claim::offered(&w.conn, KEY).unwrap(),
        Some("a000301".into())
    );
}

fn full_without_approve_by_itself(w: &World) {
    std::fs::write(
        StateDir::new(&w.dir).config(),
        r#"{"me": "me", "review_level": "full", "auto_approve": false,
            "repos": [{"repo": "acme/orders", "name": "orders"}]}"#,
    )
    .unwrap();
}

#[test]
fn a_clean_comments_only_end_gives_back_the_approval_its_lock_dropped() {
    let mut w = World::new();
    w.asked();
    w.facts("a000301", "main");
    w.no_threads();
    w.lock_comes_off();
    w.approved_before();
    w.host
        .expect_review()
        .times(1)
        .returning(|_, _, _, _, _, _| Wrote::Done("5502".into()));
    w.approves(1);
    w.finish();
    assert_eq!(w.reviewed(), Some("a000301".into()));
}

#[test]
fn a_full_review_ended_with_no_verdict_or_no_mark_gives_the_approval_back() {
    for no_mark in [false, true] {
        let mut w = World::new();
        full_without_approve_by_itself(&w);
        w.asked_as("none", no_mark);
        w.facts("a000301", "main");
        w.lock_comes_off();
        w.approved_before();
        w.approves(1);
        w.finish();
    }
}

#[test]
fn a_restore_github_refuses_does_not_post_the_triage_review_twice() {
    let mut w = World::new();
    full_without_approve_by_itself(&w);
    w.asked();
    w.facts("a000301", "main");
    w.no_threads();
    w.lock_comes_off();
    w.approved_before();
    w.host
        .expect_review()
        .times(1)
        .returning(|_, _, _, _, _, _| Wrote::Done("5502".into()));
    w.host
        .expect_approve()
        .times(1)
        .returning(|_, _, _| Wrote::Refused(Why("HTTP 422".into())));
    w.finish();
    w.finish();
    assert_eq!(w.reviewed(), Some("a000301".into()));
    assert_eq!(Claim::offered(&w.conn, KEY).unwrap(), None);
}

#[test]
fn an_approve_verdict_posts_one_approval_in_all() {
    let mut w = World::new();
    w.full();
    w.facts("a000301", "main");
    w.no_threads();
    w.asked_as("approve", false);
    w.lock_comes_off();
    w.approved_before();
    w.approves(1);
    w.finish();
    assert_eq!(w.reviewed(), Some("a000301".into()));
}

#[test]
fn login_resolution_follows_account_presence() {
    for (host_name, resolve_login) in [
        ("rv-end-no-acc.example.test", false),
        ("rv-end-with-acc.example.test", true),
    ] {
        let mut w = World::new();
        std::fs::write(
            StateDir::new(&w.dir).config(),
            format!(r#"{{"repos": [{{"repo": "acme/orders", "name": "orders", "host": "{host_name}"}}]}}"#),
        )
        .unwrap();
        w.asked();
        w.facts("a000301", "main");
        w.no_threads();
        w.lock_comes_off();
        w.host
            .expect_review()
            .times(1)
            .returning(|_, _, _, _, _, _| Wrote::Done("5502".into()));
        if resolve_login {
            w.host
                .expect_login()
                .withf(move |h| h == host_name)
                .times(1)
                .returning(|_| Ok("me".parse().unwrap()));
        } else {
            w.host.expect_login().never();
        }
        let state_dir = StateDir::new(&w.dir);
        let mocks = crate::sessionworld::Mocks::default();
        let close = Close::of(&state_dir, &w.sessions, &w.programs);
        let parts = ReviewParts {
            host: Some(&w.host),
            resolve_login,
            ..mocks.reviews(&state_dir, &w.sessions, &w.programs)
        };
        let end = parts.end_pass(&w.host, &close);
        let mut ctx = Ctx {
            conn: &mut w.conn,
            state_dir: &state_dir,
            reg: &w.reg,
            now: NOW + ABANDONED + 10,
            auto_work: prw_store::check::AutoWork {
                fix: false,
                push: false,
            },
            auto_branch: prw_store::check::AutoBranch {
                merge: false,
                rebase: false,
            },
        };
        end.resume(&mut ctx);
    }
}
