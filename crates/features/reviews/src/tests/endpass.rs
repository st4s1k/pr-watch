use super::*;
use crate::claim::Triage;
use crate::rules::pass::ByHand;
use crate::sessionworld::repo_on_github as repo;
use prw_core::githost::MockGitHost;
use prw_core::githost::{Facts, HostComment, HostReview, Thread, Why, Wrote};
use prw_core::programs::MockPrograms;
use prw_core::session::ClientError;
use prw_core::sessions::MockSessions;
use prw_core::HostError;
use prw_pr::picture::{MainDiff, Picture, PrFlags, StaleMain};
use prw_store::door::Call;
use prw_store::keep::Keep;
use prw_store::registry::Registry;
use prw_store::store;
use prw_store::store::Db;
use prw_types::footer::Footer;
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
    assert_eq!(
        EndPassRule::without_resolved(note, &threads),
        "**Spec**\n- ask"
    );
}

#[test]
fn the_triage_note_starts_with_the_line_pr_watch_builds_and_the_sessions_file_goes_under_it() {
    let head = "abc1234def5678";
    assert_eq!(
        EndPassRule::framed(head, false, "Fixed in `def5678`.\n"),
        "**Triage: head `abc1234`.** Nothing outstanding.\n\nFixed in `def5678`."
    );
    assert_eq!(
        EndPassRule::framed(head, false, ""),
        "**Triage: head `abc1234`.** Nothing outstanding."
    );
    assert_eq!(
        EndPassRule::framed(head, true, "Fix the guard."),
        "**Triage: head `abc1234`.**\n\nFix the guard."
    );
}

#[test]
fn the_built_first_line_passes_the_writing_check() {
    for open in [true, false] {
        let note = EndPassRule::framed("abc1234def", open, "");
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
        EndPassRule::framed(head, false, text),
        "**Triage: head `abc1234`.** Nothing outstanding.\n\n- a point"
    );
    assert_eq!(
        EndPassRule::framed(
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
        EndPassRule::framed("abc1234def5678", true, text),
        format!("**Triage: head `abc1234`.**\n\n{text}")
    );
}

#[test]
fn a_head_line_in_any_form_and_a_first_nothing_outstanding_are_dropped_once() {
    let text = "Head [2601473](https://example.test/c/2601473)\n\nNothing outstanding. The new commit adds a blank line only.";
    assert_eq!(
        EndPassRule::framed("2601473abcdef", false, text),
        "**Triage: head `2601473`.** Nothing outstanding.\n\nThe new commit adds a blank line only."
    );
    for line in [
        "**Head `2601473`**",
        "head: 2601473",
        "Triage: head 2601473.",
    ] {
        assert_eq!(
            EndPassRule::framed("2601473abcdef", true, &format!("{line}\nFix it.")),
            "**Triage: head `2601473`.**\n\nFix it."
        );
    }
}

#[test]
fn with_a_thread_open_the_sessions_nothing_outstanding_stays() {
    assert_eq!(
        EndPassRule::framed("abc1234def", true, "Nothing outstanding."),
        "**Triage: head `abc1234`.**\n\nNothing outstanding."
    );
}

#[test]
fn a_first_line_that_only_starts_with_head_stays() {
    assert_eq!(
        EndPassRule::framed("abc1234def", true, "Headers are wrong."),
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
    notes: Arc<Mutex<Vec<HostComment>>>,
    cut: Arc<AtomicU32>,
    now: i64,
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
            notes: Arc::new(Mutex::new(Vec::new())),
            cut: Arc::new(AtomicU32::new(0)),
            now: NOW,
        };
        w.running();
        w
    }

    fn at(&mut self, now: i64) {
        self.now = now;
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
            pass.started(ctx, "s1", ByHand::No).unwrap();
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

    fn kept(&self, facts: &str) {
        Keep::on(&self.conn)
            .put_picture("pr", KEY, NOW, facts)
            .unwrap();
    }

    fn kept_at(&self, head: &str, picture: Picture) {
        let picture = Picture {
            key: KEY.into(),
            head: head.parse().ok(),
            ..picture
        };
        self.kept(&serde_json::to_string(&picture).unwrap());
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

    fn note(&self, note: HostComment) {
        self.notes.lock().unwrap().push(note);
    }

    fn answered(cut: &AtomicU32) -> Result<(), HostError> {
        if cut.load(Ordering::SeqCst) == 0 {
            return Ok(());
        }
        cut.fetch_sub(1, Ordering::SeqCst);
        Err(failed())
    }

    fn lists_answer(&mut self) {
        let (listed, cut) = (Arc::clone(&self.listed), Arc::clone(&self.cut));
        self.host
            .expect_reviews()
            .returning(move |_, _| Self::answered(&cut).map(|()| listed.lock().unwrap().clone()));
        let (notes, cut) = (Arc::clone(&self.notes), Arc::clone(&self.cut));
        self.host
            .expect_conversation()
            .returning(move |_, _| Self::answered(&cut).map(|()| notes.lock().unwrap().clone()));
    }

    fn lock_comes_off(&mut self) {
        self.lists_answer();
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
        let mut ctx = Ctx::at(&mut self.conn, &self.reg, &state_dir, self.now);
        act(&end, &mut ctx)
    }

    fn end(&mut self, verdict: &str) -> Result<String, Failure> {
        self.ask(verdict, None)
    }

    fn ask(&mut self, verdict: &str, note: Option<&str>) -> Result<String, Failure> {
        self.run(|end, ctx| {
            end.run(
                ctx,
                &repo(),
                &pr(),
                &Ask {
                    session: "s1",
                    head: "a000301",
                    verdict,
                    note: note.map(String::from),
                    no_mark: false,
                },
            )
        })
    }

    fn asked_note(&mut self, verdict: &str, note: &str) {
        self.programs
            .expect_prw()
            .returning(|_, _| Err(std::io::Error::other("not here")));
        let _ = self.ask(verdict, Some(note));
    }

    fn ending(&mut self) -> Option<Ending> {
        self.run(|_, ctx| ReviewPass::of(KEY).ending(ctx).unwrap())
    }

    fn failed(&mut self) -> Option<String> {
        self.ending().and_then(|ending| ending.failed)
    }

    fn has(&mut self, event: PassEvent) -> bool {
        self.ending().is_some_and(|ending| ending.has(event))
    }

    fn asked_end(&self) -> bool {
        Claim::held(&self.conn, KEY, NOW)
            .unwrap()
            .unwrap()
            .end
            .is_some()
    }

    fn locked(&self) -> bool {
        Lock::get(&self.conn, KEY).unwrap().is_some()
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

fn pr() -> PrKey {
    KEY.parse().unwrap()
}

fn failed() -> HostError {
    HostError::from_line("HTTP 502".into())
}

fn unsure() -> Wrote {
    Wrote::Unsure(Why("timed out".into()))
}

fn mine(id: u64, state: &str, body: &str) -> HostReview {
    HostReview {
        id,
        by: Some("me".into()),
        state: state.into(),
        commit: "a000301".into(),
        body: body.into(),
        ..HostReview::default()
    }
}

fn my_note(id: u64, body: &str) -> HostComment {
    HostComment {
        id,
        by: Some("me".into()),
        body: body.into(),
    }
}

const POINT: &str = "- a point";

fn point_note() -> String {
    Footer::Short.add(&EndPassRule::note_body("a000301", &[], "me", POINT))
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

fn conflicting() -> Picture {
    Picture {
        main_diff: MainDiff {
            conflicts: true,
            ..MainDiff::default()
        },
        ..Picture::default()
    }
}

fn merge_unknown(picture: Picture) -> Picture {
    Picture {
        flags: PrFlags {
            unsure: true,
            ..PrFlags::default()
        },
        ..picture
    }
}

fn red_stale_main() -> Picture {
    Picture {
        stale_main: Some(StaleMain {
            state: "red".into(),
            ..StaleMain::default()
        }),
        ..Picture::default()
    }
}

#[test]
fn an_approval_on_a_branch_that_must_be_updated_is_refused_and_nothing_starts() {
    for (picture, why) in [
        (conflicting(), "conflicts with main"),
        (merge_unknown(conflicting()), "conflicts with main"),
        (red_stale_main(), "has a red Stale main check"),
    ] {
        let mut w = World::new();
        w.full();
        w.facts("a000301", "main");
        w.no_threads();
        w.kept_at("a000301", picture);
        w.programs.expect_prw().never();
        let said = w.end("approve").unwrap_err().line;
        assert!(said.contains(why), "{said}");
        assert!(said.contains("--verdict comment"), "{said}");
        assert!(!w.asked_end(), "{why}");
    }
}

#[test]
fn a_picture_with_nothing_known_against_this_head_does_not_hold_the_approval() {
    for (head, picture) in [
        ("b000302", conflicting()),
        ("b000302", red_stale_main()),
        ("a000301", merge_unknown(Picture::default())),
    ] {
        let mut w = World::new();
        w.full();
        w.facts("a000301", "main");
        w.no_threads();
        w.kept_at(head, picture);
        w.programs
            .expect_prw()
            .times(1)
            .returning(|_, _| Err(std::io::Error::other("not here")));
        assert_eq!(
            w.end("approve").unwrap_err().line,
            "the posting cannot start: not here"
        );
        assert!(w.asked_end());
    }
}

#[test]
fn a_picture_that_cannot_be_read_refuses_the_approval_and_nothing_starts() {
    let mut w = World::new();
    w.full();
    w.facts("a000301", "main");
    w.no_threads();
    w.kept("not a picture");
    w.programs.expect_prw().never();
    let said = w.end("approve").unwrap_err().line;
    assert!(said.contains("run the same end-pass again"), "{said}");
    assert!(!w.asked_end());
}

#[test]
fn a_comment_end_on_a_conflicting_branch_starts_the_posting() {
    let mut w = World::new();
    w.full();
    w.kept_at("a000301", conflicting());
    w.programs
        .expect_prw()
        .times(1)
        .returning(|_, _| Err(std::io::Error::other("not here")));
    assert_eq!(
        w.end("comment").unwrap_err().line,
        "the posting cannot start: not here"
    );
    assert!(w.asked_end());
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

fn request_noting(first: &str, base: Option<&str>) -> String {
    let mut w = World::new();
    w.full();
    w.no_threads();
    match base {
        Some(base) => w.facts("a000301", base),
        None => {
            w.host.expect_facts().never();
        }
    }
    w.programs
        .expect_prw()
        .returning(|_, _| Err(std::io::Error::other("not here")));
    w.ask("request", Some(first)).unwrap_err().line
}

#[test]
fn a_request_for_the_title_alone_reads_the_base_and_stands_only_on_a_stacked_pr() {
    let into_main = request_noting("One ask on the title.", Some("main"));
    assert!(into_main.contains("--verdict comment"), "{into_main}");
    let stacked = request_noting("One ask on the title.", Some("release"));
    assert_eq!(stacked, "the posting cannot start: not here");
}

#[test]
fn an_ordinary_request_does_not_read_the_base() {
    let said = request_noting("One ask on the tests.", None);
    assert_eq!(said, "the posting cannot start: not here");
}

#[test]
fn a_request_with_a_finding_on_a_changed_line_stands_beside_one_already_there() {
    let mut w = World::new();
    w.full();
    w.facts("a000301", "main");
    w.host.expect_threads().returning(|_, _| {
        let old = format!("{}Drop this.", Thread::EXISTING);
        Ok(vec![
            Thread {
                comments: vec![("me".into(), old)],
                ..thread("a", false)
            },
            Thread {
                comments: vec![("me".into(), "Rename this.".into())],
                ..thread("b", false)
            },
        ])
    });
    w.asked_as("request", false);
    assert!(w.asked_end());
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
    let listed = Arc::clone(&w.listed);
    w.host
        .expect_review()
        .times(1)
        .returning(move |_, _, _, _, _, _| {
            listed
                .lock()
                .unwrap()
                .push(mine(9503, "COMMENTED", &Footer::Short.add(NOTHING_OUT)));
            unsure()
        });
    w.finish();
    assert_eq!(
        Triage::get(&w.conn, KEY).unwrap().map(|triage| triage.id),
        Some("9503".into())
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
fn an_old_triage_note_is_deleted_once_and_one_already_gone_does_not_fail_the_end() {
    for deleted in [
        Wrote::Done(String::new()),
        Wrote::Refused(Why("HTTP 404".into())),
    ] {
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
            .return_once(move |_, _| deleted);
        w.finish();
        assert_eq!(w.reviewed(), Some("a000301".into()));
    }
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
    let mut ctx = Ctx::at(&mut w.conn, &w.reg, &state_dir, NOW + ABANDONED + 10);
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
fn local_refusal_does_not_call_host_threads_or_facts() {
    let mut wrong_head = World::new();
    wrong_head.host.expect_threads().never();
    wrong_head.host.expect_facts().never();
    let err = wrong_head
        .run(|end, ctx| {
            end.run(
                ctx,
                &repo(),
                &pr(),
                &Ask {
                    session: "s1",
                    head: "bbbb222",
                    verdict: "approve",
                    note: Some("looks good".into()),
                    no_mark: false,
                },
            )
        })
        .unwrap_err();
    assert!(err.line.contains("--head a000301"), "{}", err.line);

    let mut empty_plan = World::new();
    Plan::default().save(&mut empty_plan.conn, KEY).unwrap();
    empty_plan.host.expect_threads().never();
    empty_plan.host.expect_facts().never();
    let err = empty_plan.ask("approve", Some("looks good")).unwrap_err();
    assert!(
        err.line.contains("record what this pass checked"),
        "{}",
        err.line
    );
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
fn a_pass_ended_with_no_mark_that_is_tried_again_says_so_on_its_lock() {
    let mut w = World::new();
    w.kept_at("a000301", Picture::default());
    w.asked_as("none", true);
    w.facts("a000301", "main");
    w.lists_answer();
    w.host.expect_review_off().returning(|_, _, _| false);
    w.host
        .expect_edit_review()
        .withf(|_, _, _, body| {
            body.contains("  \nThe review stopped early. It tries once more by itself.\n")
        })
        .times(1)
        .returning(|_, _, _, _| Wrote::Done("9001".into()));
    w.host
        .expect_dismiss()
        .times(1)
        .returning(|_, _, _, _| Wrote::Done(String::new()));
    w.finish();
    let state = w.run(|_, ctx| ReviewPass::of(KEY).state(ctx).unwrap());
    assert_eq!(state.as_deref(), Some("queued"));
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
        let mut ctx = Ctx::at(&mut w.conn, &w.reg, &state_dir, NOW + ABANDONED + 10);
        end.resume(&mut ctx);
    }
}

const RESOLVED_ASK: &str = "**Still open:**\n- [x](https://x/pull/1#discussion_r11) resolved";

#[test]
fn an_approval_whose_base_github_does_not_answer_is_refused_and_the_same_command_runs_again() {
    let mut w = World::new();
    w.full();
    w.no_threads();
    w.host
        .expect_facts()
        .times(1)
        .returning(|_, _| Err(failed()));
    w.programs.expect_prw().never();
    let said = w.end("approve").unwrap_err().line;
    assert!(said.contains("GitHub did not answer"), "{said}");
    assert!(said.contains("run the same end-pass again"), "{said}");
    assert!(!w.asked_end());
    assert!(w.ending().is_none());
    assert!(w.locked());
    w.host.checkpoint();
    w.programs.checkpoint();
    w.no_threads();
    w.facts("a000301", "main");
    w.programs
        .expect_prw()
        .times(1)
        .returning(|_, _| Err(std::io::Error::other("not here")));
    assert_eq!(
        w.end("approve").unwrap_err().line,
        "the posting cannot start: not here"
    );
    assert!(w.asked_end());
}

#[test]
fn an_approval_whose_base_left_the_default_branch_before_posting_is_not_posted() {
    let mut w = World::new();
    w.full();
    w.facts("a000301", "main");
    w.no_threads();
    w.asked_as("approve", false);
    w.host.checkpoint();
    w.facts("a000301", "release");
    w.no_threads();
    w.lists_answer();
    w.host.expect_review_off().returning(|_, _, _| false);
    w.host.expect_edit_review().never();
    w.host.expect_dismiss().never();
    w.host.expect_approve().never();
    w.finish();
    let line = w.failed().unwrap_or_default();
    assert!(line.contains("Base is not the default branch"), "{line}");
    assert!(w.locked());
}

#[test]
fn a_request_or_a_noted_approval_whose_threads_github_does_not_answer_is_refused() {
    for (verdict, note) in [("request", None), ("approve", Some(RESOLVED_ASK))] {
        let mut w = World::new();
        w.full();
        w.facts("a000301", "main");
        w.host.expect_threads().returning(|_, _| Err(failed()));
        w.programs.expect_prw().never();
        let said = w.ask(verdict, note).unwrap_err().line;
        assert!(said.contains("GitHub did not answer"), "{verdict}: {said}");
        assert!(!w.asked_end(), "{verdict}");
    }
}

#[test]
fn a_comment_end_whose_reads_github_does_not_answer_writes_nothing_until_they_answer() {
    for threads_fail in [true, false] {
        let mut w = World::new();
        w.asked();
        w.facts("a000301", "main");
        if threads_fail {
            w.host.expect_threads().returning(|_, _| Err(failed()));
        } else {
            w.no_threads();
            w.cut.store(1, Ordering::SeqCst);
        }
        w.lists_answer();
        w.host.expect_review_off().returning(|_, _, _| false);
        w.host.expect_edit_review().never();
        w.host.expect_dismiss().never();
        w.host.expect_review().never();
        w.finish();
        assert!(w.failed().is_some(), "threads fail {threads_fail}");
        assert!(w.locked(), "threads fail {threads_fail}");
        w.host.checkpoint();
        w.facts("a000301", "main");
        w.no_threads();
        w.lock_comes_off();
        w.host
            .expect_review()
            .times(1)
            .returning(|_, _, _, _, _, _| Wrote::Done("5502".into()));
        w.finish();
        assert!(!w.locked());
        assert_eq!(w.reviewed(), Some("a000301".into()));
    }
}

#[test]
fn a_lost_answer_on_a_later_pass_never_takes_an_earlier_triage_for_its_own() {
    let same = Footer::Short.add(NOTHING_OUT);
    let other = Footer::Short.add(&format!("{NOTHING_OUT}\n\nAn older word."));
    let review = |id: &str| Triage {
        id: id.into(),
        review: true,
    };
    let note = Triage {
        id: "7001".into(),
        review: false,
    };
    for (old, earlier) in [
        (review("4400"), mine(4400, "COMMENTED", &other)),
        (review("4400"), mine(4400, "COMMENTED", &same)),
        (note, mine(4300, "COMMENTED", &same)),
    ] {
        let mut w = World::new();
        old.put(&mut w.conn, KEY).unwrap();
        w.asked();
        w.facts("a000301", "main");
        w.no_threads();
        w.lock_comes_off();
        w.list(earlier);
        w.host
            .expect_review()
            .times(1)
            .returning(|_, _, _, _, _, _| unsure());
        w.host.expect_hide_review().never();
        w.host.expect_delete_comment().never();
        w.finish();
        assert!(w.failed().is_some(), "{old:?}");
        assert_eq!(Triage::get(&w.conn, KEY).unwrap(), Some(old.clone()));
        assert!(!w.has(PassEvent::Verdict), "{old:?}");
    }
}

#[test]
fn a_lost_answer_to_a_later_note_never_takes_an_earlier_note_for_its_own() {
    let older = Footer::Short.add(&EndPassRule::note_body(
        "a000301",
        &[],
        "me",
        "- an older point",
    ));
    for earlier in [older, point_note()] {
        let mut w = World::new();
        w.full();
        let old = Triage {
            id: "7001".into(),
            review: false,
        };
        old.put(&mut w.conn, KEY).unwrap();
        w.no_threads();
        w.asked_note("request", POINT);
        w.facts("a000301", "main");
        w.lock_comes_off();
        w.note(my_note(7001, &earlier));
        w.host.expect_note().times(1).returning(|_, _, _| unsure());
        w.host.expect_delete_comment().never();
        w.finish();
        assert!(w.failed().is_some(), "{earlier}");
        assert_eq!(Triage::get(&w.conn, KEY).unwrap(), Some(old));
        assert!(!w.has(PassEvent::Note), "{earlier}");
    }
}

#[test]
fn an_approval_whose_answer_was_lost_counts_only_when_it_is_newer_than_the_end() {
    for (id, landed) in [(9500, true), (1, false)] {
        let mut w = World::new();
        w.full();
        w.facts("a000301", "main");
        w.no_threads();
        w.asked_as("approve", false);
        w.lock_comes_off();
        let listed = Arc::clone(&w.listed);
        w.host.expect_approve().times(1).returning(move |_, _, _| {
            listed.lock().unwrap().push(mine(id, "APPROVED", ""));
            unsure()
        });
        w.finish();
        assert_eq!(w.failed().is_none(), landed, "{id}");
        assert_eq!(w.reviewed().is_some(), landed, "{id}");
    }
}

#[test]
fn a_review_whose_answer_and_list_were_lost_is_found_by_the_next_finish_and_not_posted_twice() {
    let mut w = World::new();
    w.asked();
    w.facts("a000301", "main");
    w.no_threads();
    w.lock_comes_off();
    let (listed, cut) = (Arc::clone(&w.listed), Arc::clone(&w.cut));
    w.host
        .expect_review()
        .times(1)
        .returning(move |_, _, _, _, _, _| {
            listed
                .lock()
                .unwrap()
                .push(mine(9600, "COMMENTED", &Footer::Short.add(NOTHING_OUT)));
            cut.store(1, Ordering::SeqCst);
            unsure()
        });
    w.finish();
    assert!(w.failed().is_some());
    w.finish();
    assert_eq!(
        Triage::get(&w.conn, KEY).unwrap().map(|triage| triage.id),
        Some("9600".into())
    );
    assert_eq!(w.reviewed(), Some("a000301".into()));
}

#[test]
fn a_note_whose_answer_and_list_were_lost_is_found_by_the_next_finish_and_not_posted_twice() {
    let mut w = World::new();
    w.full();
    w.no_threads();
    w.asked_note("request", POINT);
    w.facts("a000301", "main");
    w.lock_comes_off();
    let (notes, cut) = (Arc::clone(&w.notes), Arc::clone(&w.cut));
    w.host.expect_note().times(1).returning(move |_, _, _| {
        notes.lock().unwrap().push(my_note(9700, &point_note()));
        cut.store(1, Ordering::SeqCst);
        unsure()
    });
    w.finish();
    assert!(w.failed().is_some());
    w.finish();
    assert_eq!(
        Triage::get(&w.conn, KEY).unwrap(),
        Some(Triage {
            id: "9700".into(),
            review: false
        })
    );
    assert_eq!(w.reviewed(), Some("a000301".into()));
}

#[test]
fn a_comment_end_reads_the_threads_once_for_its_note_and_its_approval() {
    let mut w = World::new();
    full_without_approve_by_itself(&w);
    Claim::drop_approval(&mut w.conn, KEY, Some("a000301")).unwrap();
    w.asked_note("comment", RESOLVED_ASK);
    w.facts("a000301", "main");
    let read = AtomicU32::new(0);
    w.host.expect_threads().returning(move |_, _| {
        if read.fetch_add(1, Ordering::SeqCst) == 0 {
            Ok(vec![thread("discussion_r11", true)])
        } else {
            Err(failed())
        }
    });
    w.lock_comes_off();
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

const HOURS: i64 = 3600;

fn slept(from: i64, to: i64) {
    prw_types::uncounted::paused(true, from);
    prw_types::uncounted::paused(false, to);
}

fn posts_one_comment(w: &mut World) {
    w.facts("a000301", "main");
    w.no_threads();
    w.lock_comes_off();
    w.host
        .expect_review()
        .times(1)
        .returning(|_, _, _, _, _, _| Wrote::Done("5502".into()));
}

#[test]
fn an_end_asked_before_a_long_sleep_still_posts_its_verdict_and_note() {
    let mut w = World::new();
    w.asked();
    slept(NOW + 60, NOW + 4 * HOURS - 60);
    posts_one_comment(&mut w);
    w.at(NOW + 4 * HOURS);
    w.finish();
    assert_eq!(w.reviewed(), Some("a000301".into()));
    assert!(w.ending().is_none());
}

#[test]
fn an_end_asked_four_hours_ago_with_no_sleep_has_no_claim_to_post_for() {
    let mut w = World::new();
    w.asked();
    w.at(NOW + 4 * HOURS);
    w.finish();
    assert_eq!(w.reviewed(), None);
    assert!(w.locked());
}

#[test]
fn an_end_ask_starts_the_three_hours_of_its_claim_again() {
    let mut w = World::new();
    w.at(NOW + 5 * HOURS / 2);
    w.asked();
    posts_one_comment(&mut w);
    w.at(NOW + 4 * HOURS);
    w.finish();
    assert_eq!(w.reviewed(), Some("a000301".into()));
}
