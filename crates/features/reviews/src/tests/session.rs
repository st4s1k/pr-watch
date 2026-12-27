use prw_core::githost::MockGitHost;
use prw_core::githost::{HostReview, ReviewEvent, Standing, Why, Wrote};
use prw_core::table::Who;
use prw_store::door::Call;
use prw_store::keep;
use prw_store::pass::PassEvent;
use prw_store::registry::Registry;
use prw_store::store;
use prw_store::testhelp::TestDb;
use prw_types::statedir::StateDir;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use super::*;
use crate::holds::{Hold, Reason};
use crate::rules::pass::ByHand;
use crate::sessionworld::{repo_on_github as repo, Mocks};

static RUN: AtomicU32 = AtomicU32::new(0);

const KEY: &str = "orders#301";
const NOW: i64 = 1_000_000;

struct World {
    sw: crate::sessionworld::World,
    dir: PathBuf,
    conn: Db,
    reg: Registry,
    host: MockGitHost,
    now: i64,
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
        let mut sw = crate::sessionworld::World::new("session");
        sw.sessions
            .expect_info()
            .returning(|id| Err(prw_core::session::ClientError::NotRunning(id.to_string())));
        Self {
            sw,
            dir,
            conn,
            reg,
            host: MockGitHost::new(),
            now: NOW,
        }
    }

    fn at(&mut self, now: i64) {
        self.now = now;
    }

    fn seen(&mut self) {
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

    fn queued(&mut self, entry: &Entry) {
        self.seen();
        self.run(|_, ctx| ReviewPass::of(KEY).queue(ctx).unwrap());
        entry.put(&mut self.conn, KEY).unwrap();
    }

    fn paused(&mut self) {
        self.seen();
        self.run(|_, ctx| {
            let pass = ReviewPass::of(KEY);
            pass.queue(ctx).unwrap();
            pass.advance(ctx, PassEvent::Start, Who::App).unwrap();
            pass.started(ctx, "s1", ByHand::No).unwrap();
            pass.advance(ctx, PassEvent::Pause, Who::You).unwrap();
        });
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

    fn claim_broken(self) -> Self {
        keep::Keep::on(&self.conn)
            .note_put("review-claim", KEY, "{")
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
        self.host.expect_facts().returning(move |_, _| {
            Ok(Facts {
                open: true,
                head: "a000301".parse().unwrap(),
                author: author.parse().unwrap(),
                base: "main".into(),
                default_branch: "main".into(),
            })
        });
    }

    fn watched(&self) {
        std::fs::write(
            StateDir::new(&self.dir).config(),
            r#"{"repos": [{"repo": "acme/orders", "name": "orders", "me": "me"}]}"#,
        )
        .unwrap();
    }

    fn read(&mut self, list: Vec<HostReview>) {
        self.host
            .expect_reviews()
            .returning(move |_, _| Ok(list.clone()));
    }

    fn swept_lock(&mut self) {
        self.facts("ann");
        self.read(vec![lock_review()]);
        std::fs::write(
            StateDir::new(&self.dir).config(),
            r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#,
        )
        .unwrap();
        self.host.expect_review_off().returning(|_, _, _| false);
    }

    fn lock_lands_off(&mut self) {
        self.host.expect_review_off().returning(|_, _, _| false);
        self.host
            .expect_edit_review()
            .returning(|_, _, _, _| Wrote::Done("9001".into()));
        self.host
            .expect_dismiss()
            .withf(|_, _, id, _| id == "9001")
            .returning(|_, _, _, _| Wrote::Done(String::new()));
    }

    fn lock_comes_off_once(&mut self) {
        self.host
            .expect_edit_review()
            .times(1)
            .returning(|_, _, _, _| Wrote::Done("9001".into()));
        self.host
            .expect_dismiss()
            .withf(|_, _, id, _| id == "9001")
            .times(1)
            .returning(|_, _, _, _| Wrote::Done(String::new()));
    }

    fn approves(&mut self, said: Vec<Wrote>) {
        let next = AtomicU32::new(0);
        self.host
            .expect_approve()
            .withf(|_, _, head| head.as_str() == "a000301")
            .times(said.len())
            .returning(move |_, _, _| said[next.fetch_add(1, Ordering::SeqCst) as usize].clone());
    }

    fn sweep(&mut self) -> usize {
        let mut off = 0;
        self.run(|words, ctx| off = words.sweep(ctx));
        off
    }

    fn due(&self) -> bool {
        !ApprovalBack::keys(&self.conn).is_empty()
    }

    fn not_back(&self) -> usize {
        prw_errors::Record::list(&self.conn, false)
            .unwrap()
            .iter()
            .filter(|record| record.source == "end-pass:orders#301:approval")
            .count()
    }

    fn run<T>(&mut self, act: impl FnOnce(&SessionWords, &mut Ctx) -> T) -> T {
        let state_dir = StateDir::new(&self.dir);
        let mocks = Mocks::default();
        let close = Close::of(&state_dir, &self.sw.sessions, &self.sw.programs);
        let parts = ReviewParts {
            host: Some(&self.host),
            ..mocks.reviews(&state_dir, &self.sw.sessions, &self.sw.programs)
        };
        let words = parts.session_words(&self.host, &close);
        let mut ctx = Ctx::at(&mut self.conn, &self.reg, &state_dir, self.now);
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
    w.host.expect_threads().returning(|_, _| {
        Ok(vec![thread(
            "t-1",
            &[("me", "Rename it."), ("vic", "Done."), ("lena", "Not yet.")],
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
    w.host
        .expect_thread_starter()
        .returning(|_, _| Ok(Some("vic".parse().unwrap())));
    let said = w.run(|words, _| words.resolve_own(&repo(), "t-3"));
    assert_eq!(
        said.unwrap_err().line,
        "t-3 was begun by vic, not by me: only its author closes it"
    );
}

#[test]
fn resolve_closes_a_thread_you_began_once() {
    let mut w = World::new();
    w.host
        .expect_thread_starter()
        .returning(|_, _| Ok(Some("me".parse().unwrap())));
    w.host
        .expect_resolve()
        .withf(|_, thread| thread == "t-3")
        .times(1)
        .returning(|_, _| Wrote::Done(String::new()));
    let said = w.run(|words, _| words.resolve_own(&repo(), "t-3"));
    assert_eq!(said.unwrap(), "t-3: resolved\n");
}

#[test]
fn resolve_closes_a_thread_you_began_when_github_writes_your_login_in_another_case() {
    let mut w = World::new();
    w.host
        .expect_thread_starter()
        .returning(|_, _| Ok(Some("Me".parse().unwrap())));
    w.host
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
    w.host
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
    w.host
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
    w.host
        .expect_comment_author()
        .returning(|_, _| Ok(Some("me".parse().unwrap())));
    w.host
        .expect_edit_inline()
        .withf(|_, id, body| id == "17375" && body == "Rename this, and its test.")
        .times(1)
        .returning(|_, _, _| Wrote::Done(String::new()));
    let said = w.run(|words, ctx| words.edit(ctx, &repo(), &pr(), "s1", "17375", &file));
    assert_eq!(said.unwrap(), "comment 17375: edited\n");
}

#[test]
fn edit_changes_your_comment_when_github_writes_your_login_in_another_case() {
    let mut w = World::new().claimed();
    let file = w.file("note.md", "Rename this, and its test.");
    w.host
        .expect_comment_author()
        .returning(|_, _| Ok(Some("Me".parse().unwrap())));
    w.host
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
    w.host
        .expect_comment_author()
        .returning(|_, _| Ok(Some("vic".parse().unwrap())));
    let said = w.run(|words, ctx| words.edit(ctx, &repo(), &pr(), "s1", "17376", &file));
    assert_eq!(
        said.unwrap_err().line,
        "comment 17376 was written by vic, not by me: only your own comment is edited"
    );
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
fn a_claim_on_a_pr_whose_rule_says_none_is_refused_unless_you_asked_for_it() {
    let mut w = World::new();
    w.facts("ann");
    std::fs::write(
        StateDir::new(&w.dir).config(),
        r#"{"repos": [{"repo": "acme/orders", "name": "orders", "me": "me"}],
            "rules": [{"repo": "orders", "review_level": "none"}]}"#,
    )
    .unwrap();
    let said = w.run(|words, ctx| words.claim_pr(ctx, &repo(), &pr(), "s1", None, false));
    assert!(said
        .unwrap_err()
        .line
        .contains("only Review now reviews it"));
    let said = w.run(|words, ctx| words.claim_pr(ctx, &repo(), &pr(), "s1", None, true));
    assert!(said.is_ok(), "{said:?}");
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
    w.host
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
    w.host
        .expect_standing()
        .returning(|_, _, _| Ok(Standing::Active));
    w.host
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
    w.facts("ann");
    w.read(vec![lock_review()]);
    w.host.expect_review_off().returning(|_, _, _| false);
    w.host
        .expect_edit_review()
        .times(1)
        .returning(|_, _, _, _| Wrote::Done("9001".into()));
    w.host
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
    let mocks = Mocks::default();
    w.ctx(|state_dir, sessions, programs, ctx| {
        let claim = Claim::new("s1", "abc1230", "ann", NOW);
        Claim::take(ctx.conn, KEY, &claim, false).unwrap();
        let close = Close::of(state_dir, sessions, programs);
        let words = ReviewParts {
            host: Some(&mocks.host),
            ..mocks.reviews(state_dir, sessions, programs)
        }
        .session_words(&mocks.host, &close);
        words.release(ctx, &repo(), &pr(), "s1").unwrap();
        let state = crate::pass::ReviewPass::of(KEY).state(ctx).unwrap();
        assert_eq!(state.as_deref(), Some("queued"));
        assert!(close.holder(ctx, KEY).unwrap().is_none());
    });
}

fn released_and_tried_again(lock_id: &'static str, edited: Wrote) -> crate::sessionworld::World {
    use crate::sessionworld;

    let mut w = sessionworld::World::new("release-words");
    w.watched();
    w.running("s1");
    w.live("s1", prw_core::session::Kind::Review, "working", NOW - 5);
    w.gone_on_end();
    let mut mocks = Mocks::default();
    mocks.host.expect_review_off().returning(|_, _, _| false);
    mocks.host.expect_reviews().returning(|_, _| {
        Ok(vec![HostReview {
            state: "CHANGES_REQUESTED".into(),
            commit: "abc1230".into(),
            ..lock_review()
        }])
    });
    mocks.host.expect_facts().returning(|_, _| {
        Ok(Facts {
            open: true,
            head: "abc1230".parse().unwrap(),
            author: "ann".parse().unwrap(),
            base: "main".into(),
            default_branch: "main".into(),
        })
    });
    mocks
        .host
        .expect_edit_review()
        .withf(|_, _, id, body| {
            id == "9001"
                && body.contains("  \nThe review stopped early. It tries once more by itself.\n")
        })
        .times(1)
        .returning(move |_, _, _, _| edited.clone());
    mocks
        .host
        .expect_dismiss()
        .returning(|_, _, _, _| Wrote::Done(String::new()));
    w.ctx(|state_dir, sessions, programs, ctx| {
        let claim = Claim::new("s1", "abc1230", "ann", NOW);
        Claim::take(ctx.conn, KEY, &claim, false).unwrap();
        Lock {
            id: lock_id.into(),
            session: "s1".into(),
            head: "abc1230".into(),
            step: 3,
            began: NOW - 600,
            at: NOW - 60,
            ..Lock::default()
        }
        .put(ctx.conn, KEY)
        .unwrap();
        let close = Close::of(state_dir, sessions, programs);
        ReviewParts {
            host: Some(&mocks.host),
            ..mocks.reviews(state_dir, sessions, programs)
        }
        .session_words(&mocks.host, &close)
        .release(ctx, &repo(), &pr(), "s1")
        .or_log("release");
        let state = ReviewPass::of(KEY).state(ctx).unwrap();
        assert_eq!(state.as_deref(), Some("queued"));
    });
    w
}

#[test]
fn a_released_pass_that_is_tried_again_says_so_on_its_lock() {
    let w = released_and_tried_again("9001", Wrote::Done("9001".into()));
    assert!(Lock::get(&w.conn, KEY).unwrap().is_none());
}

#[test]
fn a_lock_github_keeps_at_a_release_remembers_that_the_pass_is_tried_again() {
    for lock_id in ["9001", ""] {
        let w = released_and_tried_again(lock_id, Wrote::Refused(Why("HTTP 422".into())));
        let lock = Lock::get(&w.conn, KEY).unwrap().unwrap();
        assert_eq!(
            (lock.stop, lock.again),
            (Some(StopCause::Unknown), true),
            "lock id {lock_id:?}"
        );
    }
}

#[test]
fn a_release_github_refuses_still_frees_the_claim_and_says_why() {
    let mut w = World::new().claimed().locked("9001");
    w.host.expect_review_off().returning(|_, _, _| false);
    w.host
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
    w.swept_lock();
    w.lock_comes_off_once();
    assert_eq!(w.sweep(), 1);
    assert!(Lock::get(&w.conn, KEY).unwrap().is_none());
}

#[test]
fn a_sweep_takes_off_a_lock_whose_claim_makes_no_sense_once() {
    let mut w = World::new().locked("9001").claim_broken();
    w.swept_lock();
    w.lock_comes_off_once();
    let (off, said) = log::captured(|| w.sweep());
    assert_eq!(off, 1);
    assert!(Lock::get(&w.conn, KEY).unwrap().is_none());
    assert_eq!(broken_claims(&said), 1, "{said:?}");
    assert_eq!(w.sweep(), 0);
}

#[test]
fn a_claim_that_makes_no_sense_is_logged_once_while_the_approval_stays_due() {
    let mut w = World::new().locked("9001").claim_broken();
    w.watched();
    w.facts("ann");
    w.read(dropped());
    w.lock_lands_off();
    w.approves(vec![Wrote::Unreached(Why("offline".into())); 3]);
    let ((), said) = log::captured(|| {
        for _ in 0..3 {
            w.sweep();
        }
    });
    assert!(w.due());
    assert_eq!(broken_claims(&said), 1, "{said:?}");
}

#[test]
fn a_sweep_keeps_a_lock_whose_claim_cannot_be_read_until_the_claim_is_truly_gone() {
    let mut w = World::new().claimed().locked("9001");
    w.swept_lock();
    w.lock_comes_off_once();
    TestDb::hide_note(&w.conn, "review-claim", KEY).unwrap();
    let (off, said) = log::captured(|| w.sweep());
    assert_eq!(off, 0);
    assert!(Lock::get(&w.conn, KEY).unwrap().is_some());
    let kept = said
        .iter()
        .filter(|line| line.starts_with(KEY) && line.contains("lock kept"))
        .count();
    assert_eq!(kept, 1, "{said:?}");
    TestDb::show_note(&w.conn, "review-claim", KEY).unwrap();
    assert!(Claim::release(&mut w.conn, KEY, "s1").unwrap());
    assert_eq!(w.sweep(), 1);
    assert!(Lock::get(&w.conn, KEY).unwrap().is_none());
}

#[test]
fn start_pass_claims_a_pr_whose_claim_makes_no_sense() {
    let mut w = World::new().claim_broken();
    w.facts("ann");
    w.host
        .expect_review()
        .times(1)
        .returning(|_, _, _, _, _, _| Wrote::Done("9001".into()));
    w.host.expect_fold_old_reviews().returning(|_, _, _| Ok(()));
    let said = w
        .run(|words, ctx| words.start_pass(ctx, &repo(), &pr(), "s2", false))
        .unwrap();
    assert!(said.contains("lock: 9001"), "{said}");
    let held = Claim::held(&w.conn, KEY, NOW).unwrap();
    assert_eq!(held.map(|claim| claim.session), Some("s2".to_string()));
}

#[test]
fn a_release_and_a_rebind_pass_over_a_claim_that_makes_no_sense() {
    let mut w = World::new().claim_broken();
    w.run(|words, ctx| words.release(ctx, &repo(), &pr(), "s1"))
        .unwrap();
    SessionWords::rebind_start(&mut w.conn, KEY, "s1", "s2").unwrap();
    assert!(Claim::held(&w.conn, KEY, NOW).unwrap().is_none());
}

#[test]
fn a_sweep_keeps_a_lock_whose_retry_cannot_be_read() {
    let mut w = World::new().locked("9001");
    w.swept_lock();
    w.host.expect_edit_review().times(0);
    w.host.expect_dismiss().times(0);
    let db = StateDir::new(&w.dir).db();
    TestDb::rename_table(&db, "states", "states_gone").unwrap();
    let (off, said) = log::captured(|| w.sweep());
    TestDb::rename_table(&db, "states_gone", "states").unwrap();
    assert_eq!(off, 0);
    assert!(Lock::get(&w.conn, KEY).unwrap().is_some());
    assert!(
        said.iter()
            .any(|line| line.starts_with(KEY) && line.contains("lock kept")),
        "{said:?}"
    );
}

fn waits_for_its_second_try(entry: Entry, held_by: Option<Reason>) -> World {
    let mut w = World::new().locked("9001");
    w.swept_lock();
    w.queued(&Entry {
        retry: true,
        ..entry
    });
    if let Some(reason) = held_by {
        let hold = Hold {
            reason,
            since: NOW - 60,
            until: Some(NOW + HOURS),
            limit: None,
        };
        Hold::put(&mut w.conn, KEY, vec![hold]).unwrap();
    }
    w
}

fn its_lock_stays(mut w: World, why: &str) {
    w.host.expect_edit_review().never();
    w.host.expect_dismiss().never();
    assert_eq!(w.sweep(), 0, "{why}");
    assert!(Lock::get(&w.conn, KEY).unwrap().is_some(), "{why}");
}

fn its_lock_comes_off_once(w: &mut World, why: &str) {
    w.lock_lands_off();
    assert_eq!(w.sweep(), 1, "{why}");
    assert!(Lock::get(&w.conn, KEY).unwrap().is_none(), "{why}");
    assert_eq!(w.sweep(), 0, "{why}");
    let state = w.run(|_, ctx| ReviewPass::of(KEY).state(ctx).unwrap());
    assert_eq!(state.as_deref(), Some("queued"), "{why}");
    let entry = Entry::get(&w.conn, KEY).unwrap();
    assert!(entry.is_some_and(|entry| entry.retry), "{why}");
}

fn its_lock_comes_off_with(mut w: World, words: &'static str) {
    w.host
        .expect_edit_review()
        .withf(move |_, _, _, body| body.contains(&format!("  \n{words}\n")))
        .times(1)
        .returning(|_, _, _, _| Wrote::Done("9001".into()));
    w.host
        .expect_dismiss()
        .times(1)
        .returning(|_, _, _, _| Wrote::Done(String::new()));
    assert_eq!(w.sweep(), 1, "{words}");
}

fn stopped_without_an_answer(w: &mut World) {
    let stop = Stop {
        cause: StopCause::NoAnswer,
        next: Next::TriesAgain,
    };
    Lock::record_stop(&mut w.conn, KEY, stop).unwrap();
}

#[test]
fn a_swept_lock_says_the_pass_is_tried_again_only_while_it_still_waits_for_that() {
    let mut waits = waits_for_its_second_try(Entry::default(), Some(Reason::Usage));
    stopped_without_an_answer(&mut waits);
    its_lock_comes_off_with(
        waits,
        "The session stopped answering. It tries once more by itself.",
    );

    let mut dropped = waits_for_its_second_try(Entry::default(), None);
    stopped_without_an_answer(&mut dropped);
    dropped.run(|_, ctx| {
        let pass = ReviewPass::of(KEY);
        pass.advance(ctx, PassEvent::Drop, Who::App).unwrap();
    });
    its_lock_comes_off_with(
        dropped,
        "The session stopped answering. A new push starts another review.",
    );
}

fn no_background(w: &World) {
    Settings::put(
        &StateDir::new(&w.dir),
        &["auto_review", "background"],
        serde_json::json!(false),
    )
    .unwrap();
}

#[test]
fn a_second_try_that_waits_for_minutes_keeps_its_lock() {
    for held_by in [None, Some(Reason::Quiet), Some(Reason::Pause)] {
        its_lock_stays(
            waits_for_its_second_try(Entry::default(), held_by),
            &format!("{held_by:?}"),
        );
    }
}

#[test]
fn a_second_try_that_waits_for_hours_gives_its_lock_back_once_and_stays_queued() {
    for reason in [Reason::Plan, Reason::Usage, Reason::Hours, Reason::Limit] {
        its_lock_comes_off_once(
            &mut waits_for_its_second_try(Entry::default(), Some(reason)),
            reason.as_str(),
        );
    }
}

#[test]
fn a_second_try_that_background_off_never_starts_gives_its_lock_back_once() {
    let mut w = waits_for_its_second_try(Entry::default(), None);
    no_background(&w);
    its_lock_comes_off_once(&mut w, "background off");
}

#[test]
fn a_second_try_you_asked_for_keeps_its_lock_with_background_off() {
    let asked = Entry {
        asked: Some(1),
        ..Entry::default()
    };
    let w = waits_for_its_second_try(asked, None);
    no_background(&w);
    its_lock_stays(w, "asked for");
}

#[test]
fn a_second_try_whose_lock_came_off_posts_a_lock_again_at_the_same_head() {
    let mut w = waits_for_its_second_try(Entry::default(), Some(Reason::Plan));
    keep::Keep::on(&w.conn)
        .note_put("review-done", KEY, "a000301")
        .unwrap();
    its_lock_comes_off_once(&mut w, "plan");
    w.host
        .expect_review()
        .times(1)
        .returning(|_, _, _, _, _, _| Wrote::Done("9002".into()));
    w.host.expect_fold_old_reviews().returning(|_, _, _| Ok(()));
    let said = w
        .run(|words, ctx| words.start_pass(ctx, &repo(), &pr(), "s2", false))
        .unwrap();
    assert!(said.contains("lock: 9002"), "{said}");
}

#[test]
fn start_pass_is_idempotent_for_the_same_session_and_head() {
    let mut w = World::new();
    w.facts("ann");
    w.host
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
    w.host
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
    w.host.expect_threads().returning(|_, _| {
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
    w.host
        .expect_review()
        .times(1)
        .returning(|_, _, _, _, _, _| Wrote::Done("9001".into()));
    w.host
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
    w.host
        .expect_review()
        .times(1)
        .returning(|_, _, _, _, _, _| Wrote::Done("9001".into()));
    w.host
        .expect_fold_old_reviews()
        .times(1)
        .returning(|_, _, _| Ok(()));
    let said = w
        .run(|words, ctx| words.start_pass(ctx, &repo(), &pr(), "s1", false))
        .unwrap();
    assert!(said.contains("lock: 9001"), "{said}");
}

fn broken_claims(said: &[String]) -> usize {
    said.iter()
        .filter(|line| {
            line.starts_with("orders#301: its review claim is not readable and counts as none: ")
        })
        .count()
}

fn lock_review() -> HostReview {
    HostReview {
        id: 9001,
        by: Some("me".into()),
        state: "DISMISSED".into(),
        commit: "a000301".into(),
        body: "**Stopped at step 2** · a000301 · stopped 10:00 UTC".into(),
        ..HostReview::default()
    }
}

fn approval(id: u64) -> HostReview {
    HostReview {
        id,
        by: Some("me".into()),
        state: "APPROVED".into(),
        commit: "a000301".into(),
        ..HostReview::default()
    }
}

fn dropped() -> Vec<HostReview> {
    vec![approval(1), lock_review()]
}

fn done() -> Wrote {
    Wrote::Done("7001".into())
}

#[test]
fn a_release_gives_back_the_approval_its_lock_dropped() {
    let mut w = World::new().claimed().locked("9001");
    w.facts("ann");
    w.read(dropped());
    w.lock_lands_off();
    w.approves(vec![done()]);
    w.run(|words, ctx| words.release(ctx, &repo(), &pr(), "s1"))
        .unwrap();
    assert!(!w.due());
}

#[test]
fn a_cancelled_start_gives_back_the_approval_its_lock_dropped() {
    let mut w = World::new().claimed().locked("9001");
    w.facts("ann");
    w.read(dropped());
    w.lock_lands_off();
    w.approves(vec![done()]);
    w.run(|words, ctx| words.cancel_start_in(&DirectCtx::on(ctx), &repo(), &pr(), "s1"));
    assert!(!w.due());
}

#[test]
fn a_stale_lock_at_start_gives_the_approval_back_before_the_new_lock_goes_up() {
    let mut w = World::new().locked("9001");
    w.facts("ann");
    w.read(dropped());
    w.lock_lands_off();
    let mut order = mockall::Sequence::new();
    w.host
        .expect_approve()
        .times(1)
        .in_sequence(&mut order)
        .returning(|_, _, _| done());
    w.host
        .expect_review()
        .times(1)
        .in_sequence(&mut order)
        .returning(|_, _, _, _, _, _| Wrote::Done("9002".into()));
    w.host.expect_fold_old_reviews().returning(|_, _, _| Ok(()));
    let said = w
        .run(|words, ctx| words.start_pass(ctx, &repo(), &pr(), "s1", true))
        .unwrap();
    assert!(said.contains("lock: 9002"), "{said}");
}

#[test]
fn a_sweep_after_a_stop_gives_the_approval_back() {
    let mut w = World::new().locked("9001");
    w.watched();
    w.facts("ann");
    w.read(dropped());
    w.lock_lands_off();
    w.approves(vec![done()]);
    w.sweep();
    assert!(!w.due());
}

#[test]
fn an_approval_github_did_not_reach_is_posted_by_the_next_sweep_once() {
    let mut w = World::new().claimed().locked("9001");
    w.watched();
    w.facts("ann");
    w.read(dropped());
    w.lock_lands_off();
    w.approves(vec![Wrote::Unreached(Why("offline".into())), done()]);
    w.run(|words, ctx| words.release(ctx, &repo(), &pr(), "s1"))
        .unwrap();
    assert!(Lock::get(&w.conn, KEY).unwrap().is_none());
    assert!(w.due());
    w.sweep();
    assert!(!w.due());
    w.sweep();
    assert_eq!(w.not_back(), 0);
}

#[test]
fn an_unsure_approval_that_landed_is_read_and_not_posted_again() {
    let mut w = World::new().claimed().locked("9001");
    w.watched();
    w.facts("ann");
    let reads = AtomicU32::new(0);
    w.host.expect_reviews().returning(move |_, _| {
        let mut list = dropped();
        if reads.fetch_add(1, Ordering::SeqCst) > 0 {
            list.push(approval(9100));
        }
        Ok(list)
    });
    w.lock_lands_off();
    w.approves(vec![Wrote::Unsure(Why("timed out".into()))]);
    w.run(|words, ctx| words.release(ctx, &repo(), &pr(), "s1"))
        .unwrap();
    assert!(w.due());
    w.sweep();
    assert!(!w.due());
}

#[test]
fn a_refused_approval_in_a_sweep_is_an_error_until_a_try_lands() {
    let mut w = World::new().claimed().locked("9001");
    w.watched();
    w.facts("ann");
    w.read(dropped());
    w.lock_lands_off();
    w.approves(vec![
        Wrote::Unreached(Why("offline".into())),
        Wrote::Refused(Why("HTTP 502".into())),
        done(),
    ]);
    w.run(|words, ctx| words.release(ctx, &repo(), &pr(), "s1"))
        .unwrap();
    assert_eq!(w.not_back(), 0);
    w.sweep();
    assert_eq!(w.not_back(), 1);
    assert!(w.due());
    w.sweep();
    assert_eq!(w.not_back(), 0);
    assert!(!w.due());
}

#[test]
fn a_refused_approval_whose_head_moved_is_let_go_with_its_error() {
    let mut w = World::new().claimed().locked("9001");
    w.watched();
    let reads = AtomicU32::new(0);
    w.host.expect_facts().returning(move |_, _| {
        let head = if reads.fetch_add(1, Ordering::SeqCst) < 2 {
            "a000301"
        } else {
            "a000302"
        };
        Ok(Facts {
            open: true,
            head: head.parse().unwrap(),
            author: "ann".parse().unwrap(),
            base: "main".into(),
            default_branch: "main".into(),
        })
    });
    w.read(dropped());
    w.lock_lands_off();
    w.approves(vec![
        Wrote::Unreached(Why("offline".into())),
        Wrote::Refused(Why("HTTP 502".into())),
    ]);
    w.run(|words, ctx| words.release(ctx, &repo(), &pr(), "s1"))
        .unwrap();
    w.sweep();
    assert_eq!(w.not_back(), 1);
    w.sweep();
    assert_eq!(w.not_back(), 0);
    assert!(!w.due());
}

#[test]
fn a_crash_after_the_dismiss_is_settled_by_the_sweep_by_what_the_end_asked() {
    for (verdict, times) in [("comment", 1), ("request", 0)] {
        let mut w = World::new().locked("9001");
        w.watched();
        ApprovalBack {
            lock: "9001".into(),
            head: "a000301".into(),
            verdict: verdict.into(),
            ..ApprovalBack::default()
        }
        .keep(&mut w.conn, KEY)
        .unwrap();
        w.facts("ann");
        w.read(dropped());
        w.host.expect_review_off().returning(|_, _, _| true);
        w.approves(vec![done(); times]);
        w.sweep();
        assert!(!w.due(), "{verdict}");
        assert!(Lock::get(&w.conn, KEY).unwrap().is_none());
    }
}

#[test]
fn a_sweep_leaves_a_due_approval_alone_while_a_review_holds_the_pr() {
    for locked in [false, true] {
        let mut w = World::new().claimed();
        w.watched();
        if locked {
            Lock {
                id: "9002".into(),
                session: "s1".into(),
                head: "a000301".into(),
                at: NOW,
                ..Lock::default()
            }
            .put(&mut w.conn, KEY)
            .unwrap();
        }
        ApprovalBack {
            lock: "9001".into(),
            head: "a000301".into(),
            verdict: "comment".into(),
            ..ApprovalBack::default()
        }
        .keep(&mut w.conn, KEY)
        .unwrap();
        w.approves(vec![]);
        w.sweep();
        assert!(w.due());
    }
}

impl World {
    fn lock_cannot_come_off(&mut self) {
        self.host.expect_review_off().returning(|_, _, _| false);
        self.host
            .expect_edit_review()
            .times(1)
            .returning(|_, _, _, _| Wrote::Unreached(Why("offline".into())));
    }

    fn lock_errors(&self) -> usize {
        prw_errors::Record::list(&self.conn, false)
            .unwrap()
            .iter()
            .filter(|record| record.source == "end-pass:orders#301:lock")
            .count()
    }
}

#[test]
fn a_start_refuses_while_the_older_lock_cannot_come_off_and_keeps_its_row() {
    let mut w = World::new().locked("100");
    w.facts("ann");
    w.lock_cannot_come_off();
    w.host.expect_review().times(0);
    let said = w.run(|words, ctx| words.start_pass(ctx, &repo(), &pr(), "s1", true));
    assert!(said.unwrap_err().line.contains("older lock is still on"));
    assert_eq!(
        Lock::get(&w.conn, KEY).unwrap().map(|lock| lock.id),
        Some("100".to_string())
    );
    assert!(Claim::held(&w.conn, KEY, NOW).unwrap().is_none());
}

#[test]
fn a_sweep_takes_off_the_lock_a_refused_start_kept_and_the_next_start_goes_through() {
    let mut w = World::new().locked("100");
    w.facts("ann");
    w.watched();
    w.read(vec![lock_review()]);
    w.lock_cannot_come_off();
    w.host
        .expect_edit_review()
        .times(1)
        .returning(|_, _, _, _| Wrote::Done("100".into()));
    w.host
        .expect_dismiss()
        .withf(|_, _, id, _| id == "100")
        .times(1)
        .returning(|_, _, _, _| Wrote::Done(String::new()));
    w.host
        .expect_review()
        .times(1)
        .returning(|_, _, _, _, _, _| Wrote::Done("101".into()));
    w.host.expect_fold_old_reviews().returning(|_, _, _| Ok(()));
    w.run(|words, ctx| words.start_pass(ctx, &repo(), &pr(), "s1", true))
        .unwrap_err();
    assert!(w.run(|words, ctx| words.sweep(ctx) == 1));
    assert!(Lock::get(&w.conn, KEY).unwrap().is_none());
    let said = w
        .run(|words, ctx| words.start_pass(ctx, &repo(), &pr(), "s1", true))
        .unwrap();
    assert!(said.contains("lock: 101"), "{said}");
}

#[test]
fn a_sweep_that_still_cannot_take_the_lock_off_reports_it_and_keeps_the_row() {
    let mut w = World::new().locked("100");
    w.facts("ann");
    w.watched();
    w.read(vec![lock_review()]);
    w.host.expect_review_off().returning(|_, _, _| false);
    w.host
        .expect_edit_review()
        .times(2)
        .returning(|_, _, _, _| Wrote::Unreached(Why("offline".into())));
    w.host.expect_review().times(0);
    w.run(|words, ctx| words.start_pass(ctx, &repo(), &pr(), "s1", true))
        .unwrap_err();
    assert_eq!(w.lock_errors(), 0);
    assert!(w.run(|words, ctx| words.sweep(ctx) == 0));
    assert_eq!(w.lock_errors(), 1);
    assert!(Lock::get(&w.conn, KEY).unwrap().is_some());
}

const HOURS: i64 = 3600;

fn slept(from: i64, to: i64) {
    prw_types::uncounted::paused(true, from);
    prw_types::uncounted::paused(false, to);
}

fn beat() -> Beat<'static> {
    Beat {
        session: "s1",
        step: Some("3"),
        detail: None,
        waiting: None,
        skips: vec![],
    }
}

fn holds(w: &World, now: i64) -> bool {
    Claim::held(&w.conn, KEY, now).unwrap().is_some()
}

#[test]
fn a_claim_stays_held_through_a_sleep_longer_than_its_three_hours() {
    let w = World::new().claimed();
    slept(NOW + 60, NOW + 4 * HOURS - 60);
    assert!(holds(&w, NOW + 4 * HOURS));
}

#[test]
fn eight_hours_of_sleep_via_tick_at_does_not_time_out_a_review_pass() {
    prw_types::uncounted::reset();
    let w = World::new().claimed();
    prw_types::uncounted::tick_at(NOW, std::time::Duration::from_secs(0));
    prw_types::uncounted::tick_at(NOW + 8 * HOURS, std::time::Duration::from_secs(0));
    assert!(holds(&w, NOW + 8 * HOURS));
    prw_types::uncounted::reset();
}

#[test]
fn a_claim_whose_session_is_gone_runs_out_after_three_hours_awake() {
    let w = World::new().claimed();
    assert!(holds(&w, NOW + 3 * HOURS - 1));
    assert!(!holds(&w, NOW + 3 * HOURS + 1));
}

#[test]
fn a_sweep_leaves_the_live_review_of_a_mac_that_slept_alone() {
    let mut w = World::new().claimed().locked("9001");
    w.watched();
    slept(NOW + 60, NOW + 4 * HOURS - 60);
    w.at(NOW + 4 * HOURS);
    w.host
        .expect_standing()
        .returning(|_, _, _| Ok(Standing::Active));
    w.host.expect_dismiss().never();
    w.host
        .expect_edit_review()
        .times(1)
        .returning(|_, _, _, _| Wrote::Done("9001".into()));
    assert!(w.run(|words, ctx| words.sweep(ctx) == 0));
    assert!(Lock::get(&w.conn, KEY).unwrap().is_some());
    assert!(holds(&w, NOW + 4 * HOURS));
}

#[test]
fn a_heartbeat_starts_the_three_hours_again() {
    let mut w = World::new().claimed().locked("9001");
    w.at(NOW + 2 * HOURS);
    w.host
        .expect_standing()
        .returning(|_, _, _| Ok(Standing::Active));
    w.host
        .expect_edit_review()
        .returning(|_, _, _, _| Wrote::Done("9001".into()));
    w.run(|words, ctx| words.heartbeat(ctx, &repo(), &pr(), &beat()))
        .unwrap();
    assert!(holds(&w, NOW + 4 * HOURS));
    assert!(!holds(&w, NOW + 5 * HOURS + 1));
}

#[test]
fn a_paused_review_keeps_its_claim_and_its_lock_however_long_it_waits() {
    let mut w = World::new().claimed().locked("9001");
    w.paused();
    w.watched();
    w.at(NOW + 5 * HOURS);
    w.host
        .expect_standing()
        .returning(|_, _, _| Ok(Standing::Active));
    w.host.expect_dismiss().never();
    w.host
        .expect_edit_review()
        .returning(|_, _, _, _| Wrote::Done("9001".into()));
    assert!(holds(&w, NOW + 5 * HOURS));
    assert!(w.run(|words, ctx| words.sweep(ctx) == 0));
    assert!(Lock::get(&w.conn, KEY).unwrap().is_some());
}

#[test]
fn a_resume_starts_the_three_hours_of_the_claim_again() {
    let mut w = World::new().claimed();
    w.paused();
    w.at(NOW + 5 * HOURS);
    w.run(|_, ctx| {
        ReviewPass::of(KEY)
            .advance(ctx, PassEvent::Resume, Who::App)
            .unwrap();
    });
    assert!(holds(&w, NOW + 7 * HOURS));
    assert!(!holds(&w, NOW + 8 * HOURS + 1));
}

#[test]
fn started_without_head_still_persists_mark_clears_resume_and_updates_by_hand() {
    let mut w = World::new();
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
        .send(&mut w.conn, &w.reg, NOW)
        .unwrap();
    }
    w.run(|_, ctx| {
        let pass = ReviewPass::of(KEY);
        pass.queue(ctx).unwrap();
        pass.advance(ctx, PassEvent::Start, Who::App).unwrap();
        keep::Keep::on(ctx.conn)
            .note_put(crate::rules::pass::RESUME_NOTE, KEY, "1")
            .unwrap();
        keep::Keep::on(ctx.conn)
            .note_put(crate::rules::pass::BY_HAND, KEY, "1")
            .unwrap();
        pass.started(ctx, "s1", ByHand::No).unwrap();
    });
    let kept = keep::Keep::on(&w.conn);
    assert_eq!(
        kept.note_get(prw_pr::engine::PASS_SESSION, KEY).unwrap(),
        Some("s1".into())
    );
    assert_eq!(
        kept.note_get(crate::rules::pass::READ_NOTE, KEY).unwrap(),
        Some(String::new())
    );
    assert_eq!(
        kept.note_get(crate::rules::pass::RESUME_NOTE, KEY).unwrap(),
        None
    );
    assert_eq!(
        kept.note_get(crate::rules::pass::BY_HAND, KEY).unwrap(),
        None
    );
    let raw_mark = kept
        .note_get(prw_pr::engine::PASS_MARK, KEY)
        .unwrap()
        .expect("PASS_MARK missing when head is None");
    let mark: prw_pr::picture::Mark = serde_json::from_str(&raw_mark).unwrap();
    assert_eq!(mark.head, None);

    w.run(|_, ctx| {
        ReviewPass::of(KEY)
            .started(ctx, "s1", ByHand::First)
            .unwrap();
    });
    assert_eq!(
        keep::Keep::on(&w.conn)
            .note_get(crate::rules::pass::BY_HAND, KEY)
            .unwrap(),
        Some("1".into())
    );
}

#[test]
fn the_checklist_comes_from_the_bundled_skill_when_no_copy_holds_it() {
    let root = std::env::temp_dir().join(format!("prw-rv-checklist-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let references = root.join("release/skills-prw/prw-pr-review/references");
    std::fs::create_dir_all(&references).unwrap();
    std::fs::write(references.join("checklist.md"), "- check it\n").unwrap();
    std::fs::write(
        references.join("../SKILL.md"),
        "---\nname: prw-pr-review\n---\n",
    )
    .unwrap();
    let was_release = std::env::var_os("PRW_RELEASE_DIR");
    let was_claude = std::env::var_os("CLAUDE_CONFIG_DIR");
    std::env::set_var("PRW_RELEASE_DIR", root.join("release"));
    std::env::set_var("CLAUDE_CONFIG_DIR", root.join("claude"));

    let state = StateDir::new(root.join("state"));
    let said = SessionWords::checklist(&state);

    for (name, was) in [
        ("PRW_RELEASE_DIR", was_release),
        ("CLAUDE_CONFIG_DIR", was_claude),
    ] {
        match was {
            Some(value) => std::env::set_var(name, value),
            None => std::env::remove_var(name),
        }
    }
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(said, "- check it\n");
}
