use prw_answers::handsteps::HandSteps as Shown;
use prw_pr::picture::Picture;

use super::HandSteps;

fn texts(steps: &HandSteps) -> Vec<String> {
    steps.steps.clone()
}

fn said(list: &[&str]) -> Vec<String> {
    list.iter().map(ToString::to_string).collect()
}

fn texts_of(shown: &Shown) -> Vec<&str> {
    shown.steps.iter().map(|row| row.text.as_str()).collect()
}

const FORM_A: &str = "## Summary\n\nChanges the orders feed.\n\n## After the merge, in dev (by hand)\n\n1. Open the orders page\n2. Press Reload\n3. Check the totals match\n\n## Notes\n\n- not a step\n";

#[test]
fn three_by_hand_steps_read_in_order() {
    let shown = HandSteps::read(FORM_A).shown(&[], true).unwrap();
    assert_eq!(shown.word, "Left for you \u{b7} 3 steps", "{shown:?}");
    assert_eq!(
        texts_of(&shown),
        [
            "Open the orders page",
            "Press Reload",
            "Check the totals match"
        ]
    );
    assert!(shown.tickable);
}

#[test]
fn a_body_with_no_by_hand_steps_gives_no_line() {
    let body = "## Summary\n\n- one thing\n- another\n\n## Tests\n\nAll pass.";
    assert!(HandSteps::read(body).shown(&[], true).is_none());
    assert!(HandSteps::read("").shown(&[], false).is_none());
}

#[test]
fn each_form_gives_its_steps() {
    let heading_bullets = "## Check by hand in dev\n- Send one order\n* See it in the feed\n";
    assert_eq!(
        texts(&HandSteps::read(heading_bullets)),
        ["Send one order", "See it in the feed"]
    );
    let one_bullet = "## Tests\n\n- Unit tests pass\n- The mail part can only be checked by hand in dev, it needs the real relay\n";
    assert_eq!(
        texts(&HandSteps::read(one_bullet)),
        ["The mail part can only be checked by hand in dev, it needs the real relay"]
    );
    let marker = "Summary\n\n**By hand:** open the page\n- then press Save\n- then look at the log\n\n- not a step\n";
    assert_eq!(
        texts(&HandSteps::read(marker)),
        ["open the page", "then press Save", "then look at the log"]
    );
    let plain = "By hand: restart the worker";
    assert_eq!(texts(&HandSteps::read(plain)), ["restart the worker"]);
    assert_eq!(
        texts(&HandSteps::read(FORM_A)),
        [
            "Open the orders page",
            "Press Reload",
            "Check the totals match"
        ]
    );
}

#[test]
fn an_indented_line_joins_its_step_and_none_is_no_step() {
    let body = "## By hand\n- Open the page\n  and wait a second\n- Press Save\n\nBy hand: none\n";
    assert_eq!(
        texts(&HandSteps::read(body)),
        ["Open the page and wait a second", "Press Save"]
    );
    assert_eq!(
        texts(&HandSteps::read("By hand: none")),
        Vec::<String>::new()
    );
}

#[test]
fn an_open_pr_says_after_the_merge() {
    let shown = HandSteps::read(FORM_A)
        .shown(&said(&["Press Reload"]), false)
        .unwrap();
    assert_eq!(shown.word, "After the merge \u{b7} 3 steps", "{shown:?}");
    assert!(!shown.tickable);
    assert!(shown.steps.iter().all(|row| !row.ticked));
}

#[test]
fn all_ticked_says_checked_by_hand() {
    let all = said(&[
        "Open the orders page",
        "Press Reload",
        "Check the totals match",
    ]);
    let shown = HandSteps::read(FORM_A).shown(&all, true).unwrap();
    assert_eq!(shown.word, "Checked by hand", "{shown:?}");
    assert!(shown.done);
    let some = HandSteps::read(FORM_A).shown(&all[..2], true).unwrap();
    assert_eq!(some.word, "Left for you \u{b7} 1 step", "{some:?}");
}

#[test]
fn a_step_done_in_local_work_is_left_out() {
    let mut steps = HandSteps::read(FORM_A);
    steps.without(&said(&["press reload "]));
    assert_eq!(
        texts(&steps),
        ["Open the orders page", "Check the totals match"]
    );
}

#[test]
fn the_hand_line_comes_from_the_kept_body() {
    let picture = |mine, merged| Picture {
        mine,
        merged,
        description: FORM_A.into(),
        ..Picture::default()
    };
    let shown = HandSteps::of(&picture(true, true), &[], &[]).unwrap();
    assert_eq!(shown.word, "Left for you \u{b7} 3 steps", "{shown:?}");
    assert!(HandSteps::of(&picture(false, true), &[], &[]).is_none());
}
