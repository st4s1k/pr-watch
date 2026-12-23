use prw_action::action::ButtonWord;
use prw_answers::cardrun::{RunProgress, RunStepInfo};
use prw_answers::mineparts::{FoldPress, Watch};
use prw_answers::myprs::RunStep;
use prw_answers::reviewnote::{BackgroundNote, QueuedNote};
use prw_types::{clock, PrNumber};
use serde_json::Value;

use super::ReviewRun;
use crate::owncard::OwnCard;

const QUEUED: &str = "2026-11-02T11:15:00Z";
const NAMES: [&str; 9] = [
    "Next check",
    "Queue",
    "Get code",
    "Lock",
    "Ticket",
    "Code",
    "Find",
    "Comments",
    "Verdict",
];

fn now() -> i64 {
    clock::parse("2026-11-02T11:19:00Z").unwrap()
}

fn six(states: [&str; 6]) -> RunProgress {
    let names = ["Lock", "Ticket", "Code", "Find", "Comments", "Verdict"];
    let steps = names
        .iter()
        .zip(states)
        .map(|(name, state)| RunStepInfo {
            name: (*name).into(),
            what: format!("what {name} does"),
            state: state.into(),
            why: (state == "skipped").then(|| "a private review: no lock on GitHub".into()),
            actions: None,
        })
        .collect();
    RunProgress {
        step: 3,
        of: 6,
        name: "Code".into(),
        detail: "Code · reading 4 files".into(),
        steps,
        ..RunProgress::default()
    }
}

fn running() -> OwnCard {
    let mut pr = OwnCard {
        repo: "api".into(),
        number: PrNumber::new(230),
        head: "5baf4e2c0a1b2c3d4e5f60718293a4b5c6d7e8f9".into(),
        ..OwnCard::default()
    };
    pr.note.background = Some(BackgroundNote {
        phase: "reviewing".into(),
        queued_at: Some(QUEUED.into()),
        begun_at: Some(QUEUED.into()),
        ..BackgroundNote::default()
    });
    pr.run.progress = Some(six([
        "done", "done", "working", "waiting", "waiting", "waiting",
    ]));
    pr
}

fn states(steps: &[RunStep]) -> Vec<Value> {
    steps
        .iter()
        .map(|step| serde_json::to_value(step.state).unwrap())
        .collect()
}

fn words(steps: &[RunStep]) -> Vec<&str> {
    steps.iter().map(|step| step.words.as_str()).collect()
}

fn run_steps(pr: &OwnCard, now: i64) -> Vec<RunStep> {
    ReviewRun::steps_own(pr, now)
}

fn run_presses(pr: &OwnCard, mine: bool) -> Vec<FoldPress> {
    ReviewRun::presses_for(&pr.repo, pr.number, pr.note.background.as_ref(), mine)
}

fn run_session(pr: &OwnCard) -> Option<Watch> {
    ReviewRun::session_own(pr)
}

fn presses(pr: &OwnCard, mine: bool) -> Vec<String> {
    run_presses(pr, mine)
        .into_iter()
        .map(|press| press.words)
        .collect()
}

fn with_background(edit: impl FnOnce(&mut BackgroundNote)) -> OwnCard {
    let mut pr = running();
    edit(pr.note.background.as_mut().unwrap());
    pr
}

#[test]
fn a_running_review_gives_nine_steps_in_order() {
    let steps = run_steps(&running(), now());
    let names: Vec<&str> = steps.iter().map(|step| step.name.as_str()).collect();
    assert_eq!(names, NAMES);
    assert_eq!(
        states(&steps),
        ["done", "done", "done", "done", "done", "now", "wait", "wait", "wait"]
    );
    let at = clock::parse(QUEUED).unwrap();
    let seen = format!("seen {}", clock::local_time(at));
    let said = words(&steps);
    assert_eq!(&said[..3], [seen.as_str(), "waited 0 s", "5baf4e2"]);
    assert_eq!(
        said[5], "reading 4 files",
        "the running step says its own words"
    );
}

#[test]
fn the_running_step_says_what_it_does_when_the_lock_says_nothing() {
    let mut pr = running();
    pr.run.progress.as_mut().unwrap().detail = String::new();
    let steps = run_steps(&pr, now());
    assert_eq!(words(&steps)[5], "what Code does");
}

#[test]
fn a_step_never_entered_says_why() {
    let mut pr = running();
    pr.run.progress = Some(six([
        "skipped", "done", "working", "waiting", "skipped", "skipped",
    ]));
    let steps = run_steps(&pr, now());
    assert_eq!(
        states(&steps),
        ["done", "done", "done", "skip", "done", "now", "wait", "skip", "skip"]
    );
    assert_eq!(words(&steps)[3], "a private review: no lock on GitHub");
}

#[test]
fn a_paused_review_holds_its_step() {
    let held = with_background(|bg| bg.paused = Some(QUEUED.into()));
    let steps = run_steps(&held, now());
    assert_eq!(
        states(&steps),
        ["done", "done", "done", "done", "done", "held", "wait", "wait", "wait"]
    );
    let mut pr = held;
    pr.run.progress = None;
    let steps = run_steps(&pr, now());
    assert_eq!(
        states(&steps),
        ["done", "done", "held", "wait", "wait", "wait", "wait", "wait", "wait"]
    );
}

#[test]
fn a_review_before_its_first_step_is_getting_its_code() {
    let mut pr = running();
    pr.run.progress = None;
    let steps = run_steps(&pr, now());
    assert_eq!(
        states(&steps),
        ["done", "done", "now", "wait", "wait", "wait", "wait", "wait", "wait"]
    );
    assert_eq!(words(&steps)[2], "starting the reviewer");
}

#[test]
fn a_stamp_it_lacks_leaves_its_words_empty_never_seen_alone() {
    let pr = with_background(|bg| bg.queued_at = None);
    let steps = run_steps(&pr, now());
    assert_eq!(&words(&steps)[..2], ["", ""]);
}

#[test]
fn pause_sits_beside_stop_and_a_paused_review_offers_resume() {
    assert_eq!(presses(&running(), true), ["Pause", "Stop"]);
    let paused = with_background(|bg| bg.paused = Some(QUEUED.into()));
    assert_eq!(presses(&paused, true), ["Resume", "Stop"]);
}

#[test]
fn no_pause_while_it_asks_or_ends() {
    assert_eq!(
        presses(&with_background(|bg| bg.activity.asking = true), true),
        ["Stop"]
    );
    assert_eq!(
        presses(&with_background(|bg| bg.activity.ending = true), true),
        ["Stop"]
    );
}

#[test]
fn a_short_pass_has_no_steps_and_no_presses() {
    for pr in [
        with_background(|bg| bg.short.checks = true),
        with_background(|bg| bg.short.conflict = true),
    ] {
        assert_eq!(run_steps(&pr, now()), Vec::new());
        assert_eq!(run_presses(&pr, true), Vec::new());
    }
}

#[test]
fn no_review_running_has_no_steps_and_no_presses() {
    let mut pr = OwnCard {
        repo: "api".into(),
        number: PrNumber::new(230),
        ..OwnCard::default()
    };
    pr.note.queued = Some(QueuedNote {
        at: QUEUED.into(),
        ..QueuedNote::default()
    });
    assert_eq!(run_steps(&pr, now()), Vec::new());
    assert_eq!(run_presses(&pr, true), Vec::new());
}

#[test]
fn the_cards_pause_is_the_queues_press() {
    let given: Vec<FoldPress> = run_presses(&running(), true);
    assert_eq!(given[0].word, ButtonWord::ReviewPause.as_str());
    assert_eq!(given[1].word, ButtonWord::ReviewStop.as_str());
    let paused = run_presses(&with_background(|bg| bg.paused = Some(QUEUED.into())), true);
    assert_eq!(paused[0].word, ButtonWord::ReviewResume.as_str());
}

#[test]
fn stop_asks_first_with_the_private_words() {
    let mine = run_presses(&running(), true);
    assert!(mine[0].ask.is_none(), "Pause asks nothing");
    let ask = mine[1].ask.as_ref().unwrap();
    assert_eq!(ask.title, "Stop the review of api #230?");
    assert_eq!(
        ask.sub,
        "Its session closes; nothing of it was on GitHub. Review now on My PRs starts a new private review."
    );
    let theirs = run_presses(&running(), false);
    assert_eq!(
        theirs[1].ask.as_ref().unwrap().sub,
        "Its session closes, its claim and its lock come off. Nothing starts by itself. Resume on its card goes on in the same conversation while the head is the same. A new push gets a new pass."
    );
}

#[test]
fn a_running_review_names_its_session_for_the_window() {
    let mut pr = with_background(|bg| bg.session = Some("review-api-230".into()));
    assert_eq!(
        run_session(&pr),
        Some(Watch {
            id: "review-api-230".into(),
            name: "api #230: its review session".into(),
        })
    );
    pr.note.background.as_mut().unwrap().session = None;
    assert_eq!(
        run_session(&pr),
        None,
        "a review not yet started has no session to show"
    );
    let mut idle = OwnCard {
        repo: "api".into(),
        number: PrNumber::new(230),
        ..OwnCard::default()
    };
    idle.note.queued = Some(QueuedNote {
        at: QUEUED.into(),
        ..QueuedNote::default()
    });
    assert_eq!(run_session(&idle), None);
}
