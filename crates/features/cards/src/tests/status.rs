use prw_answers::panel::{PanelAnswer, PanelTone};
use prw_answers::updates::UpdateStatus;
use prw_core::githost::MockGitHost;
use prw_core::table::Who;
use prw_pr::engine::{Ctx, PR};
use prw_pr::event::PrEvent;
use prw_pr::picture::{Picture, Review};
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store;
use prw_types::clock;
use prw_types::loads::{Load, Loads};
use serde_json::{json, Value};

use super::{Shown, Status};
use crate::onecard::card;
use crate::panel::Panel;
use prw_types::fresh_dir;

fn panel(answer: &Value, now: i64) -> PanelAnswer {
    Panel::of_typed(
        answer,
        &UpdateStatus::from_json(&answer["update"]),
        now,
        true,
    )
}

#[test]
fn merged_by_you_uses_gh_login_without_me_in_config() {
    let dir = fresh_dir("prw-cards-status");
    let state_dir = prw_types::statedir::StateDir::new(&dir);
    std::fs::write(
        state_dir.config(),
        json!({"repos": [{"repo": "acme/orders", "name": "orders"}]}).to_string(),
    )
    .unwrap();

    let mut conn = store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    let now = clock::parse("2026-12-06T12:00:00Z").unwrap();

    for (key, merger) in [("orders#1", "me"), ("orders#2", "sam")] {
        let pic = Picture {
            key: key.into(),
            mine: true,
            merged: true,
            merged_by: merger.into(),
            ..Picture::default()
        };
        keep::Keep::on(&conn)
            .put_picture(PR, key, now, &serde_json::to_string(&pic).unwrap())
            .unwrap();
        let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, now);
        PullRequest::first_seen(&mut ctx, key, PrEvent::SeenDraft, Pr::Draft).unwrap();
        let pr = PullRequest::load(&ctx, key).unwrap();
        pr.enter(&mut ctx, Pr::InReview, Who::App, "open").unwrap();
        let pr = PullRequest::load(&ctx, key).unwrap();
        pr.enter(&mut ctx, Pr::Merged, Who::Check, "merged")
            .unwrap();
    }

    let mut account = MockGitHost::new();
    account
        .expect_login()
        .withf(|host| host == "github.com")
        .times(1)
        .returning(|_| Ok("me".parse().unwrap()));

    let out = Status::of(&state_dir, &conn, &reg)
        .json(now, Some(&account), &|_| Vec::new())
        .unwrap();
    let mine = out["merged"]["mine"].as_array().unwrap();
    let first = mine.iter().find(|one| one["number"] == 1).unwrap();
    let second = mine.iter().find(|one| one["number"] == 2).unwrap();
    assert_eq!(first["byYou"], json!(true), "{first}");
    assert_eq!(second["byYou"], json!(false), "{second}");

    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn unwatched_repo_leaves_summary_counts_and_merged_list_and_returns_when_rewatched() {
    let dir = fresh_dir("prw-cards-unwatched");
    let state_dir = prw_types::statedir::StateDir::new(&dir);
    let both = json!({"repos": [
        {"repo": "acme/orders", "name": "orders", "me": "ann"},
        {"repo": "acme/billing", "name": "billing", "me": "ann"}
    ]});
    let only_orders = json!({"repos": [
        {"repo": "acme/orders", "name": "orders", "me": "ann"}
    ]});
    std::fs::write(state_dir.config(), both.to_string()).unwrap();

    let mut conn = store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    let now = clock::parse("2026-12-06T12:00:00Z").unwrap();

    for (key, mine, merged) in [
        ("orders#1", false, false),
        ("orders#2", true, true),
        ("billing#1", false, false),
        ("billing#2", true, true),
    ] {
        let mut pic = Picture {
            key: key.into(),
            mine,
            merged,
            merged_by: if merged { "ann".into() } else { String::new() },
            ..Picture::default()
        };
        if !merged {
            pic.head = Some("abc1234".parse().unwrap());
            pic.reviews.push(Review {
                by: "ann".into(),
                state: "COMMENTED".into(),
                head: None,
                mine: true,
                by_a_person: false,
                url: String::new(),
                at: String::new(),
                lock: None,
            });
            keep::Keep::on(&conn)
                .note_put("review-offered", key, "abc1234")
                .unwrap();
        }
        keep::Keep::on(&conn)
            .put_picture(PR, key, now, &serde_json::to_string(&pic).unwrap())
            .unwrap();
        let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, now);
        if merged {
            PullRequest::first_seen(&mut ctx, key, PrEvent::SeenDraft, Pr::Draft).unwrap();
            let pr = PullRequest::load(&ctx, key).unwrap();
            pr.enter(&mut ctx, Pr::InReview, Who::App, "open").unwrap();
            let pr = PullRequest::load(&ctx, key).unwrap();
            pr.enter(&mut ctx, Pr::Merged, Who::Check, "merged")
                .unwrap();
        } else {
            PullRequest::first_seen(&mut ctx, key, PrEvent::SeenOpen, Pr::InReview).unwrap();
        }
    }

    std::fs::write(state_dir.config(), only_orders.to_string()).unwrap();
    let status = Status::of(&state_dir, &conn, &reg);
    let summary = status.summary().unwrap();
    assert_eq!(summary["yourTurn"], json!(1), "{summary}");

    let out = status.json(now, None, &|_| Vec::new()).unwrap();
    let merged_mine = out["merged"]["mine"].as_array().unwrap();
    assert_eq!(merged_mine.len(), 1, "{merged_mine:?}");
    assert_eq!(merged_mine[0]["repo"], json!("orders"));
    assert_eq!(
        merged_mine[0]["url"],
        json!("https://github.com/acme/orders/pull/2")
    );
    let panel = panel(&out, now);
    assert_eq!(panel.your_turn, 1, "{panel:?}");

    std::fs::write(state_dir.config(), both.to_string()).unwrap();
    let summary_both = status.summary().unwrap();
    assert_eq!(summary_both["yourTurn"], json!(2), "{summary_both}");

    let out_both = status.json(now, None, &|_| Vec::new()).unwrap();
    let merged_both = out_both["merged"]["mine"].as_array().unwrap();
    assert_eq!(merged_both.len(), 2, "{merged_both:?}");
    let billing = merged_both
        .iter()
        .find(|one| one["repo"] == "billing")
        .unwrap();
    assert_eq!(
        billing["url"],
        json!("https://github.com/acme/billing/pull/2")
    );

    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_pr_with_no_head_yet_shows_an_empty_head() {
    let card = card(Pr::YourCall, "", Picture::default());
    let facts = Shown::new(&card, "github.com", "acme/orders").facts();
    assert_eq!(facts["head"], "", "{facts}");
}

#[test]
fn a_pr_never_reviewed_sends_no_review() {
    let card = card(Pr::InReview, "", Picture::default());
    let shown = Shown::new(&card, "github.com", "acme/orders");
    assert_eq!(shown.review_part(&[]), serde_json::Value::Null);
}

#[test]
fn a_reviewed_pr_sends_its_stored_summary() {
    let pic = Picture {
        private_head: Some("abc1234".parse().unwrap()),
        ..Picture::default()
    };
    let mut card = card(Pr::InReview, "", pic);
    card.review.summary = "S".into();
    let shown = Shown::new(&card, "github.com", "acme/orders");
    assert_eq!(shown.review_part(&[])["summary"], "S");
}

#[test]
fn status_json_uses_login_cache_without_calling_github_again() {
    prw_core::login::LoginCache::clear();
    let dir = fresh_dir("prw-cards-cache");
    let state_dir = prw_types::statedir::StateDir::new(&dir);
    std::fs::write(
        state_dir.config(),
        json!({"repos": [{"repo": "acme/orders", "name": "orders"}]}).to_string(),
    )
    .unwrap();

    let mut conn = store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    let now = clock::parse("2026-12-06T12:00:00Z").unwrap();

    let pic = Picture {
        key: "orders#1".into(),
        mine: true,
        merged: true,
        merged_by: "me".into(),
        ..Picture::default()
    };
    keep::Keep::on(&conn)
        .put_picture(PR, "orders#1", now, &serde_json::to_string(&pic).unwrap())
        .unwrap();
    let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, now);
    PullRequest::first_seen(&mut ctx, "orders#1", PrEvent::SeenDraft, Pr::Draft).unwrap();
    let pr = PullRequest::load(&ctx, "orders#1").unwrap();
    pr.enter(&mut ctx, Pr::InReview, Who::App, "open").unwrap();
    let pr = PullRequest::load(&ctx, "orders#1").unwrap();
    pr.enter(&mut ctx, Pr::Merged, Who::Check, "merged")
        .unwrap();

    prw_core::login::LoginCache::put("github.com", "me".parse().unwrap(), now);
    let mut account = MockGitHost::new();
    account.expect_login().times(0);

    let out = Status::of(&state_dir, &conn, &reg)
        .json(now, Some(&account), &|_| Vec::new())
        .unwrap();
    let mine = out["merged"]["mine"].as_array().unwrap();
    assert_eq!(mine[0]["byYou"], json!(true));

    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn status_json_does_not_refresh_expired_or_untimestamped_login_cache() {
    let dir = fresh_dir("prw-cards-status-ttl");
    let state_dir = prw_types::statedir::StateDir::new(&dir);
    let host = "ghe.status.test";
    std::fs::write(
        state_dir.config(),
        json!({"repos": [{"repo": "acme/orders", "name": "orders", "host": host}]}).to_string(),
    )
    .unwrap();

    let mut conn = store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    let now = clock::parse("2026-12-06T12:00:00Z").unwrap();

    let pic = Picture {
        key: "orders#1".into(),
        mine: true,
        merged: true,
        merged_by: "old".into(),
        ..Picture::default()
    };
    keep::Keep::on(&conn)
        .put_picture(PR, "orders#1", now, &serde_json::to_string(&pic).unwrap())
        .unwrap();
    let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, now);
    PullRequest::first_seen(&mut ctx, "orders#1", PrEvent::SeenDraft, Pr::Draft).unwrap();
    let pr = PullRequest::load(&ctx, "orders#1").unwrap();
    pr.enter(&mut ctx, Pr::InReview, Who::App, "open").unwrap();
    let pr = PullRequest::load(&ctx, "orders#1").unwrap();
    pr.enter(&mut ctx, Pr::Merged, Who::Check, "merged")
        .unwrap();

    prw_core::login::LoginCache::forget(host);
    keep::Keep::on(&conn)
        .note_put("github_login", host, "old")
        .unwrap();
    let _ = Status::of(&state_dir, &conn, &reg)
        .json(now, None, &|_| Vec::new())
        .unwrap();
    assert!(
        prw_core::login::LoginCache::get(host, now).is_none(),
        "un-timestamped note must not populate LoginCache"
    );

    prw_core::login::LoginCache::forget(host);
    keep::Keep::on(&conn)
        .note_put("github_login_at", host, &(now - 4000).to_string())
        .unwrap();
    let _ = Status::of(&state_dir, &conn, &reg)
        .json(now, None, &|_| Vec::new())
        .unwrap();
    assert!(
        prw_core::login::LoginCache::get(host, now).is_none(),
        "expired note must not populate LoginCache"
    );

    prw_core::login::LoginCache::forget(host);
    keep::Keep::on(&conn)
        .note_put("github_login_at", host, &(now - 100).to_string())
        .unwrap();
    let _ = Status::of(&state_dir, &conn, &reg)
        .json(now, None, &|_| Vec::new())
        .unwrap();
    assert_eq!(
        prw_core::login::LoginCache::get(host, now)
            .as_ref()
            .map(prw_types::GitLogin::as_str),
        Some("old")
    );
    assert!(
        prw_core::login::LoginCache::get(host, now + 3550).is_none(),
        "real timestamp must preserve original expiry"
    );

    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
}

fn teammate_line(findings: u32) -> serde_json::Value {
    let dir = fresh_dir(&format!("prw-cards-findings-{findings}"));
    let state_dir = prw_types::statedir::StateDir::new(&dir);
    std::fs::write(
        state_dir.config(),
        json!({"repos": [{"repo": "acme/orders", "name": "orders"}]}).to_string(),
    )
    .unwrap();
    let mut conn = store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    let now = clock::parse("2026-12-06T12:00:00Z").unwrap();
    let key = "orders#7";
    let pic = Picture {
        key: key.into(),
        mine: false,
        findings,
        ..Picture::default()
    };
    keep::Keep::on(&conn)
        .put_picture(PR, key, now, &serde_json::to_string(&pic).unwrap())
        .unwrap();
    let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, now);
    PullRequest::first_seen(&mut ctx, key, PrEvent::SeenDraft, Pr::Draft).unwrap();
    let pr = PullRequest::load(&ctx, key).unwrap();
    pr.enter(&mut ctx, Pr::InReview, Who::App, "open").unwrap();
    let out = Status::of(&state_dir, &conn, &reg)
        .json(now, None, &|_| Vec::new())
        .unwrap();
    let mut shown = out["repos"][0]["prs"][0].clone();
    shown["past"] = json!({
        "reviewed": {"head": "9f8e7d6c5b4a", "steps": [{"state": "done", "actions": 4}]},
    });
    let answer = json!({"watcher": {"interval": 60}});
    let line = crate::reviewcard::ReviewCard::of(
        &shown,
        &answer,
        "in_review",
        crate::reviewcard::Runs {
            live: false,
            shown: false,
        },
        now,
    )["line"][0]
        .clone();
    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
    line
}

fn dropped_on_card(level: &str) -> serde_json::Value {
    dropped_after(level, Vec::new())
}

fn dropped_after(level: &str, reviews: Vec<Review>) -> serde_json::Value {
    let dir = fresh_dir(&format!("prw-cards-dropped-{level}-{}", reviews.len()));
    let state_dir = prw_types::statedir::StateDir::new(&dir);
    std::fs::write(
        state_dir.config(),
        json!({"review_level": level, "repos": [{"repo": "acme/orders", "name": "orders"}]})
            .to_string(),
    )
    .unwrap();
    let mut conn = store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    let now = clock::parse("2026-12-06T12:00:00Z").unwrap();
    let key = "orders#7";
    let pic = Picture {
        key: key.into(),
        mine: false,
        head: "abc1234".parse().ok(),
        reviews,
        ..Picture::default()
    };
    keep::Keep::on(&conn)
        .put_picture(PR, key, now, &serde_json::to_string(&pic).unwrap())
        .unwrap();
    keep::Keep::on(&conn)
        .note_put("review-dropped", key, "abc1234")
        .unwrap();
    let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, now);
    PullRequest::first_seen(&mut ctx, key, PrEvent::SeenDraft, Pr::Draft).unwrap();
    let pr = PullRequest::load(&ctx, key).unwrap();
    pr.enter(&mut ctx, Pr::InReview, Who::App, "open").unwrap();
    let out = Status::of(&state_dir, &conn, &reg)
        .json(now, None, &|_| Vec::new())
        .unwrap();
    let dropped = out["repos"][0]["prs"][0]["approvalDropped"].clone();
    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
    dropped
}

#[test]
fn approve_again_is_offered_on_a_full_review_only() {
    assert_eq!(dropped_on_card("full"), json!("abc1234"));
    assert_eq!(dropped_on_card("comments"), serde_json::Value::Null);
}

fn yours(state: &str, body: &str) -> Review {
    Review {
        mine: true,
        state: state.into(),
        head: "abc1234".parse().ok(),
        lock: prw_pr::lockline::of(body),
        ..Review::default()
    }
}

#[test]
fn approve_again_is_offered_once_a_dismissed_lock_took_your_approval_away() {
    for lock in [
        "**Reviewed** abc1234 · 2 comments · finished 11:00 UTC",
        "**Stopped at step 3** · abc1234 · stopped 11:00 UTC  \nAI usage limit.",
    ] {
        let reviews = vec![yours("APPROVED", ""), yours("DISMISSED", lock)];
        assert_eq!(dropped_after("full", reviews), json!("abc1234"), "{lock}");
    }
}

#[test]
fn a_teammates_pr_with_open_findings_shows_them_after_a_finished_pass() {
    for (findings, words, tone) in [
        (2, "2 findings", "amber"),
        (1, "1 finding", "amber"),
        (0, "Reviewed", "green"),
    ] {
        let line = teammate_line(findings);
        assert_eq!(
            (line["words"].as_str(), line["tone"].as_str()),
            (Some(words), Some(tone)),
            "{findings} open findings: {line}"
        );
    }
}

fn row_of(pending: &[&str], failing: u32) -> serde_json::Value {
    let pic = Picture {
        private_head: Some("abc1234".parse().unwrap()),
        checks: prw_pr::picture::Checks {
            pending: u32::try_from(pending.len()).unwrap(),
            running: pending.iter().map(ToString::to_string).collect(),
            failing,
            rows: (0..failing)
                .map(|_| prw_pr::picture::FailedCheck {
                    name: "lint".into(),
                    ..Default::default()
                })
                .collect(),
            total: 3,
            ..Default::default()
        },
        ..Picture::default()
    };
    let mut card = card(Pr::InReview, "", pic);
    card.review.reviewed_at = "2026-11-02T09:22:00Z".into();
    let mut row = Shown::new(&card, "github.com", "acme/orders").facts();
    row["current"] = json!(true);
    row["review"] = json!({"reviewedAt": "2026-11-02T09:22:00Z", "findings": []});
    row
}

fn mine_state(row: &serde_json::Value) -> serde_json::Value {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    crate::minestate::MineState::of(
        row,
        &json!({}),
        clock::parse("2026-11-02T10:00:00Z").unwrap(),
    )
    .json()
}

#[test]
fn a_clean_own_pr_waits_for_the_required_check_that_runs() {
    let s = mine_state(&row_of(&["test"], 0));
    assert_eq!(
        (&s["kind"], &s["word"], &s["colour"], &s["mark"]),
        (
            &json!("checks"),
            &json!("Waits for test"),
            &json!("blue"),
            &json!("chk")
        )
    );
    let s = mine_state(&row_of(&["test", "orchard"], 0));
    assert_eq!(s["word"], "Waits for 2 checks");
}

#[test]
fn a_clean_own_pr_with_no_required_check_running_stays_clean() {
    let row = row_of(&[], 0);
    assert_eq!(row["ci"]["runningChecks"], json!([]));
    assert_ne!(mine_state(&row)["kind"], "checks");
}

#[test]
fn a_failing_check_keeps_the_row_over_a_running_one() {
    assert_ne!(mine_state(&row_of(&["test"], 1))["kind"], "checks");
}

#[test]
fn an_unnamed_running_check_is_waited_for_by_count() {
    assert_eq!(mine_state(&row_of(&[""], 0))["word"], "Waits for 1 check");
}

fn review_of(pic: Picture) -> serde_json::Value {
    let card = card(Pr::InReview, "", pic);
    Shown::new(&card, "github.com", "acme/orders").mine(&[], false, false)["review"].clone()
}

#[test]
fn a_private_review_of_a_pr_with_no_ticket_says_so() {
    let reviewed = Picture {
        private_head: Some("abc1234".parse().unwrap()),
        mine: true,
        ..Picture::default()
    };
    assert_eq!(review_of(reviewed.clone())["noTicket"], true);
    let with_ticket = Picture {
        ticket: Some("API-12".parse().unwrap()),
        ..reviewed
    };
    assert_eq!(review_of(with_ticket)["noTicket"], false);
}

#[test]
fn a_config_that_does_not_parse_is_in_the_state_until_it_is_fixed() {
    let dir = fresh_dir("prw-cards-config");
    let state_dir = prw_types::statedir::StateDir::new(&dir);
    let conn = store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    let now = clock::parse("2026-12-06T12:00:00Z").unwrap();
    let read = || {
        Status::of(&state_dir, &conn, &reg)
            .json(now, None, &|_| Vec::new())
            .unwrap()["configProblem"]
            .clone()
    };
    std::fs::write(state_dir.config(), "{\"repos\": [").unwrap();
    let problem = read();
    assert!(
        problem["text"].as_str().unwrap().contains("does not parse"),
        "{problem}"
    );
    assert_eq!(problem["hasBackup"], false);
    std::fs::write(state_dir.config().with_extension("json.bak"), "{}").unwrap();
    assert_eq!(read()["hasBackup"], true);
    std::fs::write(state_dir.config(), "{}").unwrap();
    assert!(read().is_null(), "a fixed file: no bar");
    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn slow_or_failing_repo_exposes_last_read_and_picture_opened_does_not_refresh_it() {
    let dir = fresh_dir("prw-cards-lastread");
    let state_dir = prw_types::statedir::StateDir::new(&dir);
    std::fs::write(
        state_dir.config(),
        json!({"repos": [
            {"repo": "acme/slow", "name": "slow"},
            {"repo": "acme/good", "name": "good"}
        ]})
        .to_string(),
    )
    .unwrap();
    let mut conn = store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);

    let t_read = clock::parse("2026-12-06T12:00:00Z").unwrap();
    let t_now = t_read + 720;
    for (key, mine) in [("slow#1", true), ("slow#2", false), ("good#3", true)] {
        let pic = Picture {
            key: key.into(),
            mine,
            ..Picture::default()
        };
        keep::Keep::on(&conn)
            .put_picture(PR, key, t_read, &serde_json::to_string(&pic).unwrap())
            .unwrap();
        let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, t_read);
        PullRequest::first_seen(&mut ctx, key, PrEvent::SeenDraft, Pr::Draft).unwrap();
        let pr = PullRequest::load(&ctx, key).unwrap();
        pr.enter(&mut ctx, Pr::InReview, Who::App, "open").unwrap();
    }

    keep::Keep::on(&conn)
        .note_put(keep::READ_SLOW, "slow", "1")
        .unwrap();
    let out = Status::of(&state_dir, &conn, &reg)
        .json(t_now, None, &|_| Vec::new())
        .unwrap();
    let slow_mine = out["myPrs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["repo"] == "slow")
        .unwrap();
    let good_mine = out["myPrs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["repo"] == "good")
        .unwrap();
    let slow_theirs = &out["repos"][0]["prs"][0];
    assert_eq!(slow_mine["lastRead"], clock::stamp(t_read));
    assert_eq!(slow_theirs["lastRead"], clock::stamp(t_read));
    assert!(good_mine["lastRead"].is_null());

    keep::Keep::on(&conn)
        .note_put(keep::READ_WELL, "slow", &t_read.to_string())
        .unwrap();
    let opened_at = t_read + 600;
    Picture::opened(
        &mut conn,
        "slow#9",
        &"PRJ-9".parse().unwrap(),
        opened_at,
        true,
    )
    .unwrap();
    let out2 = Status::of(&state_dir, &conn, &reg)
        .json(t_now, None, &|_| Vec::new())
        .unwrap();
    let slow_mine2 = out2["myPrs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["repo"] == "slow")
        .unwrap();
    assert_eq!(slow_mine2["lastRead"], clock::stamp(t_read));

    keep::Keep::on(&conn)
        .note_del(keep::READ_SLOW, "slow")
        .unwrap();
    keep::Keep::on(&conn)
        .note_put(
            keep::READ_FAILING,
            "slow",
            &format!("{t_now}|{t_now}|HTTP 502"),
        )
        .unwrap();
    let out_fail = Status::of(&state_dir, &conn, &reg)
        .json(t_now, None, &|_| Vec::new())
        .unwrap();
    let slow_fail = out_fail["myPrs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["repo"] == "slow")
        .unwrap();
    assert_eq!(slow_fail["lastRead"], clock::stamp(t_read));

    keep::Keep::on(&conn)
        .note_del(keep::READ_FAILING, "slow")
        .unwrap();
    let out_good = Status::of(&state_dir, &conn, &reg)
        .json(t_now, None, &|_| Vec::new())
        .unwrap();
    let slow_good = out_good["myPrs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["repo"] == "slow")
        .unwrap();
    assert!(slow_good["lastRead"].is_null());

    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
}

struct Quiet {
    dir: std::path::PathBuf,
    state_dir: prw_types::statedir::StateDir,
    conn: store::Db,
    reg: Registry,
}

impl Quiet {
    fn with(name: &str, repos: &[&str]) -> Self {
        let dir = fresh_dir(&format!("prw-cards-{name}"));
        let state_dir = prw_types::statedir::StateDir::new(&dir);
        let listed: Vec<_> = repos
            .iter()
            .map(|one| json!({"repo": format!("acme/{one}"), "name": one}))
            .collect();
        std::fs::write(state_dir.config(), json!({"repos": listed}).to_string()).unwrap();
        let conn = store::open(&state_dir.db()).unwrap();
        let mut reg = Registry::default();
        prw_pr::register(&mut reg);
        Self {
            dir,
            state_dir,
            conn,
            reg,
        }
    }

    fn read_well(&self, repo: &str, at: i64) {
        keep::Keep::on(&self.conn)
            .note_put(keep::READ_WELL, repo, &at.to_string())
            .unwrap();
    }

    fn first_seen(&mut self, pic: &Picture, at: i64) {
        let key = pic.key.as_str();
        keep::Keep::on(&self.conn)
            .put_picture(PR, key, at, &serde_json::to_string(pic).unwrap())
            .unwrap();
        let mut ctx = Ctx::at(&mut self.conn, &self.reg, &self.state_dir, at);
        PullRequest::first_seen(&mut ctx, key, PrEvent::SeenOpen, Pr::InReview).unwrap();
    }

    fn json(&self, now: i64) -> serde_json::Value {
        Status::of(&self.state_dir, &self.conn, &self.reg)
            .json(now, None, &|_| Vec::new())
            .unwrap()
    }
}

impl Drop for Quiet {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn the_timeline_is_the_last_80_moves_that_were_not_refused_newest_first() {
    let quiet = Quiet::with("timeline", &["orders"]);
    let start = clock::parse("2026-12-06T12:00:00Z").unwrap();
    quiet
        .conn
        .write(|tx| {
            for number in 1..=100_i64 {
                tx.exec(
                    "INSERT INTO moves (tbl, key, event, frm, \"to\", \"by\", at, why, version, refused)
                     VALUES ('pr', ?1, 'seen_open', '', 'in_review', 'check', ?2, '', 1, ?3)",
                    store::params![format!("orders#{number}"), start + number, number == 100],
                )?;
            }
            Ok::<(), store::SqlError>(())
        })
        .unwrap();
    Loads::reset();
    let out = quiet.json(start + 200);
    assert_eq!(Loads::count(Load::MoveRows), 80);
    let lines = out["timeline"].as_array().unwrap();
    assert_eq!(lines.len(), 80);
    assert_eq!(
        lines[0],
        json!({
            "at": "2026-12-06T12:01:39Z", "kind": "new", "repo": "orders",
            "text": "orders#99: New → In review (check)",
            "url": "https://github.com/acme/orders/pull/99",
        })
    );
    assert_eq!(
        lines[79],
        json!({
            "at": "2026-12-06T12:00:20Z", "kind": "new", "repo": "orders",
            "text": "orders#20: New → In review (check)",
            "url": "https://github.com/acme/orders/pull/20",
        })
    );
}

#[test]
fn a_repo_without_open_prs_counts_as_read_by_its_note() {
    let quiet = Quiet::with("quiet-read", &["orders"]);
    let read = clock::parse("2026-12-06T11:56:00Z").unwrap();
    let now = clock::parse("2026-12-06T12:00:00Z").unwrap();
    quiet.read_well("orders", read);
    let out = quiet.json(now);
    assert_eq!(out["repos"][0]["waiting"], json!(false), "{out}");
    assert_eq!(out["repos"][0]["asOf"], json!(clock::stamp(read)));
    assert_eq!(out["loading"], json!(false));
    let band = crate::reviewband::ReviewBand::window(&out, now);
    assert!(band["loading"].is_null(), "{band}");
    let asks = band["bands"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["name"] == "review_requested")
        .unwrap();
    assert_eq!(
        asks["empty"],
        json!("Nobody asks you for a review right now")
    );
}

#[test]
fn a_repo_never_read_still_waits() {
    let quiet = Quiet::with("quiet-never", &["orders"]);
    let now = clock::parse("2026-12-06T12:00:00Z").unwrap();
    let out = quiet.json(now);
    assert_eq!(out["repos"][0]["waiting"], json!(true));
    assert_eq!(out["loading"], json!(true));
}

#[test]
fn a_quiet_repo_read_once_and_now_failing_gets_the_cover() {
    let quiet = Quiet::with("quiet-cover", &["orders"]);
    let read = clock::parse("2026-12-06T11:56:00Z").unwrap();
    let now = clock::parse("2026-12-06T12:00:00Z").unwrap();
    let since = now - 120;
    quiet.read_well("orders", read);
    keep::Keep::on(&quiet.conn)
        .note_put(
            keep::READ_FAILING,
            "orders",
            &format!("{since}|{now}|dial tcp: no such host"),
        )
        .unwrap();
    let mut out = quiet.json(now);
    assert_eq!(out["github"]["asOf"], json!(clock::stamp(read)), "{out}");
    assert_eq!(out["loading"], json!(false));
    out["watcher"] = json!({"checking": false, "interval": 60});
    let cover = crate::cover::Cover::of(&out, now).expect("cover");
    assert_eq!(cover["line"], "Can't reach github.com · VPN or network?");
    assert!(
        cover["sub"].as_str().unwrap().contains("last read"),
        "{cover}"
    );
}

#[test]
fn one_read_quiet_repo_ends_the_page_wait_beside_a_never_read_one() {
    let quiet = Quiet::with("quiet-two", &["orders", "web"]);
    let now = clock::parse("2026-12-06T12:00:00Z").unwrap();
    quiet.read_well("orders", now - 120);
    let out = quiet.json(now);
    assert_eq!(out["loading"], json!(false), "{out}");
    let waiting = |name: &str| {
        out["repos"]
            .as_array()
            .unwrap()
            .iter()
            .find(|repo| repo["name"] == name)
            .unwrap()["waiting"]
            .clone()
    };
    assert_eq!(waiting("orders"), json!(false));
    assert_eq!(waiting("web"), json!(true));
}

#[test]
fn a_repo_with_open_prs_and_no_note_reads_by_its_cards() {
    let mut quiet = Quiet::with("quiet-cards", &["orders"]);
    let read = clock::parse("2026-12-06T11:50:00Z").unwrap();
    let now = clock::parse("2026-12-06T12:00:00Z").unwrap();
    let pic = Picture {
        key: "orders#4".into(),
        ..Picture::default()
    };
    quiet.first_seen(&pic, read);
    let out = quiet.json(now);
    assert_eq!(out["repos"][0]["waiting"], json!(false), "{out}");
    assert_eq!(out["repos"][0]["asOf"], json!(clock::stamp(read)));
}

fn moved_at(key: &str, mine: bool, updated_at: &str) -> Picture {
    Picture {
        key: key.into(),
        mine,
        updated_at: updated_at.into(),
        ..Picture::default()
    }
}

#[test]
fn a_prs_last_activity_is_githubs_time_and_its_state_keeps_its_own() {
    let mut quiet = Quiet::with("last-activity", &["orders"]);
    let seen = clock::parse("2026-11-02T10:00:00Z").unwrap();
    for (key, mine) in [("orders#1", true), ("orders#2", false)] {
        quiet.first_seen(&moved_at(key, mine, "2026-11-02T07:00:00Z"), seen);
    }
    let out = quiet.json(seen);
    for card in [&out["myPrs"][0], &out["repos"][0]["prs"][0]] {
        assert_eq!(card["activeAt"], "2026-11-02T07:00:00Z", "{card}");
        assert_eq!(card["since"], "2026-11-02T10:00:00Z", "{card}");
    }
}

#[test]
fn last_activity_falls_back_to_the_state_and_counts_a_check_turning_red() {
    for (state, updated_at, since, expected) in [
        (
            Pr::InReview,
            "",
            "2026-11-02T10:00:00Z",
            "2026-11-02T10:00:00Z",
        ),
        (
            Pr::InReview,
            "not a time",
            "2026-11-02T10:00:00Z",
            "2026-11-02T10:00:00Z",
        ),
        (
            Pr::CheckFailing,
            "2026-11-02T07:00:00Z",
            "2026-11-02T10:00:00Z",
            "2026-11-02T10:00:00Z",
        ),
        (
            Pr::CheckFailing,
            "2026-11-02T07:00:00Z",
            "2026-11-02T06:00:00Z",
            "2026-11-02T07:00:00Z",
        ),
    ] {
        let mut card = card(state, "", moved_at("orders#167", true, updated_at));
        card.since = clock::parse(since).unwrap();
        let facts = Shown::new(&card, "github.com", "acme/orders").facts();
        assert_eq!(facts["activeAt"], expected, "{state:?} {updated_at}");
        assert_eq!(facts["since"], since, "{state:?} {updated_at}");
    }
}

#[test]
fn both_pr_lists_follow_githubs_time_not_the_time_the_state_changed() {
    let mut quiet = Quiet::with("activity-order", &["orders"]);
    let at = |time: &str| clock::parse(time).unwrap();
    for (older, newer, mine) in [
        ("orders#1", "orders#2", true),
        ("orders#3", "orders#4", false),
    ] {
        let newer = moved_at(newer, mine, "2026-11-02T07:00:00Z");
        let older = moved_at(older, mine, "2026-11-02T06:00:00Z");
        quiet.first_seen(&newer, at("2026-11-02T08:00:00Z"));
        quiet.first_seen(&older, at("2026-11-02T09:00:00Z"));
    }
    let now = at("2026-11-02T10:00:00Z");
    let out = quiet.json(now);
    let numbers = |rows: &serde_json::Value| -> Vec<u64> {
        let rows = rows.as_array().unwrap().iter();
        rows.map(|row| row["number"].as_u64().unwrap()).collect()
    };
    assert_eq!(
        crate::mineband::MineBand::keys(&out),
        ["orders#2", "orders#1"]
    );
    let mine = crate::mineband::MineBand::window(&out, now);
    assert_eq!(numbers(&mine["cards"]), [2, 1]);
    let theirs = crate::reviewband::ReviewBand::window(&out, now);
    let filled = theirs["bands"].as_array().unwrap().iter();
    let filled: Vec<Vec<u64>> = filled
        .map(|band| numbers(&band["rows"]))
        .filter(|rows| !rows.is_empty())
        .collect();
    assert_eq!(filled, [[4, 3]]);
}

#[test]
fn panel_banner_from_real_status_json_for_gone_server_and_mixed_errors() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let dir = fresh_dir("prw-cards-gone-banner");
    let state_dir = prw_types::statedir::StateDir::new(&dir);
    std::fs::write(
        state_dir.config(),
        json!({"repos": [
            {"repo": "acme/orders", "name": "orders", "host": "github.com"},
            {"repo": "corp/tools", "name": "tools", "host": "git.corp.test"}
        ]})
        .to_string(),
    )
    .unwrap();
    let conn = store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);

    let as_of = clock::parse("2026-12-17T20:07:00Z").unwrap();
    let gone_at = clock::parse("2026-12-17T20:08:00Z").unwrap();
    keep::Keep::on(&conn)
        .note_put(keep::READ_WELL, "tools", &as_of.to_string())
        .unwrap();
    keep::Keep::on(&conn)
        .note_put(keep::READ_WELL, "orders", &gone_at.to_string())
        .unwrap();
    keep::Keep::on(&conn)
        .note_put(keep::SERVER_GONE, "git.corp.test", &gone_at.to_string())
        .unwrap();

    let under_min = gone_at + 30;
    let out_early = Status::of(&state_dir, &conn, &reg)
        .json(under_min, None, &|_| Vec::new())
        .unwrap();
    assert!(
        panel(&out_early, under_min).banner.is_none(),
        "gone under 1 min shows no bar: {out_early}"
    );

    let after_min = gone_at + 60;
    keep::Keep::on(&conn)
        .put_read_failing(
            "tools",
            &keep::ReadFailing {
                since: after_min,
                logged: after_min,
                network: false,
                why: "reading tools took over 8 s".into(),
            },
        )
        .unwrap();
    let out_gone = Status::of(&state_dir, &conn, &reg)
        .json(after_min, None, &|_| Vec::new())
        .unwrap();
    let banner = panel(&out_gone, after_min).banner.unwrap();
    assert_eq!(banner.tone, PanelTone::Amber);
    assert_eq!(
        banner.text,
        "Can't reach git.corp.test from this Mac since 20:08 · check the VPN or the network · cards as of 20:07"
    );
    assert_eq!(banner.detail, "");

    let later = gone_at + 180;
    keep::Keep::on(&conn)
        .put_read_failing(
            "tools",
            &keep::ReadFailing {
                since: later,
                logged: later,
                network: true,
                why: "different error words".into(),
            },
        )
        .unwrap();
    let out_later = Status::of(&state_dir, &conn, &reg)
        .json(later, None, &|_| Vec::new())
        .unwrap();
    assert_eq!(
        panel(&out_later, later).banner.unwrap().text,
        "Can't reach git.corp.test from this Mac since 20:08 · check the VPN or the network · cards as of 20:07"
    );

    keep::Keep::on(&conn)
        .put_read_failing(
            "orders",
            &keep::ReadFailing {
                since: later,
                logged: later,
                network: false,
                why: "Bad credentials (HTTP 401)".into(),
            },
        )
        .unwrap();
    let out_mixed = Status::of(&state_dir, &conn, &reg)
        .json(later, None, &|_| Vec::new())
        .unwrap();
    let mixed_banner = panel(&out_mixed, later).banner.unwrap();
    assert_eq!(mixed_banner.tone, PanelTone::Red);
    assert_eq!(
        mixed_banner.text,
        "GitHub is not signed in for orders · cards as of 20:08"
    );

    keep::Keep::on(&conn)
        .note_del(keep::SERVER_GONE, "git.corp.test")
        .unwrap();
    keep::Keep::on(&conn)
        .note_del(keep::READ_FAILING, "tools")
        .unwrap();
    keep::Keep::on(&conn)
        .put_read_failing(
            "orders",
            &keep::ReadFailing {
                since: later,
                logged: later,
                network: false,
                why: "unexpected schema answer".into(),
            },
        )
        .unwrap();
    let out_err = Status::of(&state_dir, &conn, &reg)
        .json(later, None, &|_| Vec::new())
        .unwrap();
    let err_banner = panel(&out_err, later).banner.unwrap();
    assert_eq!(err_banner.tone, PanelTone::Red);
    assert_eq!(err_banner.detail, "unexpected schema answer");

    std::fs::write(
        state_dir.config(),
        json!({"repos": [
            {"repo": "acme/orders", "name": "orders", "host": "github.com"},
            {"repo": "acme/billing", "name": "billing", "host": "github.com"}
        ]})
        .to_string(),
    )
    .unwrap();
    for name in ["orders", "billing"] {
        keep::Keep::on(&conn)
            .put_read_failing(
                name,
                &keep::ReadFailing {
                    since: later,
                    logged: later,
                    network: false,
                    why: "Bad credentials (HTTP 401)".into(),
                },
            )
            .unwrap();
    }
    let out_every = Status::of(&state_dir, &conn, &reg)
        .json(later, None, &|_| Vec::new())
        .unwrap();
    let every_banner = panel(&out_every, later).banner.unwrap();
    assert_eq!(every_banner.tone, PanelTone::Red);
    assert!(
        every_banner
            .text
            .starts_with("GitHub is not signed in for every repo"),
        "{every_banner:?}"
    );

    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn summary_interval_uses_config_least_value() {
    let dir = fresh_dir("prw-cards-summary-interval");
    let state_dir = prw_types::statedir::StateDir::new(&dir);
    std::fs::write(state_dir.config(), json!({"check_interval": 5}).to_string()).unwrap();

    let conn = store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);

    let summary = Status::of(&state_dir, &conn, &reg).summary().unwrap();
    assert_eq!(summary["interval"], json!(30), "{summary}");

    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
}
