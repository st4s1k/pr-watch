use prw_answers::cardrun::{RunLock, RunProgress, RunStepInfo};
use prw_answers::reviewnote::BackgroundNote;
use prw_answers::reviews::{CardTone, PassState, RowKind, RunTone, Said};
use prw_pr::picture::StaleMain;
use prw_types::clock;
use serde_json::{json, Value};

use super::ReviewRow as Row;
use crate::pageheader::PageHeader;
use crate::section::Section;
use crate::tag::Tag;
use crate::teammate::{BehindMain, CiState, ReviewDecision, TeammateCard};

struct ReviewRow;

impl ReviewRow {
    fn of(pr: &TeammateCard, band: Section, now: i64) -> Value {
        serde_json::to_value(Row::of(pr, band, &PageHeader::default(), &[], now)).unwrap()
    }
}

fn now() -> i64 {
    clock::parse("2026-11-23T12:00:00Z").unwrap()
}

fn pr(section: Section, tag: Option<Tag>, needs: bool) -> TeammateCard {
    TeammateCard {
        section,
        tag,
        needs_you: needs,
        can_move: matches!(section, Section::ReviewRequested | Section::InReview),
        ..TeammateCard::calm()
    }
}

fn plain(section: Section) -> TeammateCard {
    pr(section, None, false)
}

fn tagged(tag: Tag, needs: bool) -> TeammateCard {
    pr(Section::InReview, Some(tag), needs)
}

fn running(quiet: i64) -> TeammateCard {
    let mut one = tagged(Tag::Reviewing, false);
    one.live_lock = true;
    one.note.background = Some(BackgroundNote {
        phase: "reviewing".into(),
        started_at: clock::stamp(now() - 900),
        ..BackgroundNote::default()
    });
    one.run.lock = Some(RunLock {
        changed_at: clock::stamp(now() - quiet),
        step: 4,
        local: true,
        ..RunLock::default()
    });
    one
}

#[test]
fn a_row_carries_what_its_line_says() {
    let typed = Row::of(
        &tagged(Tag::ChangesAsked, false),
        Section::InReview,
        &PageHeader::default(),
        &[],
        now(),
    );
    let row = serde_json::to_value(&typed).unwrap();
    assert_eq!(row["key"], "api#212");
    assert_eq!(row["repo"], "api");
    assert_eq!(row["number"], 212);
    assert_eq!(row["title"], "Cancel an order");
    assert_eq!(row["url"], "https://github.com/acme/api/pull/212");
    assert_eq!(row["author"], "lena");
    assert_eq!(row["authorName"], "Lena Kim");
    assert_eq!(row["lines"], 40);
    assert_eq!(row["words"], "Lena asked for a look");
    assert_eq!(row["at"], "2026-11-23T11:00:00Z");
    assert_eq!(row["old"], false, "an hour is not old");
    assert_eq!(row["checks"], "green");
    assert_eq!(
        typed.tag,
        Some(Said {
            words: "Changes asked".into(),
            tone: CardTone::Muted,
            tip: String::new(),
        })
    );
    assert!(row.get("canMove").is_none(), "{row}");
}

#[test]
fn a_row_untouched_for_hours_is_old() {
    let mut one = plain(Section::ReviewRequested);
    one.active_at = Some(now() - clock::AGE_OLD - 60);
    assert_eq!(
        ReviewRow::of(&one, Section::ReviewRequested, now())["old"],
        true
    );
}

#[test]
fn the_checks_mark_is_green_or_red_and_none_while_they_run() {
    let mark = |state: CiState| {
        let mut one = plain(Section::InReview);
        one.ci.state = state;
        ReviewRow::of(&one, Section::InReview, now())["checks"].clone()
    };
    assert_eq!(mark(CiState::Green), "green");
    assert_eq!(mark(CiState::Red), "red");
    assert_eq!(mark(CiState::Running), "");
    assert_eq!(mark(CiState::None), "");
    assert_eq!(mark(CiState::Amber), "");
}

#[test]
fn the_mark_says_whose_move_it_is() {
    assert_eq!(
        ReviewRow::of(&tagged(Tag::Stopped, true), Section::InReview, now())["mark"],
        "fix"
    );
    assert_eq!(
        ReviewRow::of(&tagged(Tag::AsksYou, true), Section::InReview, now())["mark"],
        "you"
    );
    assert_eq!(
        ReviewRow::of(&tagged(Tag::ReadyToApprove, true), Section::InReview, now())["mark"],
        "you"
    );
    assert_eq!(
        ReviewRow::of(&tagged(Tag::Reviewing, false), Section::InReview, now())["mark"],
        "run"
    );
    assert_eq!(
        ReviewRow::of(
            &plain(Section::ReviewRequested),
            Section::ReviewRequested,
            now()
        )["mark"],
        "you"
    );
    assert_eq!(
        ReviewRow::of(&tagged(Tag::Queued, false), Section::InReview, now())["mark"],
        "idle"
    );
    assert_eq!(
        ReviewRow::of(&plain(Section::Approved), Section::Approved, now())["mark"],
        "idle"
    );
    assert_eq!(
        ReviewRow::of(&plain(Section::NotReviewed), Section::NotReviewed, now())["mark"],
        "idle"
    );
}

#[test]
fn the_author_mark_is_red_only_with_something_to_fix() {
    let mark = |one: &TeammateCard| ReviewRow::of(one, Section::InReview, now())["mark"].clone();
    assert_eq!(
        mark(&tagged(Tag::ChangesAsked, false)),
        "idle",
        "waiting on the author"
    );

    let mut failing = tagged(Tag::ChangesAsked, false);
    failing.ci.state = CiState::Red;
    assert_eq!(mark(&failing), "fix", "red checks");

    let mut conflicts = tagged(Tag::ChangesAsked, false);
    conflicts.behind_main = Some(BehindMain {
        conflicts: true,
        branch: "main".into(),
        ..BehindMain::default()
    });
    assert_eq!(mark(&conflicts), "fix", "conflicts");

    let mut behind = tagged(Tag::ChangesAsked, false);
    behind.behind_main = Some(BehindMain {
        conflicts: false,
        behind: 3,
        branch: "main".into(),
        ..BehindMain::default()
    });
    assert_eq!(mark(&behind), "idle", "only behind, nothing to resolve");

    let mut asked = tagged(Tag::ChangesAsked, false);
    asked.review_decision = ReviewDecision::ChangesRequested;
    assert_eq!(mark(&asked), "fix", "changes requested");

    let mut stale = tagged(Tag::ChangesAsked, false);
    stale.stale_main = Some(StaleMain {
        state: "red".into(),
        text: "Stale main: update this branch".into(),
        at: String::new(),
    });
    assert_eq!(mark(&stale), "fix", "a red Stale main");

    let mut calm = tagged(Tag::ChangesAsked, false);
    calm.stale_main = Some(StaleMain {
        state: "green".into(),
        text: String::new(),
        at: String::new(),
    });
    assert_eq!(mark(&calm), "idle");

    let mut mine = tagged(Tag::AsksYou, true);
    mine.ci.state = CiState::Red;
    assert_eq!(
        ReviewRow::of(&mine, Section::InReview, now())["mark"],
        "you",
        "a PR that asks you stays yours, red or not"
    );
}

#[test]
fn a_running_review_says_so_with_the_age_of_its_lock() {
    let row = ReviewRow::of(&running(30), Section::InReview, now());
    assert_eq!(row["mark"], "run");
    assert_eq!(row["words"], "Reviewing");
    assert_eq!(row["tone"], "");
    assert_eq!(row["at"], clock::stamp(now() - 30), "since the lock moved");
    assert_eq!(row["old"], false);
}

#[test]
fn a_slow_lock_says_how_long_it_is_quiet() {
    let row = ReviewRow::of(&running(clock::LOCK_SLOW + 20), Section::InReview, now());
    assert_eq!(
        row["words"],
        format!(
            "Reviewing · no update {}",
            clock::span(clock::LOCK_SLOW + 20)
        )
    );
    assert_eq!(row["tone"], "slow");
}

#[test]
fn a_stuck_lock_says_so_in_red() {
    let row = ReviewRow::of(&running(clock::LOCK_STUCK + 5), Section::InReview, now());
    assert_eq!(
        row["words"],
        format!(
            "Lock stuck: no update for {}",
            clock::span(clock::LOCK_STUCK + 5)
        )
    );
    assert_eq!(row["tone"], "stuck");
    assert_eq!(row["mark"], "run");
}

#[test]
fn a_review_that_has_not_locked_yet_says_how_far_it_is() {
    let mut starting = running(0);
    starting.run.lock = None;
    starting.live_lock = false;
    let row = ReviewRow::of(&starting, Section::InReview, now());
    assert_eq!(row["words"], "Starting in the background");
    assert_eq!(
        row["at"],
        clock::stamp(now() - 900),
        "since its start, as it has no lock"
    );
    assert_eq!(row["tone"], "", "no lock: nothing is stuck");

    let mut asking = tagged(Tag::AsksYou, true);
    asking.note.background = Some(BackgroundNote {
        phase: "reviewing".into(),
        started_at: clock::stamp(now() - 900),
        activity: prw_answers::reviewnote::BackgroundActivity {
            asking: true,
            ..prw_answers::reviewnote::BackgroundActivity::default()
        },
        ..BackgroundNote::default()
    });
    let row = ReviewRow::of(&asking, Section::InReview, now());
    assert_eq!(row["words"], "May be waiting for your answer");
    assert_eq!(row["tone"], "slow");

    let mut live = running(0);
    live.run.lock = Some(RunLock {
        changed_at: clock::stamp(now()),
        step: 0,
        local: true,
        ..RunLock::default()
    });
    assert_eq!(
        ReviewRow::of(&live, Section::InReview, now())["words"],
        "Reviewing"
    );
}

#[test]
fn an_open_question_does_not_slow_a_review_that_holds_its_lock() {
    let mut locked = running(10);
    locked.note.background.as_mut().unwrap().activity.asking = true;
    let row = ReviewRow::of(&locked, Section::InReview, now());
    assert_eq!(
        row["words"], "Reviewing",
        "the lock moves: it is not waiting"
    );
    assert_eq!(row["tone"], "");
}

#[test]
fn a_paused_review_says_when_it_goes_on() {
    let mut paused = running(10);
    paused.note.background.as_mut().unwrap().paused = Some(clock::stamp(now() - 60));
    let row = ReviewRow::of(&paused, Section::InReview, now());
    assert_eq!(row["words"], "Paused · goes on next");
    assert_eq!(row["tone"], "paused");

    paused.note.background.as_mut().unwrap().flags.resume = true;
    let row = ReviewRow::of(&paused, Section::InReview, now());
    assert_eq!(row["words"], "Paused · goes on first");
}

#[test]
fn a_not_reviewed_row_that_runs_is_a_running_row() {
    let mut one = running(20);
    one.section = Section::NotReviewed;
    let row = ReviewRow::of(&one, Section::NotReviewed, now());
    assert_eq!(row["mark"], "run");
    assert_eq!(row["words"], "Reviewing");

    let idle = ReviewRow::of(&plain(Section::NotReviewed), Section::NotReviewed, now());
    assert_eq!(idle["mark"], "idle");
    assert_eq!(idle["words"], "Lena asked for a look");
}

#[test]
fn a_row_carries_its_card_and_a_draft_row_has_none() {
    let status = PageHeader::calm();
    let row = Row::of(
        &tagged(Tag::ReadyToApprove, true),
        Section::InReview,
        &status,
        &[],
        now(),
    );
    assert_eq!(
        row.card
            .as_ref()
            .and_then(|c| c.approve.as_ref())
            .map(|a| a.words.as_str()),
        Some("Approve")
    );

    let draft = Row::of(&plain(Section::Draft), Section::Draft, &status, &[], now());
    assert!(draft.card.is_none(), "a Draft row has no card");
}

#[test]
fn a_running_row_hands_its_running_state_to_its_card() {
    let status = PageHeader::calm();
    let mut one = running(30);
    one.run.progress = Some(RunProgress {
        steps: vec![RunStepInfo {
            name: "Lock".into(),
            state: "working".into(),
            ..RunStepInfo::default()
        }],
        ..RunProgress::default()
    });
    let row = Row::of(&one, Section::InReview, &status, &[], now());
    assert_eq!(
        row.card
            .as_ref()
            .and_then(|c| c.run.as_ref())
            .map(|r| r.run.steps.len()),
        Some(9)
    );

    let idle = Row::of(
        &tagged(Tag::ChangesAsked, false),
        Section::InReview,
        &status,
        &[],
        now(),
    );
    assert!(
        idle.card.as_ref().and_then(|c| c.run.as_ref()).is_none(),
        "a review that does not run has no steps"
    );
}

#[test]
fn a_row_carries_its_pass_state_and_timestamp() {
    let mut one = tagged(Tag::Reviewing, false);
    one.pass = Some(PassState {
        state: "ended".into(),
        since: 1_700_000_000,
    });
    let row = ReviewRow::of(&one, Section::InReview, now());
    assert_eq!(
        row["pass"],
        json!({"state": "ended", "since": 1_700_000_000})
    );
}

#[test]
fn last_read_reaches_review_row_and_grows_with_now() {
    let mut one = plain(Section::InReview);
    let at = now() - 12 * 60;
    one.last_read = Some(at);
    let row = ReviewRow::of(&one, Section::InReview, now());
    assert_eq!(row["lastRead"]["age"], "12 min");
    assert_eq!(row["lastRead"]["when"], clock::when(at, now()));

    let later = ReviewRow::of(&one, Section::InReview, at + 3600);
    assert_eq!(later["lastRead"]["age"], "1 h");
}

#[test]
fn every_run_tone_a_review_row_builds_is_a_variant() {
    let mut paused = running(10);
    paused.note.background.as_mut().unwrap().paused = Some(clock::stamp(now() - 60));
    let cases = [
        (running(30), RunTone::Calm, ""),
        (running(clock::LOCK_SLOW + 20), RunTone::Slow, "slow"),
        (running(clock::LOCK_STUCK + 5), RunTone::Stuck, "stuck"),
        (paused, RunTone::Paused, "paused"),
    ];
    for (pr, expected, word) in cases {
        let row = Row::of(&pr, Section::InReview, &PageHeader::default(), &[], now());
        assert_eq!(row.tone, expected);
        assert_eq!(serde_json::to_value(row.tone).unwrap(), json!(word));
        assert_eq!(
            serde_json::from_value::<RunTone>(json!(word)).unwrap(),
            expected
        );
    }
}

#[test]
fn every_row_kind_a_review_row_builds_is_a_variant() {
    let cases = [
        (
            tagged(Tag::AsksYou, true),
            Section::InReview,
            RowKind::You,
            "you",
        ),
        (
            tagged(Tag::Reviewing, false),
            Section::InReview,
            RowKind::Run,
            "run",
        ),
        (
            tagged(Tag::Stopped, true),
            Section::InReview,
            RowKind::Fix,
            "fix",
        ),
        (
            plain(Section::Approved),
            Section::Approved,
            RowKind::Idle,
            "idle",
        ),
    ];
    for (pr, band, expected, word) in cases {
        let row = Row::of(&pr, band, &PageHeader::default(), &[], now());
        assert_eq!(row.mark, expected);
        assert_eq!(serde_json::to_value(row.mark).unwrap(), json!(word));
        assert_eq!(
            serde_json::from_value::<RowKind>(json!(word)).unwrap(),
            expected
        );
    }
}

#[test]
fn teammate_review_gate_hold_sets_waiting_for_gate_and_resumes() {
    use prw_answers::reviewnote::{QueuedNote, UsageWaitNote};

    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let mut pr = tagged(Tag::Queued, false);
    pr.note.queued = Some(QueuedNote {
        usage_wait: Some(UsageWaitNote {
            limit: Some("5 h stop".into()),
            until: Some("2026-11-23T14:30:00Z".into()),
            prompt: String::new(),
        }),
        ..QueuedNote::default()
    });
    let row = Row::of(&pr, Section::InReview, &PageHeader::default(), &[], now());
    assert_eq!(row.words, "Waiting for gate · until 14:30");
    assert_eq!(row.tone, RunTone::Calm);
    assert_eq!(row.mark, RowKind::Idle);
    std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
}
