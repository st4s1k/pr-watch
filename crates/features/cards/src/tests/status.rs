use prw_answers::panel::{PanelAnswer, PanelTone};
use prw_answers::updates::UpdateStatus;
use prw_core::githost::MockGitHost;
use prw_core::table::Who;
use prw_pr::picture::{Picture, Review};
use prw_pr::pr::Pr;
use prw_store::{keep, store};
use prw_types::clock;
use prw_types::loads::{Load, Loads};
use serde_json::json;

use super::Shown;
use crate::onecard::card;
use crate::panel::Panel;
use crate::seeded::Seeded;

fn panel(state: &crate::PageState, now: i64) -> PanelAnswer {
    let update = state
        .update
        .as_ref()
        .map_or_else(UpdateStatus::default, UpdateStatus::from_json);
    Panel::of_typed(
        &state.header,
        &state.repos,
        &state.my_prs,
        &update,
        now,
        true,
    )
}

#[test]
fn merged_by_you_uses_gh_login_without_me_in_config() {
    let mut seeded = Seeded::watching_repos("prw-cards-status", &["orders"]);
    let now = Seeded::now();

    for (key, merger) in [("orders#1", "me"), ("orders#2", "sam")] {
        let pic = Picture {
            key: key.into(),
            mine: true,
            merged: true,
            merged_by: merger.into(),
            ..Picture::default()
        };
        seeded.entered(
            &pic,
            now,
            &[(Pr::InReview, Who::App), (Pr::Merged, Who::Check)],
        );
    }

    let mut account = MockGitHost::new();
    account
        .expect_login()
        .withf(|host| host == "github.com")
        .times(1)
        .returning(|_| Ok("me".parse().unwrap()));

    let out = seeded.status_json(now, Some(&account));
    let mine = out["merged"]["mine"].as_array().unwrap();
    let first = mine.iter().find(|one| one["number"] == 1).unwrap();
    let second = mine.iter().find(|one| one["number"] == 2).unwrap();
    assert_eq!(first["byYou"], json!(true), "{first}");
    assert_eq!(second["byYou"], json!(false), "{second}");
}

#[test]
fn unwatched_repo_leaves_summary_counts_and_merged_list_and_returns_when_rewatched() {
    let both = json!({"repos": [
        {"repo": "acme/orders", "name": "orders", "me": "ann"},
        {"repo": "acme/billing", "name": "billing", "me": "ann"}
    ]});
    let only_orders = json!({"repos": [
        {"repo": "acme/orders", "name": "orders", "me": "ann"}
    ]});
    let mut seeded = Seeded::watching("prw-cards-unwatched", &both);
    let now = Seeded::now();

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
            seeded
                .keep()
                .note_put("review-offered", key, "abc1234")
                .unwrap();
        }
        if merged {
            seeded.entered(
                &pic,
                now,
                &[(Pr::InReview, Who::App), (Pr::Merged, Who::Check)],
            );
        } else {
            seeded.seen_open(&pic, now);
        }
    }

    seeded.config(&only_orders);
    let summary = seeded.status().summary().unwrap();
    assert_eq!(summary["yourTurn"], json!(1), "{summary}");

    let state = seeded.status_state(now, None);
    let out = state.json();
    let merged_mine = out["merged"]["mine"].as_array().unwrap();
    assert_eq!(merged_mine.len(), 1, "{merged_mine:?}");
    assert_eq!(merged_mine[0]["repo"], json!("orders"));
    assert_eq!(
        merged_mine[0]["url"],
        json!("https://github.com/acme/orders/pull/2")
    );
    let panel = panel(&state, now);
    assert_eq!(panel.your_turn, 1, "{panel:?}");

    seeded.config(&both);
    let summary_both = seeded.status().summary().unwrap();
    assert_eq!(summary_both["yourTurn"], json!(2), "{summary_both}");

    let out_both = seeded.status_json(now, None);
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
}

fn own_json_of(card: &crate::Card) -> serde_json::Value {
    let own = crate::owncard::OwnCard::from_card(crate::owncard::OwnCardBuild {
        card,
        host: "github.com",
        repo: "acme/orders",
        last_read: None,
        steps: Vec::new(),
        auto_merge: false,
        by_itself: false,
    });
    Shown::own_json(&own)
}

#[test]
fn a_pr_with_no_head_yet_shows_an_empty_head() {
    let card = card(Pr::YourCall, "", Picture::default());
    let facts = own_json_of(&card);
    assert_eq!(facts["head"], "", "{facts}");
}

#[test]
fn a_pr_never_reviewed_sends_no_review() {
    let card = card(Pr::InReview, "", Picture::default());
    assert_eq!(own_json_of(&card)["review"], serde_json::Value::Null);
}

#[test]
fn a_reviewed_pr_sends_its_stored_summary() {
    let pic = Picture {
        private_head: Some("abc1234".parse().unwrap()),
        ..Picture::default()
    };
    let mut card = card(Pr::InReview, "", pic);
    card.review.summary = "S".into();
    assert_eq!(own_json_of(&card)["review"]["summary"], "S");
}

#[test]
fn status_json_uses_login_cache_without_calling_github_again() {
    prw_core::login::LoginCache::clear();
    let mut seeded = Seeded::watching_repos("prw-cards-cache", &["orders"]);
    let now = Seeded::now();

    let pic = Picture {
        key: "orders#1".into(),
        mine: true,
        merged: true,
        merged_by: "me".into(),
        ..Picture::default()
    };
    seeded.entered(
        &pic,
        now,
        &[(Pr::InReview, Who::App), (Pr::Merged, Who::Check)],
    );

    prw_core::login::LoginCache::put("github.com", "me".parse().unwrap(), now);
    let mut account = MockGitHost::new();
    account.expect_login().times(0);

    let out = seeded.status_json(now, Some(&account));
    let mine = out["merged"]["mine"].as_array().unwrap();
    assert_eq!(mine[0]["byYou"], json!(true));
}

#[test]
fn status_json_does_not_refresh_expired_or_untimestamped_login_cache() {
    let host = "ghe.status.test";
    let mut seeded = Seeded::watching(
        "prw-cards-status-ttl",
        &json!({"repos": [{"repo": "acme/orders", "name": "orders", "host": host}]}),
    );
    let now = Seeded::now();

    let pic = Picture {
        key: "orders#1".into(),
        mine: true,
        merged: true,
        merged_by: "old".into(),
        ..Picture::default()
    };
    seeded.entered(
        &pic,
        now,
        &[(Pr::InReview, Who::App), (Pr::Merged, Who::Check)],
    );

    prw_core::login::LoginCache::forget(host);
    seeded.keep().note_put("github_login", host, "old").unwrap();
    let _ = seeded.status_json(now, None);
    assert!(
        prw_core::login::LoginCache::get(host, now).is_none(),
        "un-timestamped note must not populate LoginCache"
    );

    prw_core::login::LoginCache::forget(host);
    seeded
        .keep()
        .note_put("github_login_at", host, &(now - 4000).to_string())
        .unwrap();
    let _ = seeded.status_json(now, None);
    assert!(
        prw_core::login::LoginCache::get(host, now).is_none(),
        "expired note must not populate LoginCache"
    );

    prw_core::login::LoginCache::forget(host);
    seeded
        .keep()
        .note_put("github_login_at", host, &(now - 100).to_string())
        .unwrap();
    let _ = seeded.status_json(now, None);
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
}

fn teammate_line(findings: u32) -> serde_json::Value {
    let mut seeded = Seeded::watching_repos(&format!("prw-cards-findings-{findings}"), &["orders"]);
    let now = Seeded::now();
    let pic = Picture {
        key: "orders#7".into(),
        mine: false,
        findings,
        ..Picture::default()
    };
    seeded.entered(&pic, now, &[(Pr::InReview, Who::App)]);
    let state = seeded.status_state(now, None);
    let mut shown = state.repos[0].prs[0].clone();
    shown.sessions.past = Some(prw_answers::cardsessions::PastSession::default());
    shown.run.reviewed = Some(prw_answers::cardrun::ReviewedRun {
        head: "9f8e7d6c5b4a".into(),
        steps: vec![prw_answers::cardrun::RunStepInfo {
            state: "done".into(),
            actions: Some(4),
            ..prw_answers::cardrun::RunStepInfo::default()
        }],
        ..prw_answers::cardrun::ReviewedRun::default()
    });
    let header = crate::pageheader::PageHeader::calm();
    let card = crate::reviewcard::ReviewCard::of(
        &shown,
        &header,
        &[],
        crate::section::Section::InReview,
        crate::reviewcard::Runs {
            live: false,
            shown: false,
        },
        now,
    )
    .unwrap();
    serde_json::to_value(&card.line[0]).unwrap()
}

fn dropped_on_card(level: &str) -> serde_json::Value {
    dropped_after(level, Vec::new())
}

fn dropped_after(level: &str, reviews: Vec<Review>) -> serde_json::Value {
    let mut seeded = Seeded::watching(
        &format!("prw-cards-dropped-{level}-{}", reviews.len()),
        &json!({"review_level": level, "repos": [{"repo": "acme/orders", "name": "orders"}]}),
    );
    let now = Seeded::now();
    let key = "orders#7";
    let pic = Picture {
        key: key.into(),
        mine: false,
        head: "abc1234".parse().ok(),
        reviews,
        ..Picture::default()
    };
    seeded
        .keep()
        .note_put("review-dropped", key, "abc1234")
        .unwrap();
    seeded.entered(&pic, now, &[(Pr::InReview, Who::App)]);
    seeded.status_json(now, None)["repos"][0]["prs"][0]["approvalDropped"].clone()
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

fn row_of(pending: &[&str], failing: u32) -> crate::owncard::OwnCard {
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
    let mut row = crate::owncard::OwnCard::from_card(crate::owncard::OwnCardBuild {
        card: &card,
        host: "github.com",
        repo: "acme/orders",
        last_read: None,
        steps: Vec::new(),
        auto_merge: false,
        by_itself: false,
    });
    row.current = true;
    row.review = Some(crate::owncard::OwnReview {
        reviewed_at: Some("2026-11-02T09:22:00Z".into()),
        ..crate::owncard::OwnReview::default()
    });
    row
}

fn mine_state(row: &crate::owncard::OwnCard) -> serde_json::Value {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    crate::minestate::MineState::of(
        row,
        &crate::pageheader::PageHeader::default(),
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
            &json!("Waits for check - test"),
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
    assert_eq!(row.ci.running_checks, Vec::<String>::new());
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
    let own = crate::owncard::OwnCard::from_card(crate::owncard::OwnCardBuild {
        card: &card,
        host: "github.com",
        repo: "acme/orders",
        last_read: None,
        steps: Vec::new(),
        auto_merge: false,
        by_itself: false,
    });
    Shown::own_json(&own)["review"].clone()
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
    let seeded = Seeded::watching("prw-cards-config", &json!({}));
    let now = Seeded::now();
    let read = || seeded.status_json(now, None)["configProblem"].clone();
    std::fs::write(seeded.state_dir.config(), "{\"repos\": [").unwrap();
    let problem = read();
    assert!(
        problem["text"].as_str().unwrap().contains("does not parse"),
        "{problem}"
    );
    assert_eq!(problem["hasBackup"], false);
    std::fs::write(seeded.state_dir.config().with_extension("json.bak"), "{}").unwrap();
    assert_eq!(read()["hasBackup"], true);
    seeded.config(&json!({}));
    assert!(read().is_null(), "a fixed file: no bar");
}

#[test]
fn slow_or_failing_repo_exposes_last_read_and_picture_opened_does_not_refresh_it() {
    let mut seeded = Seeded::watching_repos("prw-cards-lastread", &["slow", "good"]);

    let t_read = Seeded::now();
    let t_now = t_read + 720;
    for (key, mine) in [("slow#1", true), ("slow#2", false), ("good#3", true)] {
        let pic = Picture {
            key: key.into(),
            mine,
            ..Picture::default()
        };
        seeded.entered(&pic, t_read, &[(Pr::InReview, Who::App)]);
    }

    seeded
        .keep()
        .note_put(keep::READ_SLOW, "slow", "1")
        .unwrap();
    let out = seeded.status_json(t_now, None);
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

    read_well(&seeded, "slow", t_read);
    let opened_at = t_read + 600;
    Picture::opened(
        &mut seeded.conn,
        "slow#9",
        &"PRJ-9".parse().unwrap(),
        opened_at,
        true,
    )
    .unwrap();
    let out2 = seeded.status_json(t_now, None);
    let slow_mine2 = out2["myPrs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["repo"] == "slow")
        .unwrap();
    assert_eq!(slow_mine2["lastRead"], clock::stamp(t_read));

    seeded.keep().note_del(keep::READ_SLOW, "slow").unwrap();
    seeded
        .keep()
        .note_put(
            keep::READ_FAILING,
            "slow",
            &format!("{t_now}|{t_now}|HTTP 502"),
        )
        .unwrap();
    let out_fail = seeded.status_json(t_now, None);
    let slow_fail = out_fail["myPrs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["repo"] == "slow")
        .unwrap();
    assert_eq!(slow_fail["lastRead"], clock::stamp(t_read));

    seeded.keep().note_del(keep::READ_FAILING, "slow").unwrap();
    let out_good = seeded.status_json(t_now, None);
    let slow_good = out_good["myPrs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["repo"] == "slow")
        .unwrap();
    assert!(slow_good["lastRead"].is_null());
}

fn read_well(seeded: &Seeded, repo: &str, at: i64) {
    seeded
        .keep()
        .note_put(keep::READ_WELL, repo, &at.to_string())
        .unwrap();
}

#[test]
fn the_timeline_is_the_last_80_moves_that_were_not_refused_newest_first() {
    let seeded = Seeded::watching_repos("prw-cards-timeline", &["orders"]);
    let start = Seeded::now();
    seeded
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
    let out = seeded.status_json(start + 200, None);
    assert_eq!(Loads::count(Load::MoveRows), 80);
    let lines = out["timeline"].as_array().unwrap();
    assert_eq!(lines.len(), 80);
    assert_eq!(
        lines[0],
        json!({
            "at": "2026-12-06T12:01:39Z", "kind": "new", "repo": "orders",
            "text": "orders #99: New → In review (check)",
            "url": "https://github.com/acme/orders/pull/99",
        })
    );
    assert_eq!(
        lines[79],
        json!({
            "at": "2026-12-06T12:00:20Z", "kind": "new", "repo": "orders",
            "text": "orders #20: New → In review (check)",
            "url": "https://github.com/acme/orders/pull/20",
        })
    );
}

#[test]
fn a_repo_without_open_prs_counts_as_read_by_its_note() {
    let seeded = Seeded::watching_repos("prw-cards-quiet-read", &["orders"]);
    let read = clock::parse("2026-12-06T11:56:00Z").unwrap();
    let now = Seeded::now();
    read_well(&seeded, "orders", read);
    let state = seeded.status_state(now, None);
    let out = state.json();
    assert_eq!(out["repos"][0]["waiting"], json!(false), "{out}");
    assert_eq!(out["repos"][0]["asOf"], json!(clock::stamp(read)));
    assert_eq!(out["loading"], json!(false));
    let band = crate::reviewband::ReviewBand::window(&state.header, &state.repos, now);
    assert!(band.loading.is_none(), "{band:?}");
    let asks = band
        .bands
        .iter()
        .find(|one| one.name == "review_requested")
        .unwrap();
    assert_eq!(asks.empty, "Nobody asks you for a review right now");
}

#[test]
fn a_repo_never_read_still_waits() {
    let seeded = Seeded::watching_repos("prw-cards-quiet-never", &["orders"]);
    let now = Seeded::now();
    let out = seeded.status_json(now, None);
    assert_eq!(out["repos"][0]["waiting"], json!(true));
    assert_eq!(out["loading"], json!(true));
}

#[test]
fn a_quiet_repo_read_once_and_now_failing_gets_the_cover() {
    let seeded = Seeded::watching_repos("prw-cards-quiet-cover", &["orders"]);
    let read = clock::parse("2026-12-06T11:56:00Z").unwrap();
    let now = Seeded::now();
    let since = now - 120;
    read_well(&seeded, "orders", read);
    seeded
        .keep()
        .note_put(
            keep::READ_FAILING,
            "orders",
            &format!("{since}|{now}|dial tcp: no such host"),
        )
        .unwrap();
    let mut state = seeded.status_state(now, None);
    let out = state.json();
    assert_eq!(out["github"]["asOf"], json!(clock::stamp(read)), "{out}");
    assert_eq!(out["loading"], json!(false));
    state.header.watcher.checking = false;
    state.header.watcher.interval = 60;
    let cover = crate::cover::Cover::of(&state.header, &state.repos, now).expect("cover");
    assert_eq!(cover["line"], "Can't reach github.com · VPN or network?");
    assert!(
        cover["sub"].as_str().unwrap().contains("last read"),
        "{cover}"
    );
}

#[test]
fn one_read_quiet_repo_ends_the_page_wait_beside_a_never_read_one() {
    let seeded = Seeded::watching_repos("prw-cards-quiet-two", &["orders", "web"]);
    let now = Seeded::now();
    read_well(&seeded, "orders", now - 120);
    let out = seeded.status_json(now, None);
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
    let mut seeded = Seeded::watching_repos("prw-cards-quiet-cards", &["orders"]);
    let read = clock::parse("2026-12-06T11:50:00Z").unwrap();
    let now = Seeded::now();
    let pic = Picture {
        key: "orders#4".into(),
        ..Picture::default()
    };
    seeded.seen_open(&pic, read);
    let out = seeded.status_json(now, None);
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
    let mut seeded = Seeded::watching_repos("prw-cards-last-activity", &["orders"]);
    let seen = clock::parse("2026-11-02T10:00:00Z").unwrap();
    for (key, mine) in [("orders#1", true), ("orders#2", false)] {
        seeded.seen_open(&moved_at(key, mine, "2026-11-02T07:00:00Z"), seen);
    }
    let out = seeded.status_json(seen, None);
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
        let facts = own_json_of(&card);
        assert_eq!(facts["activeAt"], expected, "{state:?} {updated_at}");
        assert_eq!(facts["since"], since, "{state:?} {updated_at}");
    }
}

#[test]
fn both_pr_lists_follow_githubs_time_not_the_time_the_state_changed() {
    let mut seeded = Seeded::watching_repos("prw-cards-activity-order", &["orders"]);
    let at = |time: &str| clock::parse(time).unwrap();
    for (older, newer, mine) in [
        ("orders#1", "orders#2", true),
        ("orders#3", "orders#4", false),
    ] {
        let newer = moved_at(newer, mine, "2026-11-02T07:00:00Z");
        let older = moved_at(older, mine, "2026-11-02T06:00:00Z");
        seeded.seen_open(&newer, at("2026-11-02T08:00:00Z"));
        seeded.seen_open(&older, at("2026-11-02T09:00:00Z"));
    }
    let now = at("2026-11-02T10:00:00Z");
    let state = seeded.status_state(now, None);
    assert_eq!(
        crate::mineband::MineBand::keys(&state.my_prs),
        ["orders#2", "orders#1"]
    );
    let mine = crate::mineband::MineBand::window(&state.header, &state.my_prs, now);
    let mine_numbers: Vec<u64> = mine.cards.iter().map(|card| card.number.get()).collect();
    assert_eq!(mine_numbers, [2, 1]);
    let theirs = crate::reviewband::ReviewBand::window(&state.header, &state.repos, now);
    let filled: Vec<Vec<u64>> = theirs
        .bands
        .iter()
        .map(|band| band.rows.iter().map(|row| row.number.get()).collect())
        .filter(|rows: &Vec<u64>| !rows.is_empty())
        .collect();
    assert_eq!(filled, [[4, 3]]);
}

#[test]
fn panel_banner_from_real_status_json_for_gone_server_and_mixed_errors() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let seeded = Seeded::watching(
        "prw-cards-gone-banner",
        &json!({"repos": [
            {"repo": "acme/orders", "name": "orders", "host": "github.com"},
            {"repo": "corp/tools", "name": "tools", "host": "git.corp.test"}
        ]}),
    );

    let as_of = clock::parse("2026-12-17T20:07:00Z").unwrap();
    let gone_at = clock::parse("2026-12-17T20:08:00Z").unwrap();
    read_well(&seeded, "tools", as_of);
    read_well(&seeded, "orders", gone_at);
    seeded
        .keep()
        .note_put(keep::SERVER_GONE, "git.corp.test", &gone_at.to_string())
        .unwrap();

    let under_min = gone_at + 30;
    let out_early = seeded.status_state(under_min, None);
    assert!(
        panel(&out_early, under_min).banner.is_none(),
        "gone under 1 min shows no bar: {}",
        out_early.json()
    );

    let after_min = gone_at + 60;
    seeded
        .keep()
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
    let out_gone = seeded.status_state(after_min, None);
    let banner = panel(&out_gone, after_min).banner.unwrap();
    assert_eq!(banner.tone, PanelTone::Amber);
    assert_eq!(
        banner.text,
        format!(
            "Can't reach git.corp.test from {} since 20:08 · check the VPN or the network · cards as of 20:07",
            prw_types::System::current().this_computer()
        )
    );
    assert_eq!(banner.detail, "");

    let later = gone_at + 180;
    seeded
        .keep()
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
    let out_later = seeded.status_state(later, None);
    assert_eq!(
        panel(&out_later, later).banner.unwrap().text,
        format!(
            "Can't reach git.corp.test from {} since 20:08 · check the VPN or the network · cards as of 20:07",
            prw_types::System::current().this_computer()
        )
    );

    seeded
        .keep()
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
    let out_mixed = seeded.status_state(later, None);
    let mixed_banner = panel(&out_mixed, later).banner.unwrap();
    assert_eq!(mixed_banner.tone, PanelTone::Red);
    assert_eq!(
        mixed_banner.text,
        "GitHub is not signed in for orders · cards as of 20:08"
    );

    seeded
        .keep()
        .note_del(keep::SERVER_GONE, "git.corp.test")
        .unwrap();
    seeded.keep().note_del(keep::READ_FAILING, "tools").unwrap();
    seeded
        .keep()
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
    let out_err = seeded.status_state(later, None);
    let err_banner = panel(&out_err, later).banner.unwrap();
    assert_eq!(err_banner.tone, PanelTone::Red);
    assert_eq!(err_banner.detail, "unexpected schema answer");

    seeded.config(&json!({"repos": [
        {"repo": "acme/orders", "name": "orders", "host": "github.com"},
        {"repo": "acme/billing", "name": "billing", "host": "github.com"}
    ]}));
    for name in ["orders", "billing"] {
        seeded
            .keep()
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
    let out_every = seeded.status_state(later, None);
    let every_banner = panel(&out_every, later).banner.unwrap();
    assert_eq!(every_banner.tone, PanelTone::Red);
    assert!(
        every_banner
            .text
            .starts_with("GitHub is not signed in for every repo"),
        "{every_banner:?}"
    );
}

#[test]
fn summary_interval_uses_config_least_value() {
    let seeded = Seeded::watching("prw-cards-summary-interval", &json!({"check_interval": 5}));

    let summary = seeded.status().summary().unwrap();
    assert_eq!(summary["interval"], json!(30), "{summary}");
}

#[test]
fn prw_cards_json_pins_every_key_of_a_teammates_card() {
    let mut seeded = Seeded::watching_repos("prw-cards-public-teammate", &["orders"]);
    let now = Seeded::now();
    let mut pic = Picture {
        key: "orders#11".into(),
        mine: false,
        title: "Tighten retries".into(),
        branch: "fix/retries".into(),
        base: "main".into(),
        main: "main".into(),
        author: "sam".into(),
        head: Some("abcdef1234567890".parse().unwrap()),
        size: 42,
        created_at: "2026-11-20T09:00:00Z".into(),
        updated_at: "2026-11-20T10:00:00Z".into(),
        merge_state: "CLEAN".into(),
        ..Picture::default()
    };
    pic.flags.review_requested = true;
    seeded.seen_open(&pic, now);

    let public = seeded.status().public().unwrap();
    assert_eq!(public["version"], json!(1));
    let card = &public["cards"][0];
    let mut keys: Vec<&str> = card
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "activeAt",
            "approvalDropped",
            "author",
            "authorName",
            "autoReview",
            "background",
            "base",
            "behindMain",
            "branch",
            "changesUrl",
            "ci",
            "claim",
            "createdAt",
            "defaultBranch",
            "draft",
            "head",
            "key",
            "lastRead",
            "level",
            "levelWhy",
            "lines",
            "live",
            "liveLock",
            "lock",
            "mergeAfter",
            "mergeState",
            "missingChecks",
            "move",
            "myOpenThreads",
            "needsYou",
            "notStarted",
            "number",
            "owner",
            "parked",
            "pass",
            "past",
            "queued",
            "readyAt",
            "reason",
            "rebase",
            "repo",
            "reviewDecision",
            "section",
            "since",
            "stale",
            "staleMain",
            "state",
            "stateName",
            "stateWord",
            "stopped",
            "stops",
            "tag",
            "ticket",
            "title",
            "url",
            "why",
        ]
    );
    let mut ci_keys: Vec<&str> = card["ci"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    ci_keys.sort_unstable();
    assert_eq!(
        ci_keys,
        ["failing", "passed", "pending", "runningChecks", "state"]
    );
    assert_eq!(card["stale"], json!(false));
    assert_eq!(card["claim"], serde_json::Value::Null);
    assert_eq!(card["lock"], serde_json::Value::Null);
    assert_eq!(card["past"], serde_json::Value::Null);
    assert_eq!(card["live"], json!([]));
    assert_eq!(card["section"], json!("review_requested"));
    assert_eq!(card["move"], json!(true));
}

#[test]
fn prw_cards_json_pins_every_key_of_your_own_card() {
    let mut seeded = Seeded::watching_repos("prw-cards-public-own", &["orders"]);
    let now = Seeded::now();
    let pic = Picture {
        key: "orders#12".into(),
        mine: true,
        title: "Add typed cards".into(),
        branch: "feat/typed".into(),
        base: "main".into(),
        main: "main".into(),
        author: "me".into(),
        head: Some("abcdef1234567890".parse().unwrap()),
        private_head: Some("abcdef1234567890".parse().unwrap()),
        size: 42,
        commits: 2,
        created_at: "2026-11-20T09:00:00Z".into(),
        updated_at: "2026-11-20T10:00:00Z".into(),
        merge_state: "CLEAN".into(),
        requested: vec!["sam".into()],
        teammate_comments: 1,
        checks: prw_pr::picture::Checks {
            total: 1,
            failing: 1,
            rows: vec![prw_pr::picture::FailedCheck {
                name: "ci/build".into(),
                url: "https://github.com/acme/orders/actions/runs/10".into(),
                at: "2026-11-20T10:01:00Z".into(),
            }],
            ..prw_pr::picture::Checks::default()
        },
        threads: vec![prw_pr::picture::Thread {
            id: "PRRT_1".into(),
            path: "src/lib.rs".into(),
            line: 7,
            by: "sam".into(),
            name: "Sam".into(),
            url: "https://github.com/acme/orders/pull/12#discussion_r1".into(),
            body: "Check this edge.".into(),
            ..prw_pr::picture::Thread::default()
        }],
        ..Picture::default()
    };
    seeded.seen_open(&pic, now);
    prw_pr::engine::PrivateHead::set(&seeded.conn, "orders#12", "abcdef1234567890").unwrap();
    seeded
        .keep()
        .note_put("said", "orders#12/PRRT_1", "your call: two options")
        .unwrap();
    seeded
        .keep()
        .note_put(prw_pr::items::SUMMARY, "orders#12", "Looks mostly good.")
        .unwrap();
    let mut ctx = seeded.ctx(now);
    let job = prw_pr::request::PullRequest::load(&ctx, "orders#12")
        .unwrap()
        .into_kept()
        .job;
    prw_pr::items::PrItem::of("orders#12", "f1")
        .of_kind(Some("finding"))
        .advance(&mut ctx, prw_pr::item::ItemEvent::Found, Who::App, &job)
        .unwrap();
    prw_pr::items::PrItem::of("orders#12", "f2")
        .of_kind(Some("finding"))
        .advance(&mut ctx, prw_pr::item::ItemEvent::Found, Who::App, &job)
        .unwrap();
    prw_pr::items::PrItem::of("orders#12", "f2")
        .advance(&mut ctx, prw_pr::item::ItemEvent::MarkDone, Who::You, "")
        .unwrap();
    prw_pr::items::PrItem::of("orders#12", "c1")
        .of_kind(Some("change"))
        .advance(&mut ctx, prw_pr::item::ItemEvent::Found, Who::App, &job)
        .unwrap();
    drop(ctx);
    seeded
        .keep()
        .note_put(
            prw_pr::items::DETAIL,
            "orders#12/f1",
            &json!({"title": "Edge case", "file": "src/lib.rs", "line": 10, "where": "", "problem": "Panics on empty", "fix": "Guard empty", "severity": "major", "ac": ""}).to_string(),
        )
        .unwrap();
    seeded
        .keep()
        .note_put(
            prw_pr::items::DETAIL,
            "orders#12/f2",
            &json!({"title": "Typo", "file": "src/lib.rs", "line": 3, "where": "", "problem": "Misspelled", "fix": "Rename", "severity": "minor", "ac": ""}).to_string(),
        )
        .unwrap();
    seeded
        .keep()
        .note_put(
            prw_pr::items::DETAIL,
            "orders#12/c1",
            &json!({"why": "cleaner", "by": "me", "finding": ""}).to_string(),
        )
        .unwrap();

    let public = seeded.status().public().unwrap();
    assert_eq!(public["version"], json!(1));
    let card = &public["cards"][0];
    let sorted_keys = |value: &serde_json::Value| -> Vec<String> {
        let mut keys: Vec<String> = value.as_object().unwrap().keys().cloned().collect();
        keys.sort_unstable();
        keys
    };
    assert_eq!(
        sorted_keys(card),
        [
            "activeAt",
            "author",
            "authorName",
            "autoFix",
            "autoReview",
            "background",
            "behindMain",
            "branch",
            "calls",
            "can",
            "changedSince",
            "changesUrl",
            "ci",
            "claim",
            "commits",
            "conflict",
            "createdAt",
            "current",
            "draft",
            "edited",
            "endedFix",
            "fixPush",
            "fork",
            "fromReviewers",
            "hand",
            "handed",
            "head",
            "key",
            "lastRead",
            "lines",
            "live",
            "merge",
            "mergeAfter",
            "mergeState",
            "mine",
            "missingChecks",
            "myOpenThreads",
            "notStarted",
            "number",
            "owner",
            "parked",
            "pass",
            "past",
            "queued",
            "ready",
            "rebase",
            "repo",
            "review",
            "reviewDecision",
            "reviewers",
            "settle",
            "since",
            "solve",
            "staged",
            "stale",
            "staleMain",
            "startsByItself",
            "state",
            "stateName",
            "stateWord",
            "steps",
            "stopped",
            "thread",
            "ticket",
            "title",
            "url",
            "wait",
            "why",
        ]
    );
    assert_eq!(
        sorted_keys(&card["ci"]),
        ["failing", "passed", "pending", "runningChecks", "state"]
    );
    assert_eq!(
        sorted_keys(&card["ci"]["failing"][0]),
        ["at", "canRerun", "name", "required", "rerun", "run", "session", "url"]
    );
    assert_eq!(
        sorted_keys(&card["ready"]),
        ["approval", "headsUp", "line", "missing", "ready"]
    );
    assert_eq!(
        sorted_keys(&card["ready"]["line"]),
        ["checks", "items", "left", "state"]
    );
    assert_eq!(
        sorted_keys(&card["ready"]["missing"][0]),
        ["act", "kind", "n", "owner", "point", "say"]
    );
    assert_eq!(
        sorted_keys(&card["fromReviewers"]),
        ["changesRequested", "count", "groups", "items", "threads"]
    );
    assert_eq!(
        sorted_keys(&card["fromReviewers"]["threads"][0]),
        [
            "answered", "by", "comments", "heard", "id", "kind", "label", "line", "mark", "name",
            "noted", "open", "outdated", "path", "resolved", "said", "unread", "url", "words",
        ]
    );
    assert_eq!(
        sorted_keys(&card["fromReviewers"]["threads"][0]["said"]),
        ["posted", "pushed", "reply", "state", "unsure", "why"]
    );
    assert_eq!(
        sorted_keys(&card["fromReviewers"]["groups"][0]),
        ["by", "count", "ids", "name"]
    );
    assert_eq!(
        sorted_keys(&card["review"]),
        [
            "acs",
            "carried",
            "findings",
            "fixed",
            "head",
            "noTicket",
            "reviewedAt",
            "summary",
            "ticket",
        ]
    );
    assert_eq!(
        sorted_keys(&card["review"]["findings"][0]),
        [
            "ac", "existing", "fallback", "file", "fix", "id", "line", "link", "mark", "problem",
            "severity", "state", "stays", "title", "where", "why",
        ]
    );
    assert_eq!(
        sorted_keys(&card["review"]["fixed"][0]),
        ["file", "id", "line", "link", "problem"]
    );
    assert_eq!(
        sorted_keys(&card["handed"][0]),
        ["at", "by", "closed", "done", "finding", "id", "open", "what", "why"]
    );
    assert_eq!(sorted_keys(&card["settle"]), ["findings", "top"]);
    assert_eq!(sorted_keys(&card["calls"][0]), ["id", "key", "text"]);
    assert_eq!(sorted_keys(&card["can"]), ["rebase", "solve"]);
    assert_eq!(sorted_keys(&card["thread"]), ["owners", "tell"]);
    assert_eq!(sorted_keys(&card["wait"]), ["after", "mark"]);
    assert_eq!(
        sorted_keys(&card["reviewers"]),
        ["askedLine", "default", "groups", "off", "people"]
    );
    assert_eq!(sorted_keys(&card["autoFix"]), ["on"]);
    assert_eq!(sorted_keys(&card["fixPush"]), ["on"]);
    assert_eq!(card["mine"], json!(true));
}
