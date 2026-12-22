use super::paused::{
    discover, discover_with, event, gone, open_picture, running, session_kind, ID,
};
use crate::claim::Claim;
use crate::closes::Close;
use crate::lock::Lock;
use crate::parts::ReviewParts;
use crate::pass::ReviewPass;
use crate::press::REVIEW_STOPPED;
use crate::runs::Runs;
use crate::sessionworld::{Mocks, World, KEY, NOW, PR_UNREAD};
use crate::stops::Stops;
use prw_core::config::Settings;
use prw_core::githost::Wrote;
use prw_core::log;
use prw_core::table::Who;
use prw_pr::picture::Picture;
use prw_pr::pictures::Pictures;
use prw_sessions::record::Record;
use prw_store::door::Call;
use prw_store::keep::Keep;
use prw_store::pass::PassEvent;
use std::sync::{Arc, Mutex};

const OTHER: &str = "orders#302";
const OTHER_ID: &str = "orders-302-review";

fn picture(mine: bool) -> Picture {
    Picture {
        mine,
        ..open_picture()
    }
}

fn state(w: &mut World, key: &str) -> String {
    w.ctx(|_, _, _, ctx| ReviewPass::of(key).state(ctx).unwrap().unwrap_or_default())
}

fn ended_with_its_pr(w: &mut World, ended: &'static str, mine: bool) {
    running(w, &picture(mine));
    event(w, ended);
    w.gone_on_end();
    w.ends(ID, 1);
    let ((), said) = log::captured(|| discover(w));
    gone(w);
    assert_eq!(state(w, KEY), "ended");
    let line = format!("{KEY}: its review ended, because its PR is {ended}");
    assert_eq!(
        said.iter().filter(|one| **one == line).count(),
        1,
        "{said:?}"
    );
}

#[test]
fn a_running_review_of_a_merged_or_closed_pr_ends_with_its_session_and_leaves_nothing_behind() {
    for mine in [false, true] {
        for ended in ["merged", "closed"] {
            let mut w = World::new(&format!("over-{ended}-{mine}"));
            ended_with_its_pr(&mut w, ended, mine);

            w.ctx(|_, _, _, ctx| {
                let head = open_picture().head_str().to_string();
                assert!(!Stops::waits(ctx.conn, KEY, &head).unwrap());
                assert_eq!(ReviewPass::of(KEY).ended_head(ctx).unwrap(), None);
            });
            let note = Keep::on(&w.conn).note_get(REVIEW_STOPPED, KEY).unwrap();
            assert_eq!(note, None);
            let runs = Runs::list(&w.conn, KEY).unwrap();
            assert_eq!(runs.len(), 1, "{runs:?}");
            assert!(
                runs[0].to_string().contains("its PR was merged or closed"),
                "{runs:?}"
            );
        }
    }
}

fn goes_on(w: &mut World, why: &str) -> Vec<String> {
    let ((), said) = log::captured(|| discover(w));
    assert_eq!(state(w, KEY), "running", "{why}");
    let session = Record::get(&w.conn, &ID.parse().unwrap()).unwrap().unwrap();
    assert_eq!(session.state, "working", "{why}");
    assert_eq!(Claim::of_session(&w.conn, ID).unwrap(), [KEY], "{why}");
    said
}

#[test]
fn a_running_review_of_an_open_draft_or_held_pr_goes_on() {
    for mine in [false, true] {
        let mut w = World::new(&format!("over-open-{mine}"));
        running(&mut w, &picture(mine));
        goes_on(&mut w, "open");

        let mut draft = picture(mine);
        draft.flags.draft = true;
        w.picture(&draft);
        event(&mut w, "made_draft");
        goes_on(&mut w, "draft");
    }
    let mut w = World::new("over-held");
    running(&mut w, &picture(false));
    Call {
        tbl: "pr",
        key: KEY,
        event: "hold",
        by: "you",
        version: None,
        why: Some("hold"),
        job_kind: None,
    }
    .send(&mut w.conn, &w.reg, NOW)
    .unwrap();
    goes_on(&mut w, "held");
}

#[test]
fn a_running_review_whose_pr_cannot_be_read_goes_on() {
    for sql in PR_UNREAD {
        let mut w = World::new("over-pr-unread");
        running(&mut w, &picture(false));
        w.pr_unread(sql);
        goes_on(&mut w, sql);
    }
}

#[test]
fn a_running_review_whose_pr_state_cannot_be_read_says_so_in_one_line() {
    let mut w = World::new("over-state-unread");
    running(&mut w, &picture(false));
    w.pr_unread(PR_UNREAD[0]);
    let said = goes_on(&mut w, "unread");
    let row = format!("{KEY}: its running review goes on, because its PR could not be read: ");
    assert_eq!(
        said.iter().filter(|line| line.starts_with(&row)).count(),
        1,
        "{said:?}"
    );
}

#[test]
fn a_review_whose_session_cannot_be_read_does_not_keep_the_next_merged_pr_from_ending() {
    let mut w = World::new("over-two");
    w.other_runs();
    running(&mut w, &picture(false));
    session_kind(&mut w, "unread");
    for key in [KEY, OTHER] {
        Call {
            tbl: "pr",
            key,
            event: "merged",
            by: "check",
            version: None,
            why: Some("merged"),
            job_kind: None,
        }
        .send(&mut w.conn, &w.reg, NOW)
        .unwrap();
    }
    w.gone_on_end();
    w.ends(ID, 0);
    w.ends(OTHER_ID, 1);
    let ((), said) = log::captured(|| discover(&mut w));

    assert_eq!(state(&mut w, KEY), "running");
    assert_eq!(state(&mut w, OTHER), "ended");
    let row = format!("{KEY}: its running review could not end its session: ");
    assert_eq!(
        said.iter().filter(|line| line.starts_with(&row)).count(),
        1,
        "{said:?}"
    );
}

#[test]
fn a_pr_reopened_at_the_same_head_is_queued_again() {
    for mine in [false, true] {
        let mut w = World::new(&format!("over-reopened-{mine}"));
        ended_with_its_pr(&mut w, "closed", mine);
        w.ctx(|_, _, _, ctx| {
            Pictures::of(&[picture(mine)]).apply(ctx).unwrap();
        });
        assert_eq!(discover_with(&mut w, NOW + 60, true), "queued", "{mine}");
    }
}

#[test]
fn a_review_that_already_posts_its_result_is_left_alone_when_its_pr_is_merged() {
    let mut w = World::new("over-ending");
    running(&mut w, &picture(false));
    w.ctx(|_, _, _, ctx| {
        ReviewPass::of(KEY)
            .advance(ctx, PassEvent::End, Who::ANY_SESSION)
            .unwrap();
    });
    event(&mut w, "merged");
    w.ends(ID, 0);
    discover(&mut w);
    assert_eq!(state(&mut w, KEY), "ending");
    assert_eq!(Claim::of_session(&w.conn, ID).unwrap(), [KEY]);
}

#[test]
fn the_lock_on_github_says_that_the_pr_was_merged_or_closed() {
    let mut w = World::new("over-lock");
    w.watched();
    Settings::put(&w.state_dir(), &["me"], serde_json::json!("me")).unwrap();
    running(&mut w, &picture(false));
    Lock {
        id: "old-lock".into(),
        session: ID.into(),
        head: "abc1230".into(),
        step: 3,
        began: NOW - 600,
        at: NOW - 60,
        ..Lock::default()
    }
    .put(&mut w.conn, KEY)
    .unwrap();
    event(&mut w, "merged");
    w.gone_on_end();
    w.ends(ID, 1);
    discover(&mut w);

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
    let off = w.ctx(|state_dir, sessions, programs, ctx| {
        let close = Close::of(state_dir, sessions, programs);
        let parts = ReviewParts {
            host: Some(&mocks.host),
            ..mocks.reviews(state_dir, sessions, programs)
        };
        parts.session_words(&mocks.host, &close).sweep(ctx)
    });

    assert_eq!(off, 1);
    assert!(Lock::get(&w.conn, KEY).unwrap().is_none());
    let bodies = bodies.lock().unwrap();
    assert_eq!(bodies.len(), 1, "{bodies:?}");
    assert!(
        bodies[0].contains("  \nThe PR was merged or closed during the review.\n"),
        "{}",
        bodies[0]
    );
}
