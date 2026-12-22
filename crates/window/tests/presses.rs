mod known;
mod late;
mod listed;
mod row;
mod runner;

use proptest::prelude::ProptestConfig;
use proptest::test_runner::{RngSeed, TestCaseError, TestRunner};
use row::{row_strategy, Answer, Step, TargetPane};
use runner::{Fault, Rule, Runner};
use std::cell::Cell;
use std::collections::BTreeSet;

const COUNT_VARIABLE: &str = "PRESS_CASES";
const FIXED_ROWS: u32 = 8;
const FIXED_SEED: u64 = 74;

fn config_from(count: Option<&str>) -> ProptestConfig {
    let (cases, rng_seed) = match count.filter(|count| !count.is_empty()) {
        Some(count) => (
            count.parse().expect("PRESS_CASES is a number of rows"),
            RngSeed::Random,
        ),
        None => (FIXED_ROWS, RngSeed::Fixed(FIXED_SEED)),
    };
    ProptestConfig {
        cases,
        rng_seed,
        max_shrink_iters: 256,
        max_shrink_time: 30_000,
        failure_persistence: None,
        ..ProptestConfig::default()
    }
}

fn random_rows_hold(rule: Rule, name: &str) {
    let config = config_from(std::env::var(COUNT_VARIABLE).ok().as_deref());
    let is_random = config.rng_seed == RngSeed::Random;
    let reached = Cell::new(0);
    let held = TestRunner::new(config).run(&row_strategy(), |steps| {
        let mut runner = Runner::open(name, rule, Fault::None);
        runner.play(&steps).map_err(TestCaseError::fail)?;
        reached.set(reached.get() + runner.reached().of(rule));
        Ok(())
    });
    if let Err(row) = held {
        panic!("{row}");
    }
    let reached = reached.get();
    println!("{rule:?} was checked {reached} times");
    assert!(
        reached > 0 || is_random,
        "no fixed row reaches what {rule:?} checks any more: pick another FIXED_SEED"
    );
}

fn planted(rule: Rule, fault: Fault, name: &str, steps: &[Step]) -> String {
    Runner::open(name, rule, fault)
        .play(steps)
        .expect_err("the planted fault must be found")
}

#[test]
fn random_presses_never_panic() {
    random_rows_hold(Rule::NoPanic, "presses-no-panic");
}

#[test]
fn a_fold_stays_as_pressed_when_an_older_answer_comes_in() {
    random_rows_hold(Rule::FoldStays, "presses-fold-stays");
}

#[test]
fn after_an_error_answer_the_button_is_free_again_and_says_so() {
    random_rows_hold(Rule::ErrorFreesButton, "presses-error-frees");
}

#[test]
fn a_button_pressed_twice_before_its_answer_sends_one_order() {
    random_rows_hold(Rule::NoDoubleOrder, "presses-no-double");
}

#[test]
fn planted_panic_is_found_by_rule_one() {
    let steps = [Step::Tab(TargetPane::Recent), Step::Press(0)];
    let found = planted(
        Rule::NoPanic,
        Fault::PanicOnPress,
        "presses-planted-panic",
        &steps,
    );
    assert!(
        found.contains("panicked: planted panic on press\ntab Recent\npress Recent/"),
        "{found}"
    );
}

#[test]
fn planted_stale_fold_flip_is_found_by_rule_two() {
    let steps = [
        Step::Tab(TargetPane::Recent),
        Step::Tab(TargetPane::MyPrs),
        Step::Fold(0),
        Step::Answer(Answer::NEXT),
    ];
    let found = planted(
        Rule::FoldStays,
        Fault::StaleFoldFlip,
        "presses-planted-fold",
        &steps,
    );
    assert!(found.contains("flipped"), "{found}");
}

#[test]
fn planted_stuck_button_after_error_is_found_by_rule_three() {
    let steps = [
        Step::Tab(TargetPane::Recent),
        Step::Answer(Answer::NEXT),
        Step::Press(0),
        Step::Answer(Answer::NEWEST_FAILS),
    ];
    let found = planted(
        Rule::ErrorFreesButton,
        Fault::StuckAfterError,
        "presses-planted-stuck",
        &steps,
    );
    assert!(found.contains("stayed stuck"), "{found}");
}

#[test]
fn planted_double_order_is_found_by_rule_four() {
    let steps = [
        Step::Tab(TargetPane::Recent),
        Step::Answer(Answer::NEXT),
        Step::DoublePress(0),
    ];
    let found = planted(
        Rule::NoDoubleOrder,
        Fault::DoubleOrder,
        "presses-planted-double",
        &steps,
    );
    assert!(found.contains("double order"), "{found}");
}

fn press_that_fails(name: &str, pane: TargetPane, button: &str) -> Result<(), String> {
    let mut runner = Runner::open(name, Rule::ErrorFreesButton, Fault::None).play_known_rows_too();
    runner.play(&[Step::Tab(pane)])?;
    let press = Step::Press(runner.button(button));
    runner.play(&[press, Step::Answer(Answer::NEWEST_FAILS)])
}

#[test]
#[ignore = "fault: the bell in the top bar says nothing when PR Watch refuses to switch notifications"]
fn a_refused_press_of_the_bell_says_why() {
    let played = press_that_fails("presses-fault-bell", TargetPane::MyPrs, "Notifications");
    assert_eq!(played, Ok(()));
}

#[test]
#[ignore = "fault: after a chat about a PR failed to open, its button opens no chat until you close the failed tab"]
fn a_chat_of_my_pr_that_failed_to_open_opens_on_the_next_press() {
    let played = press_that_fails(
        "presses-fault-my-pr",
        TargetPane::MyPrs,
        "Chat about api#243",
    );
    assert_eq!(played, Ok(()));
}

#[test]
#[ignore = "fault: after a chat about a ticket failed to open, its button opens no chat until you close the failed tab"]
fn a_chat_of_a_ticket_that_failed_to_open_opens_on_the_next_press() {
    let played = press_that_fails(
        "presses-fault-ticket",
        TargetPane::Tickets,
        "Chat about API-201",
    );
    assert_eq!(played, Ok(()));
}

#[test]
fn late_holds_every_method_of_the_trait_that_answers() {
    let source = include_str!("../src/prw.rs");
    let (_, methods) = source.split_once("pub trait Prw {").unwrap();
    let answering: BTreeSet<&str> = methods
        .split("\n    fn ")
        .filter_map(|method| {
            let (signature, _) = method.split_once('{')?;
            let (_, answer) = signature.split_once("-> Receiver<Result<")?;
            answer.trim_end().strip_suffix(", String>>")?;
            signature.split_once('(').map(|(name, _)| name)
        })
        .collect();
    let held: BTreeSet<&str> = late::HELD.iter().copied().collect();
    let compared = answering.len();
    println!("compared {compared} methods of the trait");
    assert!(compared > 0, "no answering method read from the trait");
    let missing: Vec<_> = answering.difference(&held).collect();
    let gone: Vec<_> = held.difference(&answering).collect();
    assert!(
        missing.is_empty() && gone.is_empty(),
        "of {compared} methods, {} are not held by Late: {missing:?}; held but not in the trait: {gone:?}",
        missing.len()
    );
}

#[test]
fn each_check_plays_the_same_rows_and_the_night_plays_many_new_ones() {
    for unset in [None, Some("")] {
        let config = config_from(unset);
        assert_eq!(config.cases, 8);
        assert_eq!(config.rng_seed, RngSeed::Fixed(FIXED_SEED));
    }
    let night = config_from(Some("256"));
    assert_eq!(night.cases, 256);
    assert_eq!(night.rng_seed, RngSeed::Random);
    let line = format!(
        "          {COUNT_VARIABLE}: ${{{{ github.event_name == 'schedule' && runner.os == 'Linux' && '256' || '' }}}}"
    );
    let workflow = include_str!("../../../.github/workflows/rust.yml");
    assert!(
        workflow.lines().any(|one| one == line),
        "rust.yml must hold `{line}`"
    );
}
