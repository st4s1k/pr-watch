use prw_answers::cardrun::{RunLock, RunProgress};
use prw_answers::mineparts::AutoReviewLine;
use prw_answers::queue::QueueTone;
use prw_answers::reviewnote::{BackgroundNote, QueuedNote};
use prw_types::{clock, PrNumber};
use serde_json::{json, Value};

use super::{Moved, ReviewQueue};
use crate::owncard::OwnCard;
use crate::pageheader::PageHeader;
use crate::teammate::{RepoState, TeammateCard};

const STARTED: &str = "2026-11-23T11:15:00Z";

struct World {
    header: PageHeader,
    repos: Vec<RepoState>,
    my_prs: Vec<OwnCard>,
}

fn now() -> i64 {
    clock::parse("2026-11-23T12:00:00Z").unwrap()
}

fn answer() -> World {
    let mut header = PageHeader::calm();
    header.background.at_once.prs = 2;
    header.background.at_once.mine = 1;
    header.auto_review.hours.from = "09:00".into();
    World {
        header,
        repos: vec![RepoState {
            repo: "web".into(),
            ..RepoState::default()
        }],
        my_prs: Vec::new(),
    }
}

fn waiting(number: u32, queued: &Value) -> Value {
    json!({"repo": "web", "number": number, "lines": 120, "reason": "a new push", "queued": queued})
}

fn running(number: u32) -> Value {
    json!({
        "repo": "web", "number": number, "background": {"phase": "reviewing", "startedAt": STARTED, "begunAt": STARTED},
        "lock": {"step": 3, "of": 6},
    })
}

fn teammate_from_json(value: &Value) -> TeammateCard {
    let mut card = TeammateCard {
        repo: value["repo"].as_str().unwrap_or_default().to_string(),
        number: PrNumber::new(value["number"].as_u64().unwrap_or(0)),
        title: value["title"].as_str().unwrap_or_default().to_string(),
        lines: u32::try_from(value["lines"].as_u64().unwrap_or(0)).unwrap_or(u32::MAX),
        reason: value["reason"].as_str().unwrap_or_default().to_string(),
        auto_review: value["autoReview"].is_object().then(|| AutoReviewLine {
            on: value["autoReview"]["on"] == true,
            words: String::new(),
        }),
        ..TeammateCard::default()
    };
    if !value["queued"].is_null() {
        card.note.queued = serde_json::from_value::<QueuedNote>(value["queued"].clone()).ok();
    }
    if !value["background"].is_null() {
        card.note.background =
            serde_json::from_value::<BackgroundNote>(value["background"].clone()).ok();
        if !value["background"]["progress"].is_null() {
            card.run.progress = Some(RunProgress {
                step: usize::try_from(
                    value["background"]["progress"]["step"]
                        .as_u64()
                        .unwrap_or(0),
                )
                .unwrap_or(0),
                of: usize::try_from(value["background"]["progress"]["of"].as_u64().unwrap_or(0))
                    .unwrap_or(0),
                ..RunProgress::default()
            });
        }
    }
    if !value["lock"].is_null() {
        card.run.lock = Some(RunLock {
            step: usize::try_from(value["lock"]["step"].as_u64().unwrap_or(0)).unwrap_or(0),
            of: usize::try_from(value["lock"]["of"].as_u64().unwrap_or(0)).unwrap_or(0),
            ..RunLock::default()
        });
    }
    card
}

fn with_theirs(world: &mut World, prs: &[Value]) {
    world.repos[0].prs = prs.iter().map(teammate_from_json).collect();
}

fn own_from_json(value: &Value) -> OwnCard {
    let mut card = OwnCard {
        repo: value["repo"].as_str().unwrap_or_default().to_string(),
        number: PrNumber::new(value["number"].as_u64().unwrap_or(0)),
        title: value["title"].as_str().unwrap_or_default().to_string(),
        auto_review: value["autoReview"].is_object().then(|| AutoReviewLine {
            on: value["autoReview"]["on"] == true,
            words: String::new(),
        }),
        ..OwnCard::default()
    };
    if !value["queued"].is_null() {
        card.note.queued = serde_json::from_value::<QueuedNote>(value["queued"].clone()).ok();
    }
    if !value["background"].is_null() {
        card.note.background =
            serde_json::from_value::<BackgroundNote>(value["background"].clone()).ok();
        if !value["background"]["progress"].is_null() {
            card.run.progress = Some(RunProgress {
                step: usize::try_from(
                    value["background"]["progress"]["step"]
                        .as_u64()
                        .unwrap_or(0),
                )
                .unwrap_or(0),
                of: usize::try_from(value["background"]["progress"]["of"].as_u64().unwrap_or(0))
                    .unwrap_or(0),
                ..RunProgress::default()
            });
        }
    }
    card
}

fn with_mine(world: &mut World, prs: &[Value]) {
    world.my_prs = prs.iter().map(own_from_json).collect();
}

fn mine_waiting(number: u32, queued: &Value) -> Value {
    json!({"repo": "api", "number": number, "queued": queued})
}

fn queues(world: &World) -> Value {
    serde_json::to_value(ReviewQueue::window_for(
        &world.header,
        &world.repos,
        &world.my_prs,
        now(),
        true,
    ))
    .unwrap()
}

fn queue(world: &World, name: &str) -> Value {
    let all = queues(world);
    all["queues"]
        .as_array()
        .unwrap()
        .iter()
        .find(|queue| queue["name"] == name)
        .unwrap()
        .clone()
}

fn rows(queue: &Value) -> Vec<Value> {
    queue["rows"].as_array().unwrap().clone()
}

fn keys(queue: &Value) -> Vec<String> {
    rows(queue)
        .iter()
        .map(|row| row["key"].as_str().unwrap().to_string())
        .collect()
}

fn row_of(world: &World, name: &str, at: usize) -> Value {
    rows(&queue(world, name))[at].clone()
}

fn why(row: &Value) -> &str {
    row["why"].as_str().unwrap()
}

fn presses(row: &Value) -> Vec<&str> {
    row["presses"]
        .as_array()
        .unwrap()
        .iter()
        .map(|press| press["words"].as_str().unwrap())
        .collect()
}

fn stamp(secs: i64) -> String {
    clock::stamp(secs)
}

#[test]
fn the_two_queues_stand_in_order_each_with_its_running_rows_before_its_queued_ones() {
    let mut status = answer();
    with_theirs(
        &mut status,
        &[
            waiting(78, &json!({"place": 1})),
            waiting(79, &json!({"place": 2})),
            running(77),
        ],
    );
    with_mine(&mut status, &[mine_waiting(5, &json!({"place": 1}))]);
    let all = queues(&status);
    let names: Vec<&str> = all["queues"]
        .as_array()
        .unwrap()
        .iter()
        .map(|queue| queue["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["prs", "mine"]);
    let (theirs, mine) = (queue(&status, "prs"), queue(&status, "mine"));
    assert_eq!(keys(&theirs), ["web#77", "web#78", "web#79"]);
    let marks: Vec<String> = rows(&theirs)
        .iter()
        .map(|row| row["mark"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(marks, ["running", "place", "place"]);
    assert_eq!(keys(&mine), ["api#5"]);
    assert_eq!(theirs["title"], "PR reviews");
    assert_eq!(mine["title"], "My PRs");
}

#[test]
fn a_row_says_its_pr_and_how_many_lines_it_changes() {
    let mut status = answer();
    with_theirs(&mut status, &[waiting(78, &json!({"place": 1}))]);
    let row = row_of(&status, "prs", 0);
    assert_eq!(row["what"], "web #78 · 120 lines");
    assert_eq!(
        (row["repo"].as_str(), row["number"].as_i64()),
        (Some("web"), Some(78))
    );
}

#[test]
fn a_paused_review_is_amber_with_its_why_and_resume_and_stop() {
    let mut status = answer();
    let mut one = running(77);
    one["background"]["paused"] = json!(stamp(now() - 600));
    with_theirs(&mut status, &[one]);
    let row = row_of(&status, "prs", 0);
    let at = clock::when(now() - 600, now());
    assert_eq!(
        (row["mark"].as_str(), row["tone"].as_str(), why(&row)),
        (
            Some("paused"),
            Some("amber"),
            format!("paused at {at} · goes on next, in its own session").as_str()
        )
    );
    assert_eq!(presses(&row), ["Resume", "Stop"]);
}

#[test]
fn a_paused_review_you_sent_to_the_front_goes_on_first() {
    let mut status = answer();
    let mut one = running(77);
    one["background"]["paused"] = json!(stamp(now() - 600));
    one["background"]["resume"] = json!(true);
    with_theirs(&mut status, &[one]);
    assert!(why(&row_of(&status, "prs", 0)).contains("goes on first"));
}

#[test]
fn a_running_review_says_its_step_and_since_when_and_has_pause_and_stop() {
    let mut status = answer();
    with_theirs(&mut status, &[running(77)]);
    let row = row_of(&status, "prs", 0);
    let since = clock::local_time(clock::parse(STARTED).unwrap());
    assert_eq!(
        why(&row),
        format!("Reviewing now · step 3 of 6 · since {since}")
    );
    assert_eq!(row["tone"], "muted");
    assert_eq!(presses(&row), ["Pause", "Stop"]);
}

#[test]
fn a_review_that_has_not_begun_says_starting() {
    let mut status = answer();
    let mut one = running(77);
    one["lock"] = Value::Null;
    one["background"]["begunAt"] = Value::Null;
    with_theirs(&mut status, &[one]);
    let since = clock::local_time(clock::parse(STARTED).unwrap());
    assert_eq!(
        why(&row_of(&status, "prs", 0)),
        format!("Reviewing now · starting · since {since}")
    );
}

#[test]
fn a_review_of_yours_reads_the_progress_of_its_background_and_says_private() {
    let mut status = answer();
    with_mine(
        &mut status,
        &[json!({
            "repo": "api", "number": 9,
            "background": {"phase": "reviewing", "startedAt": STARTED, "begunAt": STARTED, "progress": {"step": 2, "of": 6}},
        })],
    );
    let row = row_of(&status, "mine", 0);
    let since = clock::local_time(clock::parse(STARTED).unwrap());
    assert_eq!(
        why(&row),
        format!("Reviewing now · step 2 of 6 · since {since} · private")
    );
    assert_eq!(row["mine"], true);
}

#[test]
fn a_short_pass_says_what_it_does_and_is_never_paused_or_stopped_as_a_review() {
    let mut status = answer();
    let mut one = running(77);
    one["background"]["checks"] = json!(true);
    with_theirs(
        &mut status,
        &[one, waiting(78, &json!({"place": 1, "conflict": true}))],
    );
    let (run, queued) = (row_of(&status, "prs", 0), row_of(&status, "prs", 1));
    assert!(why(&run).starts_with("Investigating its failing checks"));
    assert_eq!(presses(&run), Vec::<&str>::new());
    assert!(why(&queued).starts_with("conflict with main: suggestions"));
}

#[test]
fn a_queued_row_says_review_now_after_a_press() {
    let mut status = answer();
    with_theirs(
        &mut status,
        &[waiting(78, &json!({"place": 1, "asked": true}))],
    );
    assert_eq!(why(&row_of(&status, "prs", 0)), "Review now");
}

#[test]
fn a_queued_row_that_waited_long_says_how_long_and_that_it_goes_first() {
    let mut status = answer();
    let since = stamp(now() - 300);
    with_theirs(
        &mut status,
        &[waiting(78, &json!({"place": 1, "waitingSince": since}))],
    );
    assert_eq!(
        why(&row_of(&status, "prs", 0)),
        format!("waited {}, goes first", clock::span(300))
    );
}

#[test]
fn a_retry_says_it_was_stopped_at_its_time_limit() {
    let mut status = answer();
    with_theirs(
        &mut status,
        &[waiting(78, &json!({"place": 1, "retried": true}))],
    );
    assert_eq!(
        why(&row_of(&status, "prs", 0)),
        "once more (stopped at its time limit)"
    );
}

#[test]
fn a_row_that_waits_for_quiet_names_its_author_or_your_pushes_and_the_time() {
    let mut status = answer();
    let until = stamp(now() + 600);
    let at = clock::when(now() + 600, now());
    with_theirs(
        &mut status,
        &[
            waiting(78, &json!({"quietUntil": until})),
            waiting(79, &json!({"quietUntil": until, "pushes": true})),
        ],
    );
    assert_eq!(
        why(&row_of(&status, "prs", 0)),
        format!("waits for its author until {at}")
    );
    assert_eq!(
        why(&row_of(&status, "prs", 1)),
        format!("waits until you stop pushing, until {at}")
    );
}

#[test]
fn a_row_held_by_the_review_hours_says_when_they_start() {
    let mut status = answer();
    with_theirs(&mut status, &[waiting(78, &json!({"why": "hours"}))]);
    assert_eq!(why(&row_of(&status, "prs", 0)), "starts at 09:00");
}

#[test]
fn a_row_held_by_a_limit_says_so() {
    let mut status = answer();
    let until = stamp(now() + 3600);
    let at = clock::when(now() + 3600, now());
    with_theirs(&mut status, &[waiting(78, &json!({"planUntil": until}))]);
    assert_eq!(
        why(&row_of(&status, "prs", 0)),
        format!("waits: your plan's limit · goes on about {at}")
    );
}

#[test]
fn a_row_with_nothing_to_wait_for_says_its_reason_or_a_new_push() {
    let mut status = answer();
    let mut bare = waiting(79, &json!({"place": 2}));
    bare["reason"] = Value::Null;
    with_theirs(&mut status, &[waiting(78, &json!({"place": 1})), bare]);
    assert_eq!(why(&row_of(&status, "prs", 0)), "a new push");
    assert_eq!(why(&row_of(&status, "prs", 1)), "new push");
}

#[test]
fn a_row_of_your_own_pr_says_private() {
    let mut status = answer();
    with_mine(&mut status, &[mine_waiting(5, &json!({"place": 1}))]);
    assert_eq!(why(&row_of(&status, "mine", 0)), "new push · private");
}

#[test]
fn your_own_order_stands_and_a_row_with_no_place_of_the_server_shows_a_dash() {
    let mut status = answer();
    with_theirs(
        &mut status,
        &[
            waiting(78, &json!({"place": 1, "order": 1, "placed": true})),
            waiting(
                79,
                &json!({"order": 0, "placed": true, "quietUntil": stamp(now() + 60)}),
            ),
        ],
    );
    let theirs = queue(&status, "prs");
    assert_eq!(keys(&theirs), ["web#79", "web#78"]);
    let places: Vec<String> = rows(&theirs)
        .iter()
        .map(|row| row["place"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(places, ["–", "1"]);
}

#[test]
fn with_no_order_of_yours_a_row_has_the_server_place_else_the_next_number() {
    let mut status = answer();
    with_theirs(
        &mut status,
        &[
            waiting(78, &json!({"place": 2})),
            waiting(79, &json!({"place": 1})),
            waiting(80, &json!({"why": "hours"})),
        ],
    );
    let theirs = queue(&status, "prs");
    assert_eq!(keys(&theirs), ["web#79", "web#78", "web#80"]);
    let places: Vec<String> = rows(&theirs)
        .iter()
        .map(|row| row["place"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(places, ["1", "2", "3"]);
}

#[test]
fn a_pass_with_no_card_is_a_stub_with_no_presses_and_nothing_to_open() {
    let mut status = answer();
    status.header.background.running = vec!["web#90".into(), "api#91".into()];
    status.header.background.runs.mine = vec!["api#91".into()];
    let theirs = row_of(&status, "prs", 0);
    assert_eq!(
        (
            theirs["key"].as_str(),
            theirs["stub"].as_bool(),
            theirs["mark"].as_str()
        ),
        (Some("web#90"), Some(true), Some("running"))
    );
    assert_eq!(presses(&theirs), Vec::<&str>::new());
    assert!(theirs["opens"].is_null());
    let mine = row_of(&status, "mine", 0);
    assert_eq!(mine["key"], "api#91");
    assert_eq!(mine["mine"], true);
}

#[test]
fn a_click_on_a_row_opens_its_card_where_it_lives() {
    let mut status = answer();
    with_theirs(&mut status, &[waiting(78, &json!({"place": 1}))]);
    with_mine(&mut status, &[mine_waiting(5, &json!({"place": 1}))]);
    assert_eq!(row_of(&status, "prs", 0)["opens"], "reviews");
    assert_eq!(row_of(&status, "mine", 0)["opens"], "mine");
}

#[test]
fn a_pr_that_runs_and_waits_again_is_one_row_with_a_next_line() {
    let mut status = answer();
    let mut one = running(77);
    one["queued"] = json!({"place": 1});
    with_theirs(&mut status, &[one, waiting(78, &json!({"place": 2}))]);
    let theirs = queue(&status, "prs");
    assert_eq!(keys(&theirs), ["web#77", "web#78"]);
    let first = rows(&theirs)[0].clone();
    assert_eq!(
        first["next"],
        json!(["Next: review again, after this pass"])
    );
    assert_eq!(first["mark"], "running");
    assert_eq!(rows(&theirs)[1]["next"], json!([]));
}

#[test]
fn a_pass_that_started_after_its_card_was_read_is_a_row_that_runs_and_opens() {
    let mut status = answer();
    status.header.background.running = vec!["web#78".into()];
    with_theirs(&mut status, &[waiting(78, &json!({"place": 1}))]);
    let theirs = queue(&status, "prs");
    assert_eq!(keys(&theirs), ["web#78"]);
    let row = rows(&theirs)[0].clone();
    assert_eq!(
        (row["mark"].as_str(), row["stub"].as_bool()),
        (Some("running"), Some(false))
    );
    assert_eq!(row["opens"], "reviews");
}

#[test]
fn the_running_rows_stand_oldest_first_and_the_paused_ones_last() {
    let mut status = answer();
    let mut early = running(77);
    early["background"]["startedAt"] = json!("2026-11-23T10:00:00Z");
    let mut paused = running(75);
    paused["background"]["paused"] = json!(stamp(now() - 60));
    paused["background"]["startedAt"] = json!("2026-11-23T09:00:00Z");
    with_theirs(&mut status, &[paused, running(78), early]);
    assert_eq!(keys(&queue(&status, "prs")), ["web#77", "web#78", "web#75"]);
}

#[test]
fn a_queued_pass_a_limit_holds_carries_the_lines_to_carry_on_yourself() {
    let mut status = answer();
    let usage =
        json!({"limit": "week budget", "until": stamp(now() + 3600), "prompt": "Review web#78"});
    with_theirs(
        &mut status,
        &[waiting(78, &json!({"usageWait": usage})), running(77)],
    );
    let theirs = queue(&status, "prs");
    let (run, held) = (rows(&theirs)[0].clone(), rows(&theirs)[1].clone());
    assert!(run["held"].is_null());
    assert_eq!(held["held"]["key"], "web#78");
    assert_eq!(held["held"]["prompt"], "Review web#78");
}

#[test]
fn a_queue_says_its_workers_and_how_many_are_busy() {
    let mut status = answer();
    status.header.background.runs.prs = vec!["web#77".into()];
    with_theirs(&mut status, &[running(77)]);
    let theirs = queue(&status, "prs");
    assert_eq!(theirs["workers"]["words"], "workers · 1 busy");
    let tip = theirs["workers"]["tip"].as_str().unwrap();
    assert!(tip.starts_with("2 workers: 1 busy, 1 free."), "{tip}");
    assert!(tip.contains("reviews of other people's PRs"));
    let mine = queue(&status, "mine");
    assert_eq!(mine["workers"]["words"], "worker · 0 busy");
    assert!(mine["workers"]["tip"]
        .as_str()
        .unwrap()
        .contains("private reviews of your PRs"));
}

#[test]
fn a_queue_with_no_row_says_nothing_is_queued() {
    let status = answer();
    assert_eq!(queue(&status, "prs")["empty"], "Nothing queued");
    let mut busy = answer();
    with_theirs(&mut busy, &[waiting(78, &json!({"place": 1}))]);
    assert!(queue(&busy, "prs")["empty"].is_null());
}

#[test]
fn the_status_bar_words_say_running_then_queued_then_idle_in_the_tone_of_the_queue() {
    let mut status = answer();
    with_theirs(
        &mut status,
        &[running(77), waiting(78, &json!({"place": 1}))],
    );
    with_mine(
        &mut status,
        &[
            mine_waiting(5, &json!({"place": 1})),
            mine_waiting(6, &json!({"place": 2})),
        ],
    );
    let (theirs, mine) = (queue(&status, "prs"), queue(&status, "mine"));
    assert_eq!(
        theirs["bar"],
        json!({"words": "PR reviews: 1 running, 2 workers", "tone": "blue"})
    );
    assert_eq!(
        mine["bar"],
        json!({"words": "My PRs: 2 queued, 1 worker", "tone": "muted"})
    );
    let idle = queue(&answer(), "mine");
    assert_eq!(
        idle["bar"],
        json!({"words": "My PRs: idle, 1 worker", "tone": "muted"})
    );
}

#[test]
fn a_paused_review_is_not_counted_as_running_in_the_status_bar() {
    let mut status = answer();
    let mut one = running(77);
    one["background"]["paused"] = json!(stamp(now() - 60));
    with_theirs(&mut status, &[one]);
    let theirs = queue(&status, "prs");
    assert_eq!(theirs["bar"]["words"], "PR reviews: idle, 2 workers");
    assert_eq!(theirs["bar"]["tone"], "muted");
}

fn notes(world: &World) -> Vec<String> {
    queues(world)["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|note| note.as_str().unwrap().to_string())
        .collect()
}

#[test]
fn manual_says_check_now_starts_the_next_one() {
    let mut status = answer();
    status.header.watcher.manual = true;
    with_theirs(&mut status, &[waiting(78, &json!({"place": 1}))]);
    assert_eq!(notes(&status), ["Manual: Check now starts the next one"]);
}

#[test]
fn a_row_carries_the_pr_title_and_a_stub_carries_empty_title() {
    let mut status = answer();
    let mut pr = running(77);
    pr["title"] = json!("Keep the cart across sign-in");
    with_theirs(&mut status, &[pr]);
    status.header.background.running = vec!["web#88".into()];
    let rows = rows(&queue(&status, "prs"));
    let named = rows.iter().find(|r| r["key"] == "web#77").unwrap();
    let stub = rows.iter().find(|r| r["key"] == "web#88").unwrap();
    assert_eq!(named["title"], "Keep the cart across sign-in", "{named}");
    assert_eq!(stub["title"], "", "{stub}");
}

#[test]
fn a_daily_limit_says_how_many_passes_ran_today() {
    let mut status = answer();
    status.header.auto_review.max_per_day = Some(10);
    status.header.auto_review.today = 4;
    assert_eq!(notes(&status), ["4 of 10 passes today"]);
}

#[test]
fn nothing_to_say_gives_no_note_and_a_shut_down_watcher_says_so() {
    let mut status = answer();
    assert_eq!(notes(&status), Vec::<String>::new());
    status.header.watcher.off_since = Some(1);
    with_theirs(&mut status, &[waiting(78, &json!({"place": 1}))]);
    assert_eq!(
        notes(&status),
        ["The watcher is off: nothing starts until Power on"]
    );
}

#[test]
fn a_why_nothing_starts_is_said_only_while_a_row_stands() {
    let mut status = answer();
    status.header.background.active = false;
    status.header.background.why = Some("a rule in Settings leaves it off".into());
    assert_eq!(notes(&status), Vec::<String>::new());
    with_theirs(&mut status, &[waiting(78, &json!({"place": 1}))]);
    assert_eq!(
        notes(&status),
        ["Nothing starts by itself: a rule in Settings leaves it off"]
    );
}

#[test]
fn nothing_starts_is_not_said_while_a_pr_in_line_has_its_own_switch_on() {
    let mut status = answer();
    status.header.background.active = false;
    status.header.background.why = Some("automatic review is off".into());
    let mut own = mine_waiting(221, &json!({"place": 1}));
    own["autoReview"] = json!({"on": true});
    let mut other = waiting(78, &json!({"place": 1}));
    other["autoReview"] = json!({"on": false});
    with_theirs(&mut status, &[other]);
    assert_eq!(
        notes(&status),
        ["Nothing starts by itself: automatic review is off"]
    );
    with_mine(&mut status, &[own]);
    assert_eq!(notes(&status), Vec::<String>::new());
}

fn order_after(world: &World, key: &str, way: &str) -> Option<Moved> {
    ReviewQueue::moved(
        &world.header,
        &world.repos,
        &world.my_prs,
        now(),
        true,
        key,
        way,
    )
}

fn three_waiting() -> World {
    let mut status = answer();
    with_theirs(
        &mut status,
        &[
            waiting(78, &json!({"place": 1})),
            waiting(79, &json!({"place": 2})),
            waiting(80, &json!({"place": 3})),
            running(77),
        ],
    );
    with_mine(
        &mut status,
        &[
            mine_waiting(5, &json!({"place": 1})),
            mine_waiting(6, &json!({"place": 2})),
        ],
    );
    status
}

#[test]
fn a_waiting_row_says_which_ways_it_can_move() {
    let status = three_waiting();
    assert_eq!(
        row_of(&status, "prs", 1)["move"],
        json!({"up": false, "down": true})
    );
    assert_eq!(
        row_of(&status, "prs", 2)["move"],
        json!({"up": true, "down": true})
    );
    assert_eq!(
        row_of(&status, "prs", 3)["move"],
        json!({"up": true, "down": false})
    );
    assert_eq!(
        row_of(&status, "mine", 0)["move"],
        json!({"up": false, "down": true})
    );
}

#[test]
fn a_move_makes_the_order_of_the_list_as_it_is_now() {
    let status = three_waiting();
    let up = order_after(&status, "web#79", "up").unwrap();
    assert_eq!(up.order, ["web#79", "web#78", "web#80", "api#5", "api#6"]);
    assert_eq!(up.first.as_deref(), Some("web#79"));
    let down = order_after(&status, "web#79", "down").unwrap();
    assert_eq!(down.order, ["web#78", "web#80", "web#79", "api#5", "api#6"]);
    assert_eq!(down.first, None);
}

#[test]
fn a_move_after_a_card_left_the_list_moves_one_step_in_the_list_that_is_left() {
    let mut status = answer();
    with_theirs(
        &mut status,
        &[
            waiting(78, &json!({"place": 1})),
            waiting(80, &json!({"place": 2})),
            waiting(81, &json!({"place": 3})),
        ],
    );
    let moved = order_after(&status, "web#78", "down").unwrap();
    assert_eq!(moved.order, ["web#80", "web#78", "web#81"]);
}

#[test]
fn the_first_waiting_row_cannot_move_up_and_the_last_cannot_move_down() {
    let status = three_waiting();
    assert!(order_after(&status, "web#78", "up").is_none());
    assert_eq!(
        order_after(&status, "web#78", "down").unwrap().order[0],
        "web#79",
        "78 goes after 79"
    );
    assert!(order_after(&status, "web#80", "down").is_none());
    assert!(order_after(&status, "api#6", "down").is_none());
    assert_eq!(
        order_after(&status, "api#6", "up").unwrap().order,
        ["web#78", "web#79", "web#80", "api#6", "api#5"],
        "a move in My PRs leaves PR reviews as it is"
    );
}

#[test]
fn a_card_that_runs_or_is_not_queued_or_a_word_that_is_no_way_has_no_move() {
    let status = three_waiting();
    assert!(order_after(&status, "web#77", "down").is_none());
    assert!(order_after(&status, "web#999", "down").is_none());
    assert!(order_after(&status, "web#79", "sideways").is_none());
}

#[test]
fn a_row_that_runs_or_is_alone_has_no_move() {
    let status = three_waiting();
    assert_eq!(row_of(&status, "prs", 0)["move"], Value::Null);
    let mut alone = answer();
    with_theirs(&mut alone, &[waiting(78, &json!({"place": 1}))]);
    let row = row_of(&alone, "prs", 0);
    assert_eq!(row["move"], json!({"up": false, "down": false}));
}

#[test]
fn a_short_pass_waits_in_the_queue_but_has_no_place_to_move_to() {
    let mut status = answer();
    with_theirs(
        &mut status,
        &[
            waiting(78, &json!({"place": 1})),
            waiting(79, &json!({"place": 2, "conflict": true})),
            waiting(80, &json!({"place": 3})),
        ],
    );
    assert_eq!(row_of(&status, "prs", 1)["move"], Value::Null);
    assert_eq!(
        order_after(&status, "web#78", "down").unwrap().order,
        ["web#80", "web#78"],
        "78 goes after 80: the short pass is not in the order"
    );
}

fn queued_prs(count: u32) -> World {
    let mut status = answer();
    let prs: Vec<Value> = (0..count)
        .map(|at| waiting(100 + at, &json!({"place": at + 1})))
        .collect();
    with_theirs(&mut status, &prs);
    status
}

fn bytes_per_row(count: u32) -> usize {
    let status = queued_prs(count);
    let queue = queue(&status, "prs");
    assert_eq!(rows(&queue).len(), count as usize);
    serde_json::to_string(&queue["rows"]).unwrap().len() / count as usize
}

#[test]
fn a_row_weighs_the_same_however_many_cards_are_queued() {
    let small = bytes_per_row(60);
    let large = bytes_per_row(240);
    assert!(
        large <= small + 16,
        "{small} bytes a row at 60, {large} at 240"
    );
}

#[test]
fn your_own_order_is_said_so_that_it_can_be_given_up() {
    let mut status = three_waiting();
    assert_eq!(queues(&status)["placed"], false);
    status.repos[0].prs[0]
        .note
        .queued
        .as_mut()
        .unwrap()
        .flags
        .placed = true;
    assert_eq!(queues(&status)["placed"], true);
}

#[test]
fn a_queues_workers_say_their_number_and_how_far_it_goes_each_way() {
    let mut status = three_waiting();
    status.header.background.at_once_most = 8;
    let theirs = queue(&status, "prs");
    assert_eq!(theirs["workers"]["n"], 2);
    assert_eq!(theirs["workers"]["less"]["on"], true);
    assert_eq!(theirs["workers"]["less"]["tip"], "One worker less");
    assert_eq!(theirs["workers"]["more"]["on"], true);
    assert_eq!(
        theirs["workers"]["more"]["tip"],
        "One more worker: more usage at the same time, asks first"
    );
    let mine = queue(&status, "mine");
    assert_eq!(mine["workers"]["less"]["on"], false);
    assert_eq!(mine["workers"]["less"]["tip"], "1 at least");
    status.header.background.at_once.prs = 8;
    let full = queue(&status, "prs");
    assert_eq!(full["workers"]["more"]["on"], false);
    assert_eq!(full["workers"]["more"]["tip"], "8 at most");
}

#[test]
fn a_queued_row_held_by_a_session_names_it_instead_of_review_now() {
    let mut status = answer();
    let held =
        json!({"session": "orders-201-fix", "state": "waits_for_answer", "at": stamp(now() - 60)});
    with_theirs(
        &mut status,
        &[waiting(
            78,
            &json!({"place": 1, "asked": true, "blockedBy": held}),
        )],
    );
    let row = row_of(&status, "prs", 0);
    assert!(why(&row).contains("orders-201-fix"), "{row}");
    assert!(!why(&row).contains("Review now"), "{row}");
}

#[test]
fn every_queue_tone_a_review_queue_builds_is_a_variant() {
    let status = answer();
    let empty =
        ReviewQueue::window_for(&status.header, &status.repos, &status.my_prs, now(), false);
    assert_eq!(empty.queues[0].bar.tone, QueueTone::Muted);

    let mut paused = running(77);
    paused["background"]["paused"] = json!(stamp(now() - 60));
    let mut status = answer();
    with_theirs(&mut status, &[running(76), paused]);
    let built =
        ReviewQueue::window_for(&status.header, &status.repos, &status.my_prs, now(), false);
    assert_eq!(built.queues[0].bar.tone, QueueTone::Blue);
    assert_eq!(built.queues[0].rows[0].tone, QueueTone::Muted);
    assert_eq!(built.queues[0].rows[1].tone, QueueTone::Amber);

    for (word, expected) in [
        ("blue", QueueTone::Blue),
        ("amber", QueueTone::Amber),
        ("muted", QueueTone::Muted),
    ] {
        assert_eq!(serde_json::to_value(expected).unwrap(), json!(word));
        assert_eq!(
            serde_json::from_value::<QueueTone>(json!(word)).unwrap(),
            expected
        );
    }
}
