use std::fs;
use std::sync::Arc;

use prw_answers::panel::PanelAnswer;
use prw_cards::Card;
use prw_core::table::Who;
use prw_pr::engine::{Ctx, PASS_ENDED_AT, PR};
use prw_pr::event::PrEvent;
use prw_pr::picture::{Checks, FailedCheck, MainDiff, Picture, Review, StaleMain};
use prw_pr::pictureshelf::PictureShelf;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_store::applock::AppLock;
use prw_store::keep::Keep;
use prw_store::power::Power;
use prw_store::registry::Registry;
use prw_store::store;
use prw_types::statedir::StateDir;
use serde_json::json;

use crate::cards::tests::FakeParts;
use crate::parts::BackendParts;
use crate::runtime::AppRuntime;
use crate::slices::Sent;
use prw_types::fresh_dir;

use super::MineNotes;

const NOW: i64 = 1_800_000_000;
const HEAD: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn assert_icon_matches(full: &PanelAnswer, narrow: &PanelAnswer, label: &str) {
    assert_eq!(narrow.look, full.look, "{label}: look");
    assert_eq!(narrow.count, full.count, "{label}: count");
    assert_eq!(narrow.tip, full.tip, "{label}: tip");
    assert_eq!(narrow.your_turn, full.your_turn, "{label}: your_turn");
    assert_eq!(narrow.needs_you, full.needs_you, "{label}: needs_you");
    assert_eq!(narrow.line, full.line, "{label}: line");
    assert_eq!(narrow.off, full.off, "{label}: off");
    assert_eq!(narrow.manual, full.manual, "{label}: manual");
    assert_eq!(narrow.errors, full.errors, "{label}: errors");
    assert_eq!(narrow.update, full.update, "{label}: update");
}

fn add_pr(
    conn: &mut store::Db,
    state_dir: &StateDir,
    reg: &Registry,
    key: &str,
    pic: &Picture,
    state: Pr,
) {
    Keep::on(conn)
        .put_picture(PR, key, NOW, &serde_json::to_string(pic).unwrap())
        .unwrap();
    let mut ctx = Ctx::at(conn, reg, state_dir, NOW);
    PullRequest::first_seen(&mut ctx, key, PrEvent::SeenDraft, Pr::Draft).unwrap();
    let pr = PullRequest::load(&ctx, key).unwrap();
    if state != Pr::Draft {
        pr.enter(&mut ctx, Pr::InReview, Who::App, "seed").unwrap();
        if state != Pr::InReview {
            let pr = PullRequest::load(&ctx, key).unwrap();
            let _ = pr.enter(&mut ctx, state, Who::App, "seed");
        }
    }
}

#[test]
fn a_rebase_result_the_icon_cannot_read_counts_as_none_and_is_logged() {
    let dir = fresh_dir("prw-panelicon-rebase-unread");
    let conn = store::open(&StateDir::new(&dir).db()).unwrap();
    Keep::on(&conn)
        .note_put("rebase-result", "harbor#1", r#"{"state": "skipped"}"#)
        .unwrap();
    assert_eq!(MineNotes::load(&conn).rebase.len(), 1);
    conn.write(|tx| tx.exec("UPDATE serve SET value = CAST(value AS BLOB)", []))
        .unwrap();

    let (notes, lines) = prw_core::log::captured(|| MineNotes::load(&conn));

    assert!(notes.rebase.is_empty());
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("rebase results could not be read"));
}

fn seed_world(name: &str, config: &serde_json::Value) -> (std::path::PathBuf, StateDir) {
    std::env::set_var("PRW_NOW", "2027-01-15T08:00:00Z");
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let dir = fresh_dir(&format!("prw-panelicon-{name}"));
    let state_dir = StateDir::new(&dir);
    fs::write(state_dir.config(), config.to_string()).unwrap();
    Power::of(&state_dir).set(true).unwrap();
    let mut conn = store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    prw_tickets::register(&mut reg);

    let ready_pic = Picture {
        key: "harbor#1".into(),
        mine: false,
        author: "sam".into(),
        head: Some(HEAD.parse().unwrap()),
        reviews: vec![Review {
            by: "me".into(),
            state: "COMMENTED".into(),
            mine: true,
            ..Review::default()
        }],
        ..Picture::default()
    };
    add_pr(
        &mut conn,
        &state_dir,
        &reg,
        "harbor#1",
        &ready_pic,
        Pr::InReview,
    );
    Keep::on(&conn)
        .note_put("review-offered", "harbor#1", HEAD)
        .unwrap();
    Keep::on(&conn)
        .note_put(PASS_ENDED_AT, "harbor#1", "2027-01-15T07:50:00Z")
        .unwrap();

    let quiet_theirs = Picture {
        key: "harbor#2".into(),
        mine: false,
        author: "alex".into(),
        head: Some(HEAD.parse().unwrap()),
        ..Picture::default()
    };
    add_pr(
        &mut conn,
        &state_dir,
        &reg,
        "harbor#2",
        &quiet_theirs,
        Pr::InReview,
    );

    let mine_failing = Picture {
        key: "harbor#3".into(),
        mine: true,
        author: "me".into(),
        head: Some(HEAD.parse().unwrap()),
        checks: Checks {
            failing: 1,
            rows: vec![FailedCheck {
                name: "build".into(),
                ..FailedCheck::default()
            }],
            ..Checks::default()
        },
        ..Picture::default()
    };
    add_pr(
        &mut conn,
        &state_dir,
        &reg,
        "harbor#3",
        &mine_failing,
        Pr::CheckFailing,
    );

    let mine_behind = Picture {
        key: "harbor#4".into(),
        mine: true,
        author: "me".into(),
        head: Some(HEAD.parse().unwrap()),
        main_diff: MainDiff {
            behind_main: true,
            conflicts: false,
        },
        ..Picture::default()
    };
    add_pr(
        &mut conn,
        &state_dir,
        &reg,
        "harbor#4",
        &mine_behind,
        Pr::BehindMain,
    );

    let mine_quiet = Picture {
        key: "harbor#5".into(),
        mine: true,
        author: "me".into(),
        head: Some(HEAD.parse().unwrap()),
        ..Picture::default()
    };
    add_pr(
        &mut conn,
        &state_dir,
        &reg,
        "harbor#5",
        &mine_quiet,
        Pr::ChecksRunning,
    );

    (dir, state_dir)
}

async fn both_panels(state_dir: &StateDir) -> (PanelAnswer, PanelAnswer) {
    let lock = AppLock::acquire(state_dir, false).unwrap().unwrap();
    let parts: Arc<dyn BackendParts> = Arc::new(FakeParts::new());
    let runtime = AppRuntime::start_idle(state_dir.clone(), parts, lock)
        .await
        .unwrap();
    let rt = Arc::clone(&runtime);
    let read = tokio::task::spawn_blocking(move || {
        (
            Sent::read(&rt).unwrap().panel.unwrap(),
            Sent::read_panel(&rt).unwrap().panel.unwrap(),
        )
    })
    .await
    .unwrap();
    runtime.shutdown("test").await;
    read
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn narrow_panel_read_matches_full_read_without_card_build_or_picture_shelf() {
    let (dir, state_dir) = seed_world(
        "match",
        &json!({"repos": [{"repo": "acme/harbor", "name": "harbor"}]}),
    );
    let lock = AppLock::acquire(&state_dir, false).unwrap().unwrap();
    let parts: Arc<dyn BackendParts> = Arc::new(FakeParts::new());
    let runtime = AppRuntime::start_idle(state_dir.clone(), parts, lock)
        .await
        .unwrap();

    let rt = Arc::clone(&runtime);
    let (full, narrow, cards_before, cards_after, parses) =
        tokio::task::spawn_blocking(move || {
            let full = Sent::read(&rt).unwrap();
            let cards_before = Card::all_in_calls();
            PictureShelf::reset_total_parses();
            let narrow = Sent::read_panel(&rt).unwrap();
            let cards_after = Card::all_in_calls();
            let parses = PictureShelf::total_parses();
            (full, narrow, cards_before, cards_after, parses)
        })
        .await
        .unwrap();
    runtime.shutdown("test").await;
    let _ = fs::remove_dir_all(&dir);

    assert_eq!(
        cards_after, cards_before,
        "narrow panel read must not call Card::all_in"
    );
    assert_eq!(parses, 0, "narrow panel read must not use PictureShelf");
    assert!(narrow.my_prs.is_none(), "narrow read leaves my_prs unset");
    assert!(narrow.reviews.is_none(), "narrow read leaves reviews unset");

    let full_panel = full.panel.as_ref().unwrap();
    let narrow_panel = narrow.panel.as_ref().unwrap();
    assert_eq!(full_panel.your_turn, 1);
    if cfg!(feature = "plus") {
        assert_eq!(full_panel.needs_you, 2);
    }
    assert_icon_matches(full_panel, narrow_panel, "needs-you counts");

    let mut sent = Sent::default();
    assert!(sent.diff(full.clone()).is_some());
    let mut modified = narrow.clone();
    modified.panel.as_mut().unwrap().count += 1;
    let shown = sent.diff(modified).unwrap();
    assert_eq!(shown.my_prs, full.my_prs);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn narrow_panel_read_matches_full_read_for_off_manual_and_critical_error() {
    let (dir, state_dir) = seed_world(
        "states",
        &json!({
            "check_interval": 0,
            "repos": [{"repo": "acme/harbor", "name": "harbor"}]
        }),
    );
    {
        let conn = store::open(&state_dir.db()).unwrap();
        conn.write(|tx| {
            tx.exec(
                "INSERT INTO errors (id, key, source, severity, message, reporter, count, first_seen, last_seen)
                 VALUES ('err-1', 'github:token', 'github', 'critical', 'token expired', 'test', 1, ?1, ?1)",
                [NOW],
            )
        })
        .unwrap();
    }
    let (full_panel, narrow_panel) = both_panels(&state_dir).await;
    assert!(narrow_panel.manual, "manual mode");
    assert!(narrow_panel.look.dot, "critical error dot");
    assert!(narrow_panel.look.grey, "manual mode grey");
    assert_icon_matches(&full_panel, &narrow_panel, "manual + critical error");

    Power::of(&state_dir).set(false).unwrap();
    let (full_panel, narrow_panel) = both_panels(&state_dir).await;
    let _ = fs::remove_dir_all(&dir);
    assert!(narrow_panel.off, "watcher off");
    assert_icon_matches(&full_panel, &narrow_panel, "watcher off");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_offered_pr_that_must_be_updated_first_is_not_your_turn() {
    let (dir, state_dir) = seed_world(
        "must-update",
        &json!({"repos": [{"repo": "acme/harbor", "name": "harbor"}]}),
    );
    let conn = store::open(&state_dir.db()).unwrap();
    let ready = Picture::kept(&conn, "harbor#1").unwrap();
    let conflicting = Picture {
        main_diff: MainDiff {
            conflicts: true,
            ..MainDiff::default()
        },
        ..ready.clone()
    };
    let red_stale_main = Picture {
        stale_main: Some(StaleMain {
            state: "red".into(),
            ..StaleMain::default()
        }),
        ..ready.clone()
    };
    for (label, picture, your_turn) in [
        ("ready", ready, 1),
        ("conflict", conflicting, 0),
        ("red Stale main", red_stale_main, 0),
    ] {
        Keep::on(&conn)
            .put_picture(
                PR,
                "harbor#1",
                NOW,
                &serde_json::to_string(&picture).unwrap(),
            )
            .unwrap();
        let (full, narrow) = both_panels(&state_dir).await;
        assert_eq!(narrow.your_turn, your_turn, "{label}: narrow");
        assert_icon_matches(&full, &narrow, label);
    }
    let _ = fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn own_lock_and_my_last_review_match_between_full_and_narrow_panel() {
    let (dir, state_dir) = seed_world(
        "own-lock-parity",
        &json!({"repos": [{"repo": "acme/harbor", "name": "harbor"}]}),
    );
    let conn = store::open(&state_dir.db()).unwrap();
    let ready = Picture::kept(&conn, "harbor#1").unwrap();
    let running = prw_pr::lockline::of("**Reviewing** · step 2 of 6, Code");
    let finished = prw_pr::lockline::of("**Reviewed** aaaaaaa · finished 11:00 UTC");
    let mine_review = |state: &str, lock| Review {
        by: "me".into(),
        state: state.into(),
        mine: true,
        lock,
        ..Review::default()
    };

    for (label, reviews, your_turn) in [
        (
            "running own lock",
            vec![mine_review("CHANGES_REQUESTED", running.clone())],
            0,
        ),
        (
            "finished own lock",
            vec![mine_review("CHANGES_REQUESTED", finished.clone())],
            1,
        ),
        (
            "running lock superseded by dismissed",
            vec![
                mine_review("CHANGES_REQUESTED", running.clone()),
                mine_review("DISMISSED", None),
            ],
            1,
        ),
        (
            "running lock superseded by plain changes requested",
            vec![
                mine_review("CHANGES_REQUESTED", running),
                mine_review("CHANGES_REQUESTED", None),
            ],
            1,
        ),
    ] {
        let picture = Picture {
            reviews,
            ..ready.clone()
        };
        Keep::on(&conn)
            .put_picture(
                PR,
                "harbor#1",
                NOW,
                &serde_json::to_string(&picture).unwrap(),
            )
            .unwrap();
        let (full, narrow) = both_panels(&state_dir).await;
        assert_eq!(narrow.your_turn, your_turn, "{label}: narrow");
        assert_icon_matches(&full, &narrow, label);
    }

    Keep::on(&conn)
        .put_picture(PR, "harbor#1", NOW, &serde_json::to_string(&ready).unwrap())
        .unwrap();
    Keep::on(&conn)
        .note_put("review-offered", "harbor#2", HEAD)
        .unwrap();
    let quiet = Picture::kept(&conn, "harbor#2").unwrap();
    for (label, reviews, your_turn) in [
        (
            "dismissed plain review enters in review",
            vec![mine_review("DISMISSED", None)],
            2,
        ),
        (
            "finished lock without pass does not enter in review",
            vec![mine_review("CHANGES_REQUESTED", finished)],
            1,
        ),
    ] {
        let picture = Picture {
            reviews,
            ..quiet.clone()
        };
        Keep::on(&conn)
            .put_picture(
                PR,
                "harbor#2",
                NOW,
                &serde_json::to_string(&picture).unwrap(),
            )
            .unwrap();
        let (full, narrow) = both_panels(&state_dir).await;
        assert_eq!(narrow.your_turn, your_turn, "{label}: narrow");
        assert_icon_matches(&full, &narrow, label);
    }
    let _ = fs::remove_dir_all(&dir);
}
