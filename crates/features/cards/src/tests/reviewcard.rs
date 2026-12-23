use prw_answers::cardrun::{DidEntry, ReviewedRun, RunLock, RunProgress, RunStepInfo};
use prw_answers::cardsessions::{ChainSession, PastSession, SessionProvider};
use prw_answers::mineparts::AutoReviewLine;
use prw_answers::reviewnote::{BackgroundNote, QueuedNote};
use prw_answers::reviews::CardTone;
use prw_pr::picture::StaleMain;
use prw_pr::pr::Pr;
use prw_types::clock;
use serde_json::{json, Value};

use super::{ReviewCard as CardBuilder, Runs};
use crate::pageheader::PageHeader;
use crate::section::Section;
use crate::tag::Tag;
use crate::teammate::{BehindMain, CiState, FailingCheck, ReviewDecision, TeammateCard};

struct ReviewCard;

impl ReviewCard {
    fn of(pr: &TeammateCard, header: &PageHeader, band: Section, runs: Runs, now: i64) -> Value {
        serde_json::to_value(CardBuilder::of(pr, header, &[], band, runs, now)).unwrap()
    }
}

const HEAD: &str = "abc1234def5678";
const IDLE: Runs = Runs {
    live: false,
    shown: false,
};
const RUNNING: Runs = Runs {
    live: true,
    shown: true,
};

fn now() -> i64 {
    clock::parse("2026-11-23T12:00:00Z").unwrap()
}

fn answer() -> PageHeader {
    let mut header = PageHeader::calm();
    header.auto_review.hours.from = "09:00".into();
    header
}

fn pr(turn: &str) -> TeammateCard {
    let (section, tag, needs) = match turn {
        "me" => (Section::ReviewRequested, None, false),
        "ready" => (Section::InReview, Some(Tag::ReadyToApprove), true),
        "reviewing" => (Section::InReview, Some(Tag::Reviewing), false),
        "queued" => (Section::InReview, Some(Tag::Queued), false),
        "draft" => (Section::Draft, None, false),
        "skipped" => (Section::NotReviewed, None, false),
        _ => (Section::InReview, Some(Tag::ChangesAsked), false),
    };
    TeammateCard {
        section,
        tag,
        needs_you: needs,
        can_move: matches!(section, Section::ReviewRequested | Section::InReview),
        head: HEAD.into(),
        level: "full".into(),
        base: String::new(),
        default_branch: String::new(),
        ..TeammateCard::calm()
    }
}

fn band_of(turn: &str) -> Section {
    match turn {
        "me" => Section::ReviewRequested,
        "draft" => Section::Draft,
        "approved" => Section::Approved,
        "not_reviewed" => Section::NotReviewed,
        _ => Section::InReview,
    }
}

fn card(pr: &TeammateCard, band: &str) -> Value {
    ReviewCard::of(pr, &answer(), band_of(band), IDLE, now())
}

fn check(name: &str, required: bool) -> FailingCheck {
    FailingCheck {
        name: name.into(),
        required,
        url: format!("https://github.com/acme/api/runs/{name}"),
        ..FailingCheck::default()
    }
}

fn failing(checks: Vec<FailingCheck>) -> TeammateCard {
    let mut one = pr("author");
    one.ci.state = CiState::Red;
    one.ci.failing = checks;
    one
}

fn column<'a>(items: &'a Value, key: &str) -> Vec<&'a str> {
    let items = items.as_array().unwrap();
    items
        .iter()
        .map(|item| item[key].as_str().unwrap_or(""))
        .collect()
}

#[test]
fn failing_checks_past_three_fold_under_more() {
    let one = failing(vec![
        check("test", true),
        check("lint", false),
        check("build", true),
        check("PR Size Labeler", false),
    ]);
    let shown = card(&one, "author");
    let pills = &shown["pills"];
    assert_eq!(
        column(pills, "words"),
        ["test", "lint", "build", "PR Size Labeler"]
    );
    assert_eq!(
        column(pills, "tone"),
        ["red", "amber", "red", "amber"],
        "red where GitHub requires the check, amber where it does not"
    );
    let folded: Vec<bool> = pills
        .as_array()
        .unwrap()
        .iter()
        .map(|pill| pill["folded"] == true)
        .collect();
    assert_eq!(folded, [false, false, false, true], "the fourth on folds");
    assert_eq!(pills[0]["url"], "https://github.com/acme/api/runs/test");
    assert_eq!(
        pills[0]["tip"],
        "test failed. GitHub requires it: it blocks the merge"
    );
    assert_eq!(
        pills[1]["tip"],
        "lint failed. Not required: it does not block the merge"
    );
    let more = &shown["more"];
    assert_eq!(more["words"], "+1 more");
    assert_eq!(more["less"], "Show less");
    assert_eq!(more["lessTip"], "Show the first 3 only");
    assert_eq!(more["tone"], "amber", "the rest holds no required check");
    assert_eq!(more["tip"], "PR Size Labeler (not required)");
}

#[test]
fn the_more_pill_is_red_when_a_folded_check_is_required() {
    let mut checks: Vec<FailingCheck> = ["a", "b", "c"].iter().map(|n| check(n, false)).collect();
    checks.push(check("deploy", true));
    checks.push(check("docs", false));
    let shown = card(&failing(checks), "author");
    assert_eq!(shown["more"]["words"], "+2 more");
    assert_eq!(shown["more"]["tone"], "red");
    assert_eq!(
        shown["more"]["tip"],
        "deploy (required), docs (not required)"
    );
}

#[test]
fn three_failing_checks_or_fewer_have_no_more_pill() {
    let shown = card(
        &failing(vec![check("test", true), check("lint", false)]),
        "author",
    );
    assert_eq!(shown["more"], Value::Null);
}

#[test]
fn the_pills_say_stale_main_conflicts_changes_and_base() {
    let mut one = pr("author");
    one.stale_main = Some(StaleMain {
        state: "red".into(),
        text: "main moved 4 commits".into(),
        at: String::new(),
    });
    one.review_decision = ReviewDecision::ChangesRequested;
    one.changes_url = Some("https://github.com/acme/api/pull/212#pullrequestreview-9".into());
    one.behind_main = Some(BehindMain {
        conflicts: true,
        ..BehindMain::default()
    });
    one.ci.state = CiState::Running;
    one.base = "release/2".into();
    one.default_branch = "main".into();
    let pills = card(&one, "author")["pills"].clone();
    assert_eq!(
        column(&pills, "words"),
        [
            "Stale main",
            "Changes asked",
            "Conflicts",
            "Checks running",
            "→ release/2"
        ],
        "in the order the page lists them"
    );
    assert_eq!(
        column(&pills, "tone"),
        ["red", "plain", "red", "plain", "plain"]
    );
    assert_eq!(pills[0]["url"], "https://github.com/acme/api/pull/212");
    assert_eq!(pills[0]["tip"], "main moved 4 commits");
    assert_eq!(
        pills[1]["url"],
        "https://github.com/acme/api/pull/212#pullrequestreview-9"
    );
    assert_eq!(pills[2]["url"], Value::Null, "a conflict has no page");
    assert_eq!(pills[3]["busy"], true, "checks that run spin");
    assert_eq!(
        pills[3]["url"],
        "https://github.com/acme/api/pull/212/checks"
    );
    assert_eq!(pills[4]["busy"], false);
}

#[test]
fn a_pr_on_the_default_branch_has_no_base_pill() {
    let mut one = pr("author");
    one.base = "main".into();
    one.default_branch = "main".into();
    assert_eq!(card(&one, "author")["pills"], json!([]));
}

#[test]
fn the_level_pill_is_left_out_where_the_line_says_comments_only() {
    let mut one = pr("author");
    one.level = "comments".into();
    one.level_why = "a draft".into();
    let shown = card(&one, "author");
    assert_eq!(shown["pills"], json!([]), "the review line says it instead");
    let line = &shown["line"];
    assert_eq!(column(line, "words"), ["Not reviewed yet", "comments only"]);
    let tip = line[1]["tip"].as_str().unwrap();
    assert!(
        tip.starts_with("a draft → Comments only: the review holds the merge"),
        "its why on hover: {tip}"
    );

    let mut yours = pr("me");
    yours.level = "comments".into();
    yours.level_why = "a draft".into();
    let pills = card(&yours, "me")["pills"].clone();
    assert_eq!(
        column(&pills, "words"),
        ["Comments only"],
        "a card with no review line keeps the pill"
    );

    let mut none = pr("author");
    none.level = "none".into();
    none.level_why = "a rule leaves it out".into();
    let pills = card(&none, "author")["pills"].clone();
    assert_eq!(column(&pills, "words"), ["Not reviewed"]);
}

#[test]
fn a_queued_pr_waits_for_its_author() {
    let until = clock::stamp(now() + 3 * 3600);
    let mut one = pr("queued");
    one.note.queued = Some(QueuedNote {
        quiet_until: Some(until.clone()),
        unanswered: Some(2),
        open: Some(3),
        ..QueuedNote::default()
    });
    let at = clock::when(clock::parse(&until).unwrap(), now());
    assert_eq!(
        card(&one, "queued")["notes"],
        format!("waits: 2 of your 3 comments unanswered · starts by {at} at the latest")
    );

    one.note.queued.as_mut().unwrap().open = Some(1);
    assert_eq!(
        card(&one, "queued")["notes"],
        format!("waits: your comment unanswered · starts by {at} at the latest")
    );

    let mut manual = answer();
    manual.watcher.manual = true;
    let said = ReviewCard::of(&one, &manual, Section::InReview, IDLE, now());
    assert_eq!(
        said["notes"],
        format!("waits: your comment unanswered · starts at a Check now once all are answered, or from {at}"),
        "in Manual only a Check now starts it"
    );

    one.note.queued.as_mut().unwrap().quiet_until = Some(clock::stamp(now() - 60));
    assert_eq!(
        card(&one, "queued")["notes"],
        "review: next in the background",
        "the wait is over"
    );
}

#[test]
fn a_queued_pr_says_what_the_background_does_next() {
    let notes = |queued: QueuedNote| {
        let mut one = pr("queued");
        one.note.queued = Some(queued);
        card(&one, "queued")["notes"].clone()
    };
    assert_eq!(
        notes(QueuedNote {
            why: "auto".into(),
            ..QueuedNote::default()
        }),
        "review: next in the background"
    );
    assert_eq!(
        notes(QueuedNote {
            why: "hours".into(),
            ..QueuedNote::default()
        }),
        "review: at 09:00, in the background"
    );
    assert_eq!(
        notes(QueuedNote {
            why: "auto".into(),
            wait: prw_answers::reviewnote::QueuedWaitFlags {
                retried: true,
                ..prw_answers::reviewnote::QueuedWaitFlags::default()
            },
            ..QueuedNote::default()
        }),
        "review: once more in the background (stopped at its time limit)"
    );
    let waiting = clock::stamp(now() - 300);
    assert_eq!(
        notes(QueuedNote {
            why: "auto".into(),
            waiting_since: Some(waiting),
            ..QueuedNote::default()
        }),
        "review: next in the background · waited 5 min, goes first"
    );
    let mut off = answer();
    off.background.active = false;
    let mut one = pr("queued");
    one.note.queued = Some(QueuedNote {
        why: "auto".into(),
        ..QueuedNote::default()
    });
    assert_eq!(
        ReviewCard::of(&one, &off, Section::InReview, IDLE, now())["notes"],
        "",
        "no background, no promise of one"
    );
    for (switch, asked) in [(true, false), (false, true)] {
        let mut one = pr("queued");
        one.auto_review = Some(AutoReviewLine {
            on: switch,
            words: String::new(),
        });
        one.note.queued = Some(QueuedNote {
            why: "auto".into(),
            flags: prw_answers::reviewnote::QueuedFlags {
                asked,
                placed: asked,
                ..prw_answers::reviewnote::QueuedFlags::default()
            },
            ..QueuedNote::default()
        });
        assert_eq!(
            ReviewCard::of(&one, &off, Section::InReview, IDLE, now())["notes"],
            "review: next in the background",
            "its own switch: {switch}, you asked for it: {asked}"
        );
    }
}

#[test]
fn a_pr_sent_ahead_has_no_note() {
    let mut one = pr("queued");
    one.note.queued = Some(QueuedNote {
        flags: prw_answers::reviewnote::QueuedFlags {
            asked: true,
            ..prw_answers::reviewnote::QueuedFlags::default()
        },
        why: "auto".into(),
        ..QueuedNote::default()
    });
    assert_eq!(
        card(&one, "queued")["notes"],
        "",
        "Review now and Go first put it in line: its own line says when it starts"
    );
}

#[test]
fn the_review_line_says_result_head_time_and_numbers() {
    let mut one = pr("author");
    one.review_decision = ReviewDecision::Approved;
    one.sessions.past = Some(PastSession::default());
    one.run.reviewed = Some(ReviewedRun {
        head: "9f8e7d6c5b4a".into(),
        started_at: clock::stamp(now() - 1800),
        ended_at: clock::stamp(now() - 1620),
        steps: vec![
            RunStepInfo {
                state: "done".into(),
                actions: Some(10),
                ..RunStepInfo::default()
            },
            RunStepInfo {
                state: "done".into(),
                actions: Some(16),
                ..RunStepInfo::default()
            },
            RunStepInfo {
                state: "skipped".into(),
                actions: Some(0),
                ..RunStepInfo::default()
            },
        ],
        ..ReviewedRun::default()
    });
    let line = card(&one, "author")["line"].clone();
    let ended = clock::when(now() - 1620, now());
    assert_eq!(
        column(&line, "words"),
        [
            "Approved",
            "9f8e7d6",
            ended.as_str(),
            "3 min, 2 steps, 26 actions"
        ],
        "the result, the head it read, when it ended and its numbers"
    );
    assert_eq!(column(&line, "tone"), ["green", "", "", ""]);

    one.review_decision = ReviewDecision::None;
    one.ready_at = Some("2026-11-23T11:00:00Z".into());
    assert_eq!(
        card(&one, "author")["line"][0]["words"],
        "Nothing found",
        "a pass that left it ready found nothing"
    );
    one.ready_at = None;
    one.my_open_threads = 2;
    let first = card(&one, "author")["line"][0].clone();
    assert_eq!(
        (first["words"].as_str(), first["tone"].as_str()),
        (Some("2 findings"), Some("amber"))
    );
}

#[test]
fn a_pass_with_steps_but_no_numbers_ends_its_line_at_the_time() {
    let mut one = pr("author");
    one.sessions.past = Some(PastSession::default());
    one.run.reviewed = Some(ReviewedRun {
        head: "9f8e7d6c5b4a".into(),
        ended_at: clock::stamp(now() - 1620),
        steps: vec![RunStepInfo {
            state: "skipped".into(),
            actions: Some(0),
            ..RunStepInfo::default()
        }],
        ..ReviewedRun::default()
    });
    let line = card(&one, "author")["line"].clone();
    let ended = clock::when(now() - 1620, now());
    assert_eq!(
        column(&line, "words"),
        ["Reviewed", "9f8e7d6", ended.as_str()],
        "no start, no step done and no action: no empty run after the last \" · \""
    );
}

#[test]
fn a_pr_with_no_review_and_no_level_note_has_no_line() {
    assert_eq!(card(&pr("author"), "author")["line"], json!([]));
}

#[test]
fn only_these_turns_have_a_review_line() {
    let mut one = pr("author");
    one.sessions.past = Some(PastSession::default());
    one.run.reviewed = Some(ReviewedRun {
        steps: vec![RunStepInfo {
            state: "done".into(),
            ..RunStepInfo::default()
        }],
        ..ReviewedRun::default()
    });
    assert_eq!(
        ReviewCard::of(&pr("me"), &answer(), Section::ReviewRequested, IDLE, now())["line"],
        json!([]),
        "review_requested keeps no review line"
    );
    let mut queued = one.clone();
    queued.tag = Some(Tag::Queued);
    assert_eq!(
        ReviewCard::of(&queued, &answer(), Section::InReview, IDLE, now())["line"],
        json!([]),
        "queued keeps its own lines"
    );
    for (tag, band) in [
        (Some(Tag::ReadyToApprove), Section::InReview),
        (Some(Tag::ChangesAsked), Section::InReview),
        (None, Section::NotReviewed),
        (None, Section::Approved),
    ] {
        let mut c = one.clone();
        c.tag = tag;
        assert_ne!(
            ReviewCard::of(&c, &answer(), band, IDLE, now())["line"],
            json!([]),
            "{band:?} ({tag:?}) says how its review ended"
        );
    }
}

#[test]
fn ready_offers_approve_at_its_head() {
    let shown = card(&pr("ready"), "ready");
    let approve = &shown["approve"];
    assert_eq!(approve["words"], "Approve");
    assert_eq!(approve["head"], HEAD);
    assert!(approve["tip"].as_str().unwrap().contains(HEAD));
    assert_eq!(card(&pr("me"), "me")["approve"], Value::Null);
    assert_eq!(card(&pr("author"), "author")["approve"], Value::Null);
}

#[test]
fn a_dropped_approval_offers_approve_again_and_says_so() {
    let mut one = pr("author");
    one.approval_dropped = Some("abc1234".into());
    let shown = card(&one, "author");
    assert_eq!(shown["approve"]["words"], "Approve again");
    assert_eq!(shown["approve"]["head"], HEAD);
    assert_eq!(
        shown["gone"],
        "Your approval of abc1234 was dropped by this review: its findings stand"
    );
    assert_eq!(card(&pr("author"), "author")["gone"], "");

    one.tag = Some(Tag::ReadyToApprove);
    assert_eq!(
        card(&one, "ready")["approve"]["words"],
        "Approve",
        "a card that is ready offers its plain Approve"
    );
    one.tag = Some(Tag::Reviewing);
    assert_eq!(
        ReviewCard::of(&one, &answer(), Section::InReview, RUNNING, now())["approve"],
        Value::Null,
        "none while a review runs on it"
    );
}

fn running() -> TeammateCard {
    let names = ["Lock", "Ticket", "Code", "Find", "Comments", "Verdict"];
    let states = ["done", "done", "working", "waiting", "waiting", "waiting"];
    let steps: Vec<RunStepInfo> = names
        .iter()
        .zip(states)
        .map(|(name, state)| RunStepInfo {
            name: (*name).into(),
            what: format!("what {name} does"),
            state: (*state).into(),
            ..RunStepInfo::default()
        })
        .collect();
    let mut one = pr("reviewing");
    one.live_lock = true;
    one.note.background = Some(BackgroundNote {
        phase: "reviewing".into(),
        queued_at: Some(clock::stamp(now() - 600)),
        begun_at: Some(clock::stamp(now() - 580)),
        session: Some("rev-1".into()),
        model: Some("Opus".into()),
        ..BackgroundNote::default()
    });
    one.run.progress = Some(RunProgress {
        step: 3,
        of: 6,
        detail: "Code · reading 4 files".into(),
        steps,
        ..RunProgress::default()
    });
    one.run.lock = Some(RunLock {
        actions: Some(12),
        step: 3,
        ..RunLock::default()
    });
    one
}

#[test]
fn a_running_card_gives_nine_steps_pause_and_stop() {
    let one = running();
    let shown = ReviewCard::of(&one, &answer(), Section::InReview, RUNNING, now());
    let run = &shown["run"];
    assert_eq!(run["steps"].as_array().unwrap().len(), 9);
    assert_eq!(column(&run["presses"], "words"), ["Pause", "Stop"]);
    let stop = &run["presses"][1];
    assert!(
        stop["ask"]["sub"]
            .as_str()
            .unwrap()
            .contains("its claim and its lock come off"),
        "a review of someone else's PR takes its claim and lock off"
    );
    assert_eq!(run["session"]["id"], "rev-1");
    assert_eq!(
        column(&run["meta"], "words"),
        ["12 actions", "Opus"],
        "the actions so far, then the facts of its session"
    );
    assert_eq!(shown["line"], json!([]), "no review line while it runs");
    assert_eq!(shown["approve"], Value::Null);
}

#[test]
fn a_running_review_that_may_ask_says_where_to_answer() {
    let mut one = running();
    let bg = one.note.background.as_mut().unwrap();
    bg.activity.asking = true;
    bg.name = Some("prw-review-212".into());
    let shown = ReviewCard::of(&one, &answer(), Section::InReview, RUNNING, now());
    assert_eq!(shown["run"]["meta"][0]["words"], "12 actions");
    assert_eq!(
        shown["run"]["meta"][1]["words"],
        "open the terminal to answer"
    );
}

#[test]
fn a_lock_seen_only_on_github_still_says_its_actions() {
    let mut one = pr("reviewing");
    one.live_lock = true;
    one.run.lock = Some(RunLock {
        actions: Some(26),
        ..RunLock::default()
    });
    let shown = ReviewCard::of(&one, &answer(), Section::InReview, RUNNING, now());
    let run = &shown["run"];
    assert_eq!(
        column(&run["meta"], "words"),
        ["26 actions"],
        "the lock's actions, as the page says them"
    );
    assert_eq!(
        run["steps"],
        json!([]),
        "a lock read only from GitHub has no steps"
    );
    assert_eq!(
        run["presses"],
        json!([]),
        "and nothing here to pause or stop"
    );
    assert_eq!(run["session"], Value::Null);
}

#[test]
fn a_running_card_with_nothing_to_say_has_no_run() {
    let mut one = pr("reviewing");
    one.live_lock = true;
    let shown = ReviewCard::of(&one, &answer(), Section::InReview, RUNNING, now());
    assert_eq!(
        shown["run"],
        Value::Null,
        "no actions, no steps: nothing to draw"
    );
}

#[test]
fn a_running_card_does_not_say_the_approval_was_dropped() {
    let mut one = running();
    one.approval_dropped = Some("abc1234".into());
    let shown = ReviewCard::of(&one, &answer(), Section::InReview, RUNNING, now());
    assert_eq!(
        shown["gone"], "",
        "the page's running card never says it: the review that runs is the one that may stand again"
    );
    one.live_lock = false;
    one.note.background = None;
    one.tag = Some(Tag::ChangesAsked);
    assert_ne!(
        card(&one, "author")["gone"],
        "",
        "the same PR, with no review running, says it"
    );
}

#[test]
fn a_lock_seen_only_on_github_keeps_its_closed_review_in_the_meta_line() {
    let mut one = pr("reviewing");
    one.live_lock = true;
    one.run.lock = Some(RunLock {
        actions: Some(5),
        ..RunLock::default()
    });
    one.sessions.past = Some(PastSession {
        at: Some(clock::stamp(now() - 7200)),
        head: Some("1111111aaaa".into()),
        ..PastSession::default()
    });
    let shown = ReviewCard::of(&one, &answer(), Section::InReview, RUNNING, now());
    let at = clock::when(now() - 7200, now());
    assert_eq!(
        column(&shown["run"]["meta"], "words"),
        [
            "5 actions",
            format!("review of 1111111aaaa · {at}").as_str()
        ],
        "no review line stands above it while it runs, so the meta line says the closed one"
    );
    assert_eq!(
        shown["session"],
        json!([]),
        "and its own facts are left out"
    );
}

#[test]
fn a_closed_session_says_when_it_was_and_why_it_cannot_reopen() {
    let mut one = pr("me");
    one.sessions.past = Some(PastSession {
        at: Some(clock::stamp(now() - 7200)),
        head: Some("1111111aaaa".into()),
        ended: Some("ended by you".into()),
        open: false,
        why: Some("its folder is gone".into()),
        ..PastSession::default()
    });
    let shown = card(&one, "me");
    let at = clock::when(now() - 7200, now());
    assert_eq!(
        column(&shown["session"], "words"),
        [
            format!("review of 1111111aaaa · {at}").as_str(),
            "ended by you",
            "Nothing to reopen: its folder is gone"
        ]
    );
}

#[test]
fn a_draft_row_and_held_not_reviewed_row_have_no_actions_or_line() {
    assert_eq!(
        ReviewCard::of(&pr("draft"), &answer(), Section::Draft, IDLE, now()),
        Value::Null
    );
    let mut held = pr("skipped");
    held.state = Pr::Held;
    let shown = ReviewCard::of(&held, &answer(), Section::NotReviewed, IDLE, now());
    assert_eq!(shown["line"], json!([]));
    assert_eq!(shown["go"]["words"], "Review now");
    assert_eq!(shown["quiet"], Value::Null);
}

#[test]
fn the_card_carries_review_now_the_queued_line_and_move_to_not_reviewed() {
    let one = pr("author");
    let shown = card(&one, "author");
    assert_eq!(shown["go"]["words"], "Review now");
    assert_eq!(shown["quiet"]["words"], "Move to Not reviewed");
    assert!(shown["queued"].is_null(), "nothing was asked: no line");
    assert!(shown["stamp"].as_str().unwrap().starts_with("in_review "));

    let mut queued = pr("queued");
    queued.note.queued = Some(QueuedNote {
        flags: prw_answers::reviewnote::QueuedFlags {
            asked: true,
            ..prw_answers::reviewnote::QueuedFlags::default()
        },
        why: "auto".into(),
        place: Some(1),
        ..QueuedNote::default()
    });
    let shown = card(&queued, "queued");
    assert_eq!(shown["go"]["words"], "Queued");
    assert_eq!(shown["queued"]["words"], "Review starting…");

    assert!(
        ReviewCard::of(&queued, &answer(), Section::Draft, IDLE, now()).is_null(),
        "a Draft row has no card, so no button"
    );
}

#[test]
fn a_finished_pass_with_steps_offers_what_it_did_with_the_result_the_line_says() {
    let mut one = pr("author");
    one.review_decision = ReviewDecision::Approved;
    one.sessions.past = Some(PastSession::default());
    one.run.reviewed = Some(ReviewedRun {
        head: "9f8e7d6c5b4a".into(),
        started_at: clock::stamp(now() - 1800),
        ended_at: clock::stamp(now() - 1620),
        steps: vec![RunStepInfo {
            name: "Lock".into(),
            what: "takes the lock".into(),
            state: "done".into(),
            actions: Some(2),
            ..RunStepInfo::default()
        }],
        did: vec![DidEntry {
            step: "Lock".into(),
            what: "read `PR` metadata".into(),
            why: "to take the lock".into(),
            count: 2,
            kind: "read".into(),
        }],
        ..ReviewedRun::default()
    });
    let did = card(&one, "author")["did"].clone();
    assert_eq!(did["key"], "api#212");
    assert_eq!(did["running"], false);
    assert_eq!(did["title"], "What the review did");
    assert_eq!(did["result"], json!({"tone": "green", "words": "Approved"}));
    assert_eq!(did["steps"][0]["rows"][0]["why"], "to take the lock");
}

#[test]
fn a_pass_with_no_steps_and_a_pr_never_reviewed_offer_no_what_it_did() {
    let mut one = pr("author");
    one.review_decision = ReviewDecision::Approved;
    one.sessions.past = Some(PastSession::default());
    one.run.reviewed = Some(ReviewedRun {
        head: "9f8e7d6".into(),
        steps: Vec::new(),
        ..ReviewedRun::default()
    });
    assert_eq!(card(&one, "author")["did"], Value::Null);
    assert_eq!(card(&pr("author"), "author")["did"], Value::Null);
}

#[test]
fn a_running_review_offers_what_it_is_doing_open_on_its_running_step() {
    let one = running();
    let shown = ReviewCard::of(&one, &answer(), Section::InReview, RUNNING, now());
    let did = &shown["did"];
    assert_eq!(did["running"], true);
    assert_eq!(did["title"], "What the review is doing");
    assert_eq!(did["steps"].as_array().unwrap().len(), 6);
    assert_eq!(did["first"], 2, "it opens on Code, the step that works");
    assert_eq!(did["result"], Value::Null);
}

#[test]
fn provider_shows_only_when_both_signed_in_and_continuations_show_in_order() {
    let mut one = running();
    let bg = one.note.background.as_mut().unwrap();
    bg.cli = Some("agy".into());
    bg.cli_name = Some("Antigravity".into());
    bg.cli_why = Some("Antigravity, by a rule for Review".into());

    let mut single = answer();
    single.providers.both = false;
    let hidden = ReviewCard::of(&one, &single, Section::InReview, RUNNING, now());
    let hidden_meta = hidden["run"]["meta"].as_array().unwrap();
    assert!(
        !hidden_meta.iter().any(|m| m["words"] == "Antigravity"),
        "{hidden_meta:?}"
    );

    let mut both = answer();
    both.providers.both = true;
    let shown = ReviewCard::of(&one, &both, Section::InReview, RUNNING, now());
    let shown_meta = shown["run"]["meta"].as_array().unwrap();
    let item = shown_meta
        .iter()
        .find(|m| m["words"] == "Antigravity")
        .expect("provider shown when both signed in");
    assert_eq!(item["tip"], "Antigravity, by a rule for Review");

    one.sessions.provider = Some(SessionProvider {
        cli: "agy".into(),
        cli_name: "Antigravity".into(),
        cli_why: "Claude Code reached its usage limit".into(),
        continued_from: "s1".into(),
        sessions: vec![
            ChainSession {
                id: "s1".into(),
                cli: "claude".into(),
                cli_name: "Claude Code".into(),
                cli_why: "default".into(),
                state: String::new(),
            },
            ChainSession {
                id: "s2".into(),
                cli: "agy".into(),
                cli_name: "Antigravity".into(),
                cli_why: "Claude Code reached its usage limit".into(),
                state: String::new(),
            },
        ],
    });
    let chained = ReviewCard::of(&one, &both, Section::InReview, RUNNING, now());
    let words: Vec<&str> = chained["run"]["meta"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|m| m["words"].as_str())
        .collect();
    let claude_at = words.iter().position(|w| *w == "Claude Code").unwrap();
    let agy_at = words.iter().position(|w| *w == "Antigravity").unwrap();
    assert!(claude_at < agy_at, "{words:?}");
}

#[test]
fn stopped_twice_shows_both_reasons() {
    let conn = prw_store::store::open(std::path::Path::new(":memory:")).unwrap();
    let runs = json!([
        {"at": "2026-11-23T11:30:00Z", "head": "abc1234", "outcome": "stopped", "tone": "red", "findings": 0, "kind": "full", "why": "its session closed before the Verdict step"},
        {"at": "2026-11-23T11:00:00Z", "head": "abc1234", "outcome": "stopped", "tone": "red", "findings": 0, "kind": "full", "why": "the time limit ran out in Code"}
    ]);
    prw_store::keep::Keep::on(&conn)
        .note_put("review-runs", "api#212", &runs.to_string())
        .unwrap();
    let notes = crate::review_notes::ReviewNotes::of(&conn, "api#212", None, HEAD).unwrap();
    assert_eq!(
        notes.stops,
        vec![
            "the time limit ran out in Code".to_string(),
            "its session closed before the Verdict step".to_string(),
        ]
    );
    let mut one = pr("me");
    one.stops = notes.stops.clone();
    let shown = card(&one, "me");
    assert_eq!(shown["stops"], json!(notes.stops));
}

#[test]
fn stage_follows_the_review_result_and_never_turns_red_after_nothing_found() {
    let mut clean_push = pr("author");
    clean_push.tag = Some(Tag::NewCommits);
    clean_push.sessions.past = Some(PastSession {
        at: Some(clock::stamp(now() - 3600)),
        head: Some("3f9c2a1".into()),
        ..PastSession::default()
    });
    clean_push.ready_at = Some(clock::stamp(now() - 3600));
    let shown = card(&clean_push, "author");
    assert_eq!(
        shown["stage"],
        json!({"at": "review", "verdict": "Approved", "tone": "amber", "live": false, "done": false}),
        "nothing found followed by a new push waits for review, never red Changes asked"
    );

    let mut findings = pr("author");
    findings.tag = Some(Tag::NewCommits);
    findings.sessions.past = Some(PastSession {
        at: Some(clock::stamp(now() - 3600)),
        head: Some("3f9c2a1".into()),
        ..PastSession::default()
    });
    findings.my_open_threads = 2;
    let shown = card(&findings, "author");
    assert_eq!(
        shown["stage"],
        json!({"at": "verdict", "verdict": "Changes asked", "tone": "red", "live": false, "done": false}),
        "open findings keep the stage red on Changes asked"
    );

    let ready = card(&pr("ready"), "ready");
    assert_eq!(
        ready["stage"],
        json!({"at": "verdict", "verdict": "Approved", "tone": "green", "live": false, "done": false})
    );

    let approved = ReviewCard::of(&pr("author"), &answer(), Section::Approved, IDLE, now());
    assert_eq!(
        approved["stage"],
        json!({"at": "verdict", "verdict": "Approved", "tone": "green", "live": false, "done": true})
    );

    let live = ReviewCard::of(&running(), &answer(), Section::InReview, RUNNING, now());
    assert_eq!(
        live["stage"],
        json!({"at": "review", "verdict": "Approved", "tone": "blue", "live": true, "done": false})
    );

    let queued = card(&pr("queued"), "queued");
    assert_eq!(
        queued["stage"],
        json!({"at": "queued", "verdict": "Approved", "tone": "amber", "live": false, "done": false})
    );
}

#[test]
fn every_card_tone_a_review_card_builds_is_a_variant() {
    let mut with_checks = failing(vec![check("test", true), check("lint", false)]);
    with_checks.review_decision = ReviewDecision::ChangesRequested;
    let built =
        CardBuilder::of(&with_checks, &answer(), &[], Section::InReview, IDLE, now()).unwrap();
    let tones: Vec<CardTone> = built.pills.iter().map(|pill| pill.tone).collect();
    assert!(tones.contains(&CardTone::Red));
    assert!(tones.contains(&CardTone::Amber));
    assert!(tones.contains(&CardTone::Plain));

    let live = CardBuilder::of(
        &running(),
        &answer(),
        &[],
        Section::InReview,
        RUNNING,
        now(),
    )
    .unwrap();
    assert_eq!(live.stage.tone, CardTone::Blue);

    let ready =
        CardBuilder::of(&pr("ready"), &answer(), &[], Section::InReview, IDLE, now()).unwrap();
    assert_eq!(ready.stage.tone, CardTone::Green);

    let mut plain_line = pr("author");
    plain_line.level = "comments".into();
    let muted =
        CardBuilder::of(&plain_line, &answer(), &[], Section::InReview, IDLE, now()).unwrap();
    assert_eq!(muted.line[0].tone, CardTone::Muted);

    for (word, expected) in [
        ("blue", CardTone::Blue),
        ("green", CardTone::Green),
        ("amber", CardTone::Amber),
        ("red", CardTone::Red),
        ("plain", CardTone::Plain),
        ("muted", CardTone::Muted),
        ("", CardTone::Muted),
    ] {
        assert_eq!(CardTone::of(word), expected);
        assert_eq!(
            serde_json::from_value::<CardTone>(json!(word)).unwrap(),
            expected
        );
    }
}
