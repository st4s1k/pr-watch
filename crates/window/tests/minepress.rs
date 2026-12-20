use prw_window::minepress::{wait_set_control, MinePress, MinePressUi};
use prw_window::pending::{Control, Intent};

#[test]
fn condition_met_control_names_its_index() {
    let press = MinePress::ConditionMet { n: 4 };
    assert_eq!(press.control(), Control::Word("condition-met:4".into()));
}

#[test]
fn a_second_press_of_another_finding_is_another_control() {
    let mark = |id: &str| MinePress::Mark {
        id: id.into(),
        mark: "done".into(),
    };
    assert_eq!(mark("f1").control(), mark("f1").control());
    assert_ne!(mark("f1").control(), mark("f2").control());
}

#[test]
fn each_press_has_its_own_control_and_intent() {
    let text = |words: &str| words.to_string();
    let tell = |how: &str| MinePress::Tell {
        how: text(how),
        session: text("s1"),
        name: text("fix"),
    };
    let words = Intent::Words;
    let picked = || Intent::Picked(text("done"));
    let table = [
        (
            MinePress::Mark {
                id: text("f1"),
                mark: text("done"),
            },
            picked(),
        ),
        (
            MinePress::TeamMark {
                id: text("f1"),
                mark: text("done"),
            },
            picked(),
        ),
        (
            MinePress::Send {
                id: Some(text("f1")),
            },
            words("Sending\u{2026}"),
        ),
        (MinePress::Send { id: None }, words("Sending\u{2026}")),
        (tell("start"), words("Starting\u{2026}")),
        (tell("stop"), words("Stopping\u{2026}")),
        (tell("again"), words("Telling\u{2026}")),
        (tell("keep"), words("Keeping\u{2026}")),
        (tell("throw"), words("Setting aside\u{2026}")),
        (
            MinePress::Rebase {
                keys: vec![text("api#221")],
            },
            words("Rebasing\u{2026}"),
        ),
        (
            MinePress::Rerun { check: text("ci") },
            words("Re-running\u{2026}"),
        ),
        (
            MinePress::TeamPost { id: text("f1") },
            words("Posting\u{2026}"),
        ),
        (
            MinePress::WaitSet {
                ticket: text("API-12"),
                who: text("Lena"),
                what: text("orders"),
                link: String::new(),
                story: false,
            },
            words("Setting the wait\u{2026}"),
        ),
        (
            MinePress::WaitClear {
                ticket: text("API-12"),
            },
            words("Clearing\u{2026}"),
        ),
        (MinePress::AfterClear, words("Clearing\u{2026}")),
        (MinePress::ConditionMet { n: 4 }, words("Marking\u{2026}")),
    ];
    let mut controls: Vec<Control> = Vec::new();
    for (press, intent) in &table {
        assert_eq!(press.intent().as_ref(), Some(intent), "{press:?}");
        assert!(!controls.contains(&press.control()), "{press:?}");
        controls.push(press.control());
    }
    assert!(controls.contains(&wait_set_control("API-12")));
}
