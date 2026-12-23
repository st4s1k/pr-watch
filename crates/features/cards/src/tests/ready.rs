use prw_pr::call::{ENDED_FIXES, READ_FOUND, REREAD_WHY, WAITS_FOR_CALL};
use prw_pr::missing::Missing;
use prw_pr::picture::{AskEvent, Checks, MergeFacts, Picture, Review, Thread};
use prw_pr::pr::Pr;
use prw_store::checkouts::{FIX_STOPPED, LEFTOVERS_ACT, REBASE_STOPPED, UNSAVED};
use serde_json::{json, Value};

use super::Ready;
use crate::card::Card;
use crate::mineentry::Entry;
use crate::minefold::MineFold;
use crate::onecard::card;
use crate::seeded::Seeded;

fn points(card: &Card, number: u64) -> Vec<Value> {
    let ready = Ready::new(card).json();
    ready["missing"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|point| point["point"] == number)
        .cloned()
        .collect()
}

fn behind(conflicts: bool) -> Picture {
    Picture {
        mine: true,
        head: "abc1234".parse().ok(),
        main_diff: prw_pr::picture::MainDiff {
            behind_main: !conflicts,
            conflicts,
        },
        ..Picture::default()
    }
}

#[test]
fn a_pr_behind_main_offers_rebase_now() {
    let card = card(Pr::BehindMain, "", behind(false));
    let found = points(&card, 6);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0]["kind"], "behind");
    assert_eq!(found[0]["act"], "Rebase now");
}

#[test]
fn a_conflict_card_has_no_rebase_now() {
    let card = card(Pr::ConflictsWithMain, "", behind(true));
    let found = points(&card, 6);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0]["kind"], "conflict");
    assert_eq!(found[0]["say"], "Conflicts with main · PR Watch");
    assert_eq!(found[0]["act"], Value::Null, "{found:?}");
}

#[test]
fn a_your_call_from_leftover_files_names_the_menu_for_set_aside_and_keep() {
    let why = format!("{FIX_STOPPED} 3 times: {UNSAVED}: /work/orders-167");
    let card = card(Pr::YourCall, &why, Picture::default());
    let call = points(&card, 7);
    assert_eq!(call.len(), 1, "{call:?}");
    assert_eq!(call[0]["say"], "Leftover files block the fix");
    assert_eq!(call[0]["act"], LEFTOVERS_ACT);
    assert_eq!(call[0]["owner"], "you");
}

#[test]
fn a_stopped_rebase_from_leftover_files_names_the_same_menu() {
    let why = format!("{REBASE_STOPPED}: {UNSAVED}: /work/orders-167. {LEFTOVERS_ACT}");
    let card = card(Pr::YourCall, &why, Picture::default());
    let call = points(&card, 7);
    assert_eq!(call.len(), 1, "{call:?}");
    assert_eq!(call[0]["say"], "Leftover files block the rebase");
    assert_eq!(call[0]["act"], LEFTOVERS_ACT);
    assert_eq!(call[0]["owner"], "you");
}

const ASKED_AT: &str = "2026-12-03T10:11:00Z";
const SIX: [&str; 6] = ["ann", "bo", "cy", "di", "ed", "fa"];

fn asked(login: &str, at: &str) -> AskEvent {
    AskEvent {
        login: login.into(),
        at: at.into(),
        removed: false,
    }
}

fn review(by: &str, head: &str) -> Review {
    Review {
        by: by.into(),
        state: "COMMENTED".into(),
        head: head.parse().ok(),
        ..Review::default()
    }
}

fn waiting(requested: &[&str], asks: Vec<AskEvent>, reviews: Vec<Review>) -> Value {
    approval_of(Picture {
        requested: requested.iter().map(ToString::to_string).collect(),
        asks,
        reviews,
        ..open()
    })
}

fn open() -> Picture {
    Picture {
        author: "me".into(),
        head: "abc1234".parse().ok(),
        ..Picture::default()
    }
}

fn approval_of(pic: Picture) -> Value {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let ready = Ready::new(&card(Pr::InReview, "", pic)).json();
    let items = ready["line"]["items"].as_array().unwrap();
    let approval = items.iter().find(|item| item["kind"] == "approval");
    approval.unwrap().clone()
}

#[test]
fn a_fix_start_that_a_fault_stopped_is_a_heads_up_also_with_no_review_yet() {
    let mut fixing = card(Pr::Fixing, "", open());
    fixing.review.heads_up = vec!["the doc lags".into()];
    let heads = |card: &Card| Ready::new(card).json()["headsUp"].clone();
    assert_eq!(heads(&fixing), json!([]));
    fixing.fix_fault = Some("the fix session did not start: no claude".into());
    assert_eq!(
        heads(&fixing),
        json!(["the fix session did not start: no claude"])
    );
}

fn six_events() -> Vec<AskEvent> {
    SIX.iter()
        .enumerate()
        .map(|(at, login)| asked(login, &format!("2026-12-03T1{at}:11:00Z")))
        .collect()
}

#[test]
fn six_asked_nobody_reviewed() {
    let item = waiting(&SIX, six_events(), Vec::new());
    assert_eq!(
        item["say"],
        "waits for approval · 6 asked since Dec 3 10:11 · nobody has reviewed yet"
    );
    assert_eq!(item["since"], ASKED_AT);
}

#[test]
fn two_of_six_reviewed() {
    let reviews = vec![
        review("ann", "abc1234"),
        review("bo", "abc1234"),
        review("cy", "01d1234"),
        review("ci[bot]", "abc1234"),
    ];
    let item = waiting(&SIX[2..], six_events(), reviews);
    assert_eq!(
        item["say"],
        "waits for approval · 6 asked since Dec 3 10:11 · 2 reviewed"
    );
}

#[test]
fn nobody_asked_says_so() {
    let item = waiting(&[], Vec::new(), Vec::new());
    assert_eq!(item["say"], "nobody asked yet");
}

#[test]
fn nobody_asked_keeps_the_running_checks() {
    let item = approval_of(Picture {
        checks: Checks {
            pending: 1,
            ..Checks::default()
        },
        ..open()
    });
    assert_eq!(item["say"], "waits for checks · nobody asked yet");
}

#[test]
fn asked_by_hand_reads_timeline() {
    let item = waiting(&["ann"], vec![asked("ann", ASKED_AT)], Vec::new());
    assert_eq!(
        item["say"],
        "waits for approval · 1 asked since Dec 3 10:11 · nobody has reviewed yet"
    );
}

#[test]
fn prior_review_on_older_head_says_nobody_has_reviewed_this_push_yet() {
    let item = waiting(
        &["ann"],
        vec![asked("ann", ASKED_AT)],
        vec![review("ann", "01d1234")],
    );
    assert_eq!(
        item["say"],
        "waits for approval · 1 asked since Dec 3 10:11 · nobody has reviewed this push yet"
    );

    let mut mine = review("bo", "01d1234");
    mine.mine = true;
    let ignored = waiting(
        &["ann"],
        vec![asked("ann", ASKED_AT)],
        vec![review("ci[bot]", "01d1234"), review("me", "01d1234"), mine],
    );
    assert_eq!(
        ignored["say"],
        "waits for approval · 1 asked since Dec 3 10:11 · nobody has reviewed yet"
    );
}

fn draft(app_draft: bool) -> Picture {
    Picture {
        flags: prw_pr::picture::PrFlags {
            draft: true,
            ..Default::default()
        },
        drafter: if app_draft {
            prw_pr::picture::Drafter::App
        } else {
            prw_pr::picture::Drafter::You
        },
        ..Picture::default()
    }
}

#[test]
fn a_marked_draft_at_work_has_no_draft_point() {
    let card = card(Pr::WaitsForApproval, "", draft(true));
    assert_eq!(points(&card, 4), Vec::<Value>::new());
}

#[test]
fn a_marked_draft_in_your_call_keeps_the_mark_ready_press() {
    let card = card(Pr::YourCall, "", draft(true));
    let found = points(&card, 4);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0]["say"], "It is a draft · you");
    assert_eq!(found[0]["act"], "Mark it ready on GitHub");
}

#[test]
fn a_draft_you_opened_keeps_the_mark_ready_press_at_work() {
    let card = card(Pr::Draft, "", draft(false));
    assert_eq!(points(&card, 4).len(), 1);
}

const OLD_URL: &str = "https://github.example/c-old";
const NEW_URL: &str = "https://github.example/c-new";

fn thread(by: &str, url: &str, closed: bool) -> Thread {
    Thread {
        id: url.into(),
        by: by.into(),
        url: url.into(),
        closed,
        ..Thread::default()
    }
}

fn two_threads() -> Picture {
    Picture {
        threads: vec![
            thread("lena", OLD_URL, true),
            thread("lena", NEW_URL, false),
        ],
        teammate_comments: 1,
        ..Picture::default()
    }
}

fn call_of(why: &str, pic: Picture) -> Value {
    let card = card(Pr::YourCall, why, pic);
    let call = points(&card, 7);
    assert_eq!(call.len(), 1, "{call:?}");
    call[0].clone()
}

fn written(job: &str, outcome: &str) -> String {
    format!("{job}-orders#167-3 done: {outcome}")
}

fn rows() -> Vec<(String, &'static str)> {
    vec![
        (
            format!("{FIX_STOPPED} 3 times: the start was refused"),
            "The fix session did not start 3 times: the start was refused",
        ),
        (
            WAITS_FOR_CALL.to_string(),
            "The open work waits for your call",
        ),
        (
            format!("remote: protected branch update refused{READ_FOUND}1 comment open"),
            "Remote: protected branch update refused",
        ),
        (
            format!("{REREAD_WHY}no fix session lives{READ_FOUND}1 comment open"),
            "Read again at its limit: no fix session lives",
        ),
        (
            "the watch looked at it 4 times".to_string(),
            "The watch looked at it 4 times",
        ),
        (
            "the session needs a choice from you".to_string(),
            "The session needs a choice from you",
        ),
        ("waits for the network".to_string(), "Waits for the network"),
        (
            "its session ended and the change you asked for is not staged".to_string(),
            "Its session ended and the change you asked for is not staged",
        ),
        (
            written("fix", "your_call"),
            "The fix session handed it to you: your_call",
        ),
    ]
}

#[test]
fn a_your_call_card_says_why_it_waits_and_links_the_open_comment() {
    for (why, said) in rows() {
        let call = call_of(&why, two_threads());
        assert_eq!(call["say"], said, "{why}");
        assert_eq!(call["link"]["url"], NEW_URL, "{why}");
        let text = call["link"]["text"].as_str().unwrap();
        assert!(!text.contains("more"), "{why}: {text}");
        let card = card(Pr::YourCall, &why, two_threads());
        let comments = points(&card, 2);
        assert_eq!(comments[0]["n"], 1, "{why}: {comments:?}");
    }
}

#[test]
fn a_your_call_card_without_comments_still_says_why() {
    for (why, said) in rows() {
        let call = call_of(&why, Picture::default());
        assert_eq!(call["say"], said, "{why}");
    }
    let bare = call_of("", Picture::default());
    assert_eq!(bare["say"], "Waits for your call · you");
}

#[test]
fn ended_fix_sessions_keep_their_count_and_no_comment_count() {
    let mut card = card(Pr::YourCall, &format!("2 {ENDED_FIXES}"), two_threads());
    card.fix_starts = Some(2);
    let call = points(&card, 7);
    assert_eq!(call[0]["say"], "2 fix sessions ended", "{call:?}");
}

#[test]
fn a_call_made_by_a_session_or_leftover_files_keeps_its_own_text() {
    let leftovers = format!("{REBASE_STOPPED}: {UNSAVED}: /work/orders-167. {LEFTOVERS_ACT}");
    let call = call_of(&leftovers, two_threads());
    assert_eq!(call["say"], "Leftover files block the rebase");
    let check = call_of(&written("check", "your_call"), two_threads());
    assert_eq!(
        check["say"],
        "The check session handed it to you: your_call"
    );
}

struct StagedRow {
    card: Card,
    pr_watch_pushes: bool,
}

impl StagedRow {
    fn new(global: bool, own: bool) -> StagedRow {
        let mut seeded = Seeded::watching(
            &format!("prw-cards-pushwho-{global}-{own}"),
            &json!({
                "auto_push": {"on": global},
                "repos": [{"name": "orders", "repo": "acme/orders"}]
            }),
        );
        let now = Seeded::now();
        let key = "orders#167";
        let pic = Picture {
            key: key.into(),
            mine: true,
            head: "abc1234".parse().ok(),
            ..Picture::default()
        };
        prw_pr::engine::PrivateHead::set(&seeded.conn, key, "abc1234").unwrap();
        seeded
            .keep()
            .put_staged(
                key,
                &prw_store::keep::Staged {
                    folder: "folder".into(),
                    head: None,
                    read: None,
                },
                now,
            )
            .unwrap();
        seeded.keep().put_switch(key, "auto_push", own).unwrap();
        seeded.entered(
            &pic,
            now,
            &[
                (Pr::InReview, prw_core::table::Who::You),
                (Pr::Fixing, prw_core::table::Who::App),
                (Pr::Staged, prw_core::table::Who::ANY_SESSION),
            ],
        );
        let settings = prw_core::config::Settings::of(&seeded.state_dir);
        let seen =
            prw_pr::look::Look::new(&seeded.conn, &seeded.reg, &seeded.state_dir, &settings, now)
                .picture(key)
                .unwrap();
        let pr_watch_pushes = Pr::Staged.answer(prw_pr::fact::Fact::first(&seen)).moves();
        let card = Card::all_in(&seeded.conn, &seeded.reg, &seeded.state_dir)
            .unwrap()
            .into_iter()
            .next()
            .unwrap();
        StagedRow {
            card,
            pr_watch_pushes,
        }
    }

    fn check(global: bool, own: bool) {
        let row = StagedRow::new(global, own);
        let found = points(&row.card, 1);
        let local: Vec<_> = found.iter().filter(|p| p["kind"] == "local").collect();
        assert_eq!(local.len(), 1, "{found:?}");
        let head = row.card.pic.head_str().to_string();
        let line = row
            .card
            .push
            .line(Pr::Staged, &head, row.card.pic.staged.hold_push);
        if row.pr_watch_pushes {
            assert_eq!(local[0]["owner"], "PR Watch", "{local:?}");
            assert!(local[0]["act"].is_null(), "{local:?}");
            assert!(line["holding"].is_null(), "{line}");
        } else {
            assert_eq!(local[0]["owner"], "you", "{local:?}");
            assert_eq!(local[0]["act"], "Push", "{local:?}");
            assert_eq!(local[0]["again"]["do"], "pr-push", "{local:?}");
            assert_eq!(line["holding"], true, "{line}");
            assert!(
                line["says"].as_str().unwrap().contains("Auto-push is off"),
                "{line}"
            );
        }
        assert_eq!(row.card.pic.staged.hold_push, !row.pr_watch_pushes);
    }
}

#[test]
fn staged_fixes_with_both_switches_off_are_pushed_by_you() {
    StagedRow::check(false, false);
}

#[test]
fn staged_fixes_with_only_the_pr_switch_on_are_pushed_by_you() {
    StagedRow::check(false, true);
}

#[test]
fn staged_fixes_with_only_the_global_switch_on_are_pushed_by_you() {
    StagedRow::check(true, false);
}

#[test]
fn staged_fixes_with_both_switches_on_are_pushed_by_pr_watch() {
    StagedRow::check(true, true);
}

fn approved_at_head() -> Picture {
    let head = "abc1234";
    Picture {
        mine: true,
        author: "me".into(),
        head: head.parse().ok(),
        private_head: head.parse().ok(),
        reviews: vec![Review {
            state: "APPROVED".into(),
            by_a_person: true,
            ..review("lena", head)
        }],
        merge_facts: MergeFacts {
            review_decision: "APPROVED".into(),
            ..MergeFacts::default()
        },
        ..Picture::default()
    }
}

fn merge_misses(missing: Vec<Missing>, pic: Picture) -> Card {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let mut card = card(Pr::WaitsForApproval, "", pic);
    card.missing = missing;
    card
}

fn blocked() -> Vec<Missing> {
    vec![Missing::Blocked(vec!["build".into()])]
}

const BLOCKED_SAYS: &str = "GitHub blocks the merge: build never ran on this PR";

#[test]
fn an_approved_pr_whose_merge_misses_nothing_is_ready() {
    let ready = Ready::new(&merge_misses(Vec::new(), approved_at_head())).json();
    assert_eq!(ready["line"]["state"], "ready", "{ready:#}");
    assert_eq!(ready["ready"], true);
}

#[test]
fn an_approved_pr_github_blocks_is_not_ready_and_says_why() {
    let ready = Ready::new(&merge_misses(blocked(), approved_at_head())).json();
    let row = json!([{"point": 6, "kind": "merge", "say": BLOCKED_SAYS, "owner": "GitHub"}]);
    assert_eq!(ready["line"]["state"], "not");
    assert_eq!(ready["line"]["left"], 1);
    assert_eq!(ready["line"]["items"], row);
    assert_eq!(ready["missing"], row);
    assert_eq!(ready["ready"], false);
}

#[test]
fn what_the_merge_still_waits_for_names_who_moves_it() {
    let rows = [
        (
            Missing::Compare,
            "Waits for a compare with main",
            "PR Watch",
            6,
        ),
        (Missing::Main, "Waits for the next check", "PR Watch", 6),
        (Missing::Behind, "Waits: behind main", "PR Watch", 6),
        (
            Missing::FirstCheck(0),
            "Waits for checks until 00:00",
            "GitHub",
            6,
        ),
        (
            Missing::Base("release".into()),
            "Not merged: its base is release",
            "you",
            4,
        ),
        (
            Missing::Held("held: your go".into()),
            "Held: your go",
            "you",
            4,
        ),
        (
            Missing::Findings(1),
            "Waits for 1 open finding",
            "the review",
            1,
        ),
        (
            Missing::ChangeAsked,
            "Waits for a change you asked for",
            "API-12",
            9,
        ),
        (Missing::Draft, "Waits: it is a draft", "PR Watch", 6),
    ];
    for (missing, say, owner, number) in rows {
        let mut card = merge_misses(vec![missing], approved_at_head());
        card.owner = "API-12".into();
        let line = Ready::new(&card).json()["line"].clone();
        assert_eq!(line["state"], "not", "{line:#}");
        assert_eq!(
            line["items"],
            json!([{"point": number, "kind": "merge", "say": say, "owner": owner}])
        );
    }
}

#[test]
fn a_merge_github_has_not_worked_out_yet_leaves_the_line_ready() {
    let unsure = merge_misses(vec![Missing::Mergeable], approved_at_head());
    assert_eq!(Ready::new(&unsure).json()["line"]["state"], "ready");

    let mut missing = vec![Missing::Mergeable];
    missing.extend(blocked());
    let line = Ready::new(&merge_misses(missing, approved_at_head())).json()["line"].clone();
    assert_eq!(line["items"][0]["say"], BLOCKED_SAYS);
}

#[test]
fn a_blocked_pr_without_an_approval_waits_only_for_the_approval() {
    let pic = Picture {
        reviews: Vec::new(),
        ..approved_at_head()
    };
    let line = Ready::new(&merge_misses(blocked(), pic)).json()["line"].clone();
    assert_eq!(line["state"], "review");
    assert_eq!(line["left"], 1);
    assert_eq!(line["items"][0]["kind"], "approval");
}

#[test]
fn a_blocked_pr_with_an_open_finding_shows_only_the_finding() {
    let pic = Picture {
        findings: 1,
        ..approved_at_head()
    };
    let line = Ready::new(&merge_misses(blocked(), pic)).json()["line"].clone();
    assert_eq!(line["left"], 1);
    assert_eq!(line["items"].as_array().unwrap().len(), 1);
    assert_eq!(line["items"][0]["kind"], "findings");
}

#[test]
fn a_blocked_merge_is_one_merge_row_that_is_not_yours() {
    let card = merge_misses(blocked(), approved_at_head());
    let pr = crate::owncard::OwnCard {
        repo: "orders".into(),
        number: prw_types::PrNumber::new(167),
        ready: Some(Ready::new(&card).build()),
        ..crate::owncard::OwnCard::default()
    };
    let fold = MineFold::of(&pr, &crate::pageheader::PageHeader::default(), 0).unwrap();
    assert_eq!(fold.rows.len(), 1, "{fold:#?}");
    assert_eq!(fold.rows[0].kind, "merge");
    assert_eq!(fold.rows[0].title, BLOCKED_SAYS);
    assert_eq!(fold.rows[0].owner.name, "GitHub");
    assert_eq!(
        fold.green,
        "Review, comments, criteria, waits, questions, your call: clear"
    );
    for missing in [blocked(), vec![Missing::Compare]] {
        let card = merge_misses(missing, approved_at_head());
        let pr = crate::owncard::OwnCard {
            ready: Some(Ready::new(&card).build()),
            ..crate::owncard::OwnCard::default()
        };
        assert!(!Entry(&pr).yours(&[]), "{pr:#?}");
    }
}

#[test]
fn a_conflict_solved_by_a_session_names_the_session_in_the_line_and_points() {
    let card = card(Pr::ConflictsWithMain, "", behind(true));
    let built = Ready::new(&card)
        .with_solver(Some("conflict-orders#167-1"))
        .build();
    let in_missing = built
        .missing
        .iter()
        .find(|point| point.kind == super::ReadyKind::Conflict)
        .unwrap();
    let in_line = built
        .line
        .items
        .iter()
        .find(|point| point.kind == super::ReadyKind::Conflict)
        .unwrap();
    assert_eq!(in_missing.owner.as_str(), "conflict-orders#167-1");
    assert_eq!(
        in_missing.say,
        "Conflicts with main · conflict-orders#167-1"
    );
    assert_eq!(in_line, in_missing);
}

#[test]
fn an_unreviewed_head_blames_the_review_only_when_private_review_starts_by_itself() {
    let pic = open();
    let off = card(Pr::WaitsForApproval, "", pic.clone());
    assert_eq!(points(&off, 1), Vec::<Value>::new());
    assert!(off.nothing_left());

    let mut on = card(Pr::InReview, "", pic);
    on.review.by_itself = true;
    let found = points(&on, 1);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0]["kind"], "unreviewed");
    assert_eq!(found[0]["say"], "No private review of this head");
    assert_eq!(found[0]["owner"], "the review");
    assert!(!on.nothing_left());
}
