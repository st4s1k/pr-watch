use prw_core::githost::MockGitHost;
use prw_core::githost::{ReviewEvent, Standing, Why, Wrote};
use prw_core::programs::MockPrograms;
use prw_core::session::ClientError;
use prw_core::sessions::MockSessions;
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use super::*;

static RUN: AtomicU32 = AtomicU32::new(0);

const KEY: &str = "orders#301";
const NOW: i64 = 1_000_000;

struct World {
    dir: PathBuf,
    conn: Db,
    reg: Registry,
    reads: MockGitHost,
    writes: MockGitHost,
    branches: MockGitHost,
    programs: MockPrograms,
    sessions: MockSessions,
}

impl World {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "prw-rv-session-{}-{}",
            std::process::id(),
            RUN.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let conn = store::open(&StateDir::new(&dir).db()).unwrap();
        let mut reg = Registry::default();
        prw_pr::register(&mut reg);
        crate::register(&mut reg);
        Self {
            dir,
            conn,
            reg,
            reads: MockGitHost::new(),
            writes: MockGitHost::new(),
            branches: MockGitHost::new(),
            programs: MockPrograms::new(),
            sessions: Self::sessions(),
        }
    }

    fn claimed(mut self) -> Self {
        Claim::take(
            &mut self.conn,
            KEY,
            &Claim::new("s1", "a000301", "ann", NOW),
            false,
        )
        .unwrap();
        self
    }

    fn locked(mut self, id: &str) -> Self {
        Lock {
            id: id.into(),
            session: "s1".into(),
            head: "a000301".into(),
            step: 2,
            began: NOW - 60,
            at: NOW - 60,
            ..Lock::default()
        }
        .put(&mut self.conn, KEY)
        .unwrap();
        self
    }

    fn facts(&mut self, author: &str) {
        let author = author.to_string();
        self.reads.expect_facts().returning(move |_, _| {
            Ok(Facts {
                open: true,
                head: "a000301".parse().unwrap(),
                author: author.parse().unwrap(),
                base: "main".into(),
                default_branch: "main".into(),
            })
        });
    }

    fn sessions() -> MockSessions {
        let mut sessions = MockSessions::new();
        sessions
            .expect_info()
            .returning(|id| Err(ClientError::NotRunning(id.to_string())));
        sessions
    }

    fn run<T>(&mut self, act: impl FnOnce(&SessionWords, &mut Ctx) -> T) -> T {
        let state_dir = StateDir::new(&self.dir);
        let close = Close::of(&state_dir, &self.sessions, &self.programs);
        let words = SessionWords::new(
            &state_dir,
            &self.reads,
            &self.writes,
            &self.branches,
            None,
            &self.programs,
            &close,
        );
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
        act(&words, &mut ctx)
    }

    fn file(&self, name: &str, text: &str) -> String {
        std::fs::create_dir_all(&self.dir).unwrap();
        let file = self.dir.join(name);
        std::fs::write(&file, text).unwrap();
        file.to_string_lossy().into_owned()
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

fn thread(id: &str, comments: &[(&str, &str)]) -> Thread {
    Thread {
        id: id.into(),
        resolved_by: None,
        outdated: false,
        place: "src/a.rs:4".into(),
        link: String::new(),
        urls: Vec::new(),
        comments: comments
            .iter()
            .map(|(who, said)| (who.to_string(), said.to_string()))
            .collect(),
    }
}

#[test]
fn pass_head_is_the_claims_head_only_for_its_own_session() {
    let dir = std::env::temp_dir().join(format!("prw-passhead-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut conn = store::open(&dir.join("pr-watch.db")).unwrap();
    let claim = Claim::new("s1", "aaaa111", "them", 1000);
    Claim::take(&mut conn, "orders#7", &claim, false).unwrap();

    let head = |session| SessionWords::pass_head(&conn, "orders#7", session, 1000);
    assert_eq!(head("s1"), Some("aaaa111".into()));
    assert_eq!(head("s2"), None);
    assert_eq!(head(""), None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn threads_print_each_reply_under_its_thread() {
    let mut w = World::new();
    w.reads.expect_threads().returning(|_, _| {
        Ok(vec![thread(
            "t-1",
            &[
                ("me", "Rename it."),
                ("vic", "Done."),
                ("lena", "Not yet."),
            ],
        )])
    });
    let said = w
        .run(|words, ctx| words.threads(ctx, &repo(), &pr(), "s1"))
        .unwrap();
    assert_eq!(
        said,
        "t-1 open src/a.rs:4 me: Rename it.\n  vic: Done.\n  lena: Not yet.\n"
    );
}

#[test]
fn resolve_refuses_a_thread_another_reviewer_began() {
    let mut w = World::new();
    w.reads
        .expect_thread_starter()
        .returning(|_, _| Ok(Some("vic".parse().unwrap())));
    let said = w.run(|words, _| words.resolve_own(&repo(), "t-3"));
    assert!(said.unwrap_err().line.contains("begun by vic"));
}

#[test]
fn resolve_closes_a_thread_you_began_once() {
    let mut w = World::new();
    w.reads
        .expect_thread_starter()
        .returning(|_, _| Ok(Some("me".parse().unwrap())));
    w.writes
        .expect_resolve()
        .withf(|_, thread| thread == "t-3")
        .times(1)
        .returning(|_, _| Wrote::Done(String::new()));
    let said = w.run(|words, _| words.resolve_own(&repo(), "t-3"));
    assert_eq!(said.unwrap(), "t-3: resolved\n");
}

#[test]
fn reply_posts_the_file_into_the_thread_once() {
    let mut w = World::new();
    let file = std::env::temp_dir().join(format!("prw-reply-{}.md", std::process::id()));
    std::fs::write(&file, "Fixed in the next push.\n").unwrap();
    w.writes
        .expect_reply()
        .withf(|_, number, thread, body| {
            *number == prw_types::PrNumber::new(301)
                && thread == "t-3"
                && body == "Fixed in the next push."
        })
        .times(1)
        .returning(|_, _, _, _| Wrote::Done(String::new()));
    let said = w.run(|words, _| words.reply(&repo(), &pr(), "t-3", file.to_str().unwrap()));
    std::fs::remove_file(&file).unwrap();
    assert_eq!(said.unwrap(), "t-3: replied\n");
}

#[test]
fn reply_refuses_a_file_that_is_not_there() {
    let mut w = World::new();
    let said = w.run(|words, _| words.reply(&repo(), &pr(), "t-3", "/nowhere/reply.md"));
    assert!(said.unwrap_err().line.contains("cannot be read"));
}

#[test]
fn hide_folds_the_review_away_once() {
    let mut w = World::new();
    w.writes
        .expect_hide_review()
        .withf(|_, number, id| *number == prw_types::PrNumber::new(301) && id == "77")
        .times(1)
        .returning(|_, _, _| Wrote::Done(String::new()));
    let said = w.run(|words, _| words.hide(&repo(), &pr(), "77"));
    assert_eq!(said.unwrap(), "review 77: folded away\n");
}

#[test]
fn edit_changes_the_sessions_own_inline_comment_once_with_its_text() {
    let mut w = World::new().claimed();
    let file = w.file("note.md", "Rename this, and its test.");
    w.reads
        .expect_comment_author()
        .returning(|_, _| Ok(Some("me".parse().unwrap())));
    w.writes
        .expect_edit_inline()
        .withf(|_, id, body| id == "17375" && body == "Rename this, and its test.")
        .times(1)
        .returning(|_, _, _| Wrote::Done(String::new()));
    let said = w.run(|words, ctx| words.edit(ctx, &repo(), &pr(), "s1", "17375", &file));
    assert_eq!(said.unwrap(), "comment 17375: edited\n");
}

#[test]
fn edit_refuses_a_comment_another_account_wrote() {
    let mut w = World::new().claimed();
    let file = w.file("note.md", "Rename this.");
    w.reads
        .expect_comment_author()
        .returning(|_, _| Ok(Some("vic".parse().unwrap())));
    let said = w.run(|words, ctx| words.edit(ctx, &repo(), &pr(), "s1", "17376", &file));
    assert!(said.unwrap_err().line.contains("written by vic"));
}

#[test]
fn a_claim_on_your_own_pr_is_refused_as_private() {
    let mut w = World::new();
    w.facts("me");
    let said = w.run(|words, ctx| words.claim_pr(ctx, &repo(), &pr(), "s1", None, true));
    assert!(said.unwrap_err().line.contains("your own PR"));
    assert!(Claim::held(&w.conn, KEY, NOW).unwrap().is_none());
}

#[test]
fn a_claim_on_a_teammates_pr_is_kept_at_the_head_github_names() {
    let mut w = World::new();
    w.facts("ann");
    let said = w.run(|words, ctx| words.claim_pr(ctx, &repo(), &pr(), "s1", None, true));
    assert_eq!(said.unwrap(), "orders#301: claimed at a000301\n");
    let claim = Claim::held(&w.conn, KEY, NOW).unwrap().unwrap();
    assert_eq!(
        (claim.session.as_str(), claim.head.as_str()),
        ("s1", "a000301")
    );
}

#[test]
fn a_post_sends_one_comment_review_with_each_finding_at_the_claims_head() {
    let mut w = World::new().claimed();
    let file = w.file(
        "findings.json",
        r#"{"body": "", "comments": [
            {"path": "src/a.rs", "line": 4, "body": "Rename this."},
            {"path": "src/b.rs", "line": 9, "body": "Drop this.", "existing": true}]}"#,
    );
    w.writes
        .expect_review()
        .withf(|_, number, event, head, body, inline| {
            let said: Vec<(&str, u64, &str)> = inline
                .iter()
                .map(|one| (one.path.as_str(), one.line, one.body.as_str()))
                .collect();
            *number == prw_types::PrNumber::new(301)
                && *event == ReviewEvent::Comment
                && head.as_str() == "a000301"
                && body.is_empty()
                && said
                    == [
                        ("src/a.rs", 4, "Rename this."),
                        ("src/b.rs", 9, "Already there: Drop this."),
                    ]
        })
        .times(1)
        .returning(|_, _, _, _, _, _| Wrote::Done("5501".into()));
    let said = w.run(|words, ctx| words.post(ctx, &repo(), &pr(), "s1", &file));
    assert_eq!(
        said.unwrap(),
        "orders#301: 2 comments posted in review 5501\n"
    );
}

#[test]
fn a_heartbeat_moves_the_lock_to_its_step_and_edits_it_once() {
    let mut w = World::new().claimed().locked("9001");
    w.reads
        .expect_standing()
        .returning(|_, _, _| Ok(Standing::Active));
    w.writes
        .expect_edit_review()
        .withf(|_, _, id, body| id == "9001" && body.contains("step 4 of 6"))
        .times(1)
        .returning(|_, _, _, _| Wrote::Done("9001".into()));
    let beat = Beat {
        session: "s1",
        step: Some("4"),
        detail: None,
        waiting: None,
        skips: vec![],
    };
    let said = w.run(|words, ctx| words.heartbeat(ctx, &repo(), &pr(), &beat));
    assert_eq!(said.unwrap(), "orders#301: lock at step 4 of 6\n");
    assert_eq!(
        Lock::get(&w.conn, KEY).unwrap().map(|lock| lock.step),
        Some(4)
    );
}

#[test]
fn a_release_takes_the_lock_off_once_and_frees_the_claim() {
    let mut w = World::new().claimed().locked("9001");
    w.reads.expect_review_off().returning(|_, _, _| false);
    w.writes
        .expect_edit_review()
        .times(1)
        .returning(|_, _, _, _| Wrote::Done("9001".into()));
    w.writes
        .expect_dismiss()
        .withf(|_, _, id, _| id == "9001")
        .times(1)
        .returning(|_, _, _, _| Wrote::Done(String::new()));
    let said = w.run(|words, ctx| words.release(ctx, &repo(), &pr(), "s1"));
    assert_eq!(said.unwrap(), "orders#301: released\n");
    assert!(Lock::get(&w.conn, KEY).unwrap().is_none());
    assert!(Claim::held(&w.conn, KEY, NOW).unwrap().is_none());
}

#[test]
fn the_retry_after_a_release_does_not_wait_for_the_session_that_released() {
    use crate::sessionworld;

    let mut w = sessionworld::World::new("release-retry");
    w.watched();
    w.running("s1");
    w.live("s1", prw_core::session::Kind::Review, "working", NOW - 5);
    w.gone_on_end();
    let (reads, writes) = (MockGitHost::new(), MockGitHost::new());
    let branches = MockGitHost::new();
    w.ctx(|state_dir, sessions, programs, ctx| {
        let claim = Claim::new("s1", "abc1230", "ann", NOW);
        Claim::take(ctx.conn, KEY, &claim, false).unwrap();
        let close = Close::of(state_dir, sessions, programs);
        let words = SessionWords::new(
            state_dir, &reads, &writes, &branches, None, programs, &close,
        );
        words.release(ctx, &repo(), &pr(), "s1").unwrap();
        let state = crate::pass::ReviewPass::of(KEY).state(ctx).unwrap();
        assert_eq!(state.as_deref(), Some("queued"));
        assert!(close.holder(ctx, KEY).unwrap().is_none());
    });
}

#[test]
fn a_release_github_refuses_still_frees_the_claim_and_says_why() {
    let mut w = World::new().claimed().locked("9001");
    w.reads.expect_review_off().returning(|_, _, _| false);
    w.writes
        .expect_edit_review()
        .times(1)
        .returning(|_, _, _, _| Wrote::Refused(Why("HTTP 422".into())));
    let said = w.run(|words, ctx| words.release(ctx, &repo(), &pr(), "s1"));
    assert!(said.unwrap_err().line.contains("HTTP 422"));
    assert!(Claim::held(&w.conn, KEY, NOW).unwrap().is_none());
}

#[test]
fn a_sweep_takes_off_a_lock_whose_claim_is_gone_once() {
    let mut w = World::new().locked("9001");
    std::fs::write(
        StateDir::new(&w.dir).config(),
        r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#,
    )
    .unwrap();
    w.reads.expect_review_off().returning(|_, _, _| false);
    w.writes
        .expect_edit_review()
        .times(1)
        .returning(|_, _, _, _| Wrote::Done("9001".into()));
    w.writes
        .expect_dismiss()
        .withf(|_, _, id, _| id == "9001")
        .times(1)
        .returning(|_, _, _, _| Wrote::Done(String::new()));
    assert!(w.run(|words, ctx| words.sweep(ctx) == 1));
    assert!(Lock::get(&w.conn, KEY).unwrap().is_none());
}

#[test]
fn start_pass_is_idempotent_for_the_same_session_and_head() {
    let mut w = World::new();
    w.facts("ann");
    w.writes
        .expect_review()
        .withf(|_, number, event, head, body, inline| {
            *number == prw_types::PrNumber::new(301)
                && *event == ReviewEvent::RequestChanges
                && head.as_str() == "a000301"
                && body.contains("**Reviewing** · step 2 of 6")
                && inline.is_empty()
        })
        .times(1)
        .returning(|_, _, _, _, _, _| Wrote::Done("9001".into()));
    w.writes
        .expect_fold_old_reviews()
        .times(1)
        .returning(|_, _, _| Ok(()));
    let first = w
        .run(|words, ctx| words.start_pass(ctx, &repo(), &pr(), "s1", true))
        .unwrap();
    let second = w
        .run(|words, ctx| words.start_pass(ctx, &repo(), &pr(), "s1", true))
        .unwrap();
    assert!(first.contains("lock: 9001"), "{first}");
    assert!(second.contains("lock: 9001"), "{second}");
    assert_eq!(first, second);
    assert_eq!(
        Lock::get(&w.conn, KEY).unwrap().map(|lock| lock.step),
        Some(2)
    );
    let moves: Vec<usize> = Runs::moves(&w.conn, KEY)
        .unwrap()
        .into_iter()
        .map(|(step, _)| step)
        .collect();
    assert_eq!(moves, vec![1, 2]);
}

#[test]
fn threads_keep_each_shown_comment_for_the_pass_that_holds_the_pr() {
    let mut w = World::new().claimed();
    w.reads.expect_threads().returning(|_, _| {
        Ok(vec![Thread {
            urls: vec![
                "https://x/pull/301#discussion_r7".into(),
                "https://x/pull/301#discussion_r8".into(),
            ],
            ..thread("t-1", &[("me", "Rename it."), ("vic", "Done.")])
        }])
    });
    w.run(|words, ctx| words.threads(ctx, &repo(), &pr(), "s1"))
        .unwrap();
    let kept = keep::Keep::on(&w.conn).note_get("pass-words", KEY).unwrap();
    assert_eq!(kept.as_deref(), Some("[7,8]"));
}

#[test]
fn lock_still_on_omits_login_clause_when_repo_login_is_unknown() {
    let w = World::new();
    let state_dir = StateDir::new(&w.dir);
    let mut r = repo();
    r.me = None;
    SessionWords::lock_still_on(&state_dir, &r, &pr(), "HTTP 401");
    let open = prw_errors::Record::list(&w.conn, false).unwrap();
    assert_eq!(open.len(), 1);
    assert_eq!(
        open[0].fix_hint.as_deref(),
        Some("It blocks the merge: dismiss that review on the PR (the link).")
    );
}

#[test]
fn lock_still_on_names_login_when_repo_login_is_known() {
    let w = World::new();
    let state_dir = StateDir::new(&w.dir);
    SessionWords::lock_still_on(&state_dir, &repo(), &pr(), "HTTP 401");
    let open = prw_errors::Record::list(&w.conn, false).unwrap();
    assert_eq!(open.len(), 1);
    assert_eq!(
        open[0].fix_hint.as_deref(),
        Some("It blocks the merge: dismiss that review on the PR (the link), as me.")
    );
}

#[test]
fn start_pass_claims_same_head_when_entry_is_retry() {
    let mut w = World::new();
    w.facts("ann");
    keep::Keep::on(&w.conn)
        .note_put("review-done", KEY, "a000301")
        .unwrap();
    crate::queue::Entry {
        retry: true,
        ..crate::queue::Entry::default()
    }
    .put(&mut w.conn, KEY)
    .unwrap();
    w.writes
        .expect_review()
        .times(1)
        .returning(|_, _, _, _, _, _| Wrote::Done("9001".into()));
    w.writes
        .expect_fold_old_reviews()
        .times(1)
        .returning(|_, _, _| Ok(()));
    let said = w
        .run(|words, ctx| words.start_pass(ctx, &repo(), &pr(), "s1", false))
        .unwrap();
    assert!(said.contains("lock: 9001"), "{said}");
}

#[test]
fn start_pass_claims_same_head_when_out_of_date() {
    let mut w = World::new();
    w.facts("ann");
    keep::Keep::on(&w.conn)
        .note_put("review-done", KEY, "a000301")
        .unwrap();
    keep::Keep::on(&w.conn)
        .note_put(crate::textpass::CHANGED, KEY, "title or description edited")
        .unwrap();
    w.writes
        .expect_review()
        .times(1)
        .returning(|_, _, _, _, _, _| Wrote::Done("9001".into()));
    w.writes
        .expect_fold_old_reviews()
        .times(1)
        .returning(|_, _, _| Ok(()));
    let said = w
        .run(|words, ctx| words.start_pass(ctx, &repo(), &pr(), "s1", false))
        .unwrap();
    assert!(said.contains("lock: 9001"), "{said}");
}
