use super::*;
use crate::action::Word;

fn orders() -> PrKey {
    PrKey::new("orders".parse().unwrap(), prw_types::PrNumber::new(7))
}

fn fix(button: FixButton<'static>) -> Button<'static> {
    Button::Fix(button)
}

fn told(how: Tell<'static>) -> Button<'static> {
    fix(FixButton::Tell { pr: orders(), how })
}

fn review(button: ReviewButton<'static>) -> Button<'static> {
    Button::Review(button)
}

#[test]
fn every_button_word_reads_back_as_itself_and_no_two_share_a_text() {
    for word in ButtonWord::ALL {
        assert_eq!(ButtonWord::parse(word.as_str()), Some(*word));
    }
}

#[test]
fn each_button_of_the_header_says_the_word_prw_says() {
    for (button, word) in [
        (LoopButton::Run, Word::Run),
        (LoopButton::Status, Word::Status),
        (LoopButton::Shutdown, Word::Shutdown),
        (LoopButton::PowerOn, Word::PowerOn),
        (LoopButton::Reopen, Word::Reopen),
    ] {
        assert_eq!(button.word().as_str(), word.as_str(), "prw {word}");
    }
}

fn flags(raw: &[&str]) -> Args {
    let raw: Vec<String> = raw.iter().map(std::string::ToString::to_string).collect();
    Args::parse(&raw).expect("the flags")
}

#[test]
fn a_pressed_word_is_the_same_button_as_the_press() {
    let presses = [
        (
            vec!["rebase-now", "orders#7", "orders#8"],
            vec![],
            Button::RebaseNow {
                keys: vec!["orders#7", "orders#8"],
                ask: false,
            },
        ),
        (
            vec!["rebase-now", "orders#7"],
            vec!["--ask"],
            Button::RebaseNow {
                keys: vec!["orders#7"],
                ask: true,
            },
        ),
        (
            vec!["conflict-solve", "orders", "7"],
            vec![],
            Button::ConflictSolve(orders()),
        ),
        (
            vec!["check-rerun", "orders", "7", "build"],
            vec![],
            Button::CheckRerun {
                pr: orders(),
                check: "build",
            },
        ),
        (
            vec!["check-again", "orders", "7"],
            vec![],
            Button::CheckAgain(orders()),
        ),
        (
            vec!["merge-again", "orders", "7"],
            vec![],
            Button::MergeAgain(orders()),
        ),
        (
            vec!["thread-send", "orders", "7"],
            vec![],
            fix(FixButton::Send {
                pr: orders(),
                ids: vec![],
            }),
        ),
        (
            vec!["thread-send", "orders", "7", "F1", "F2"],
            vec![],
            fix(FixButton::Send {
                pr: orders(),
                ids: vec!["F1", "F2"],
            }),
        ),
        (
            vec!["thread-autofix", "orders", "7", "on"],
            vec![],
            fix(FixButton::AutoFix {
                pr: orders(),
                on: true,
            }),
        ),
        (
            vec!["thread-autofix", "orders", "7", "off"],
            vec![],
            fix(FixButton::AutoFix {
                pr: orders(),
                on: false,
            }),
        ),
        (
            vec!["thread-autopush", "orders", "7", "on"],
            vec![],
            fix(FixButton::AutoPush {
                pr: orders(),
                on: true,
            }),
        ),
        (
            vec!["thread-autopush", "orders", "7", "off"],
            vec![],
            fix(FixButton::AutoPush {
                pr: orders(),
                on: false,
            }),
        ),
        (
            vec!["thread-tell", "orders", "7", "start"],
            vec![],
            told(Tell::Session(Ok(Told::Start))),
        ),
        (
            vec!["thread-tell", "orders", "7", "stop", "0a1b"],
            vec![],
            told(Tell::Session(Ok(Told::Stop {
                session: "0a1b",
                name: "",
            }))),
        ),
        (
            vec!["thread-tell", "orders", "7", "again", "0a1b"],
            vec![],
            told(Tell::Session(Ok(Told::Again {
                session: "0a1b",
                name: "",
            }))),
        ),
        (
            vec!["thread-tell", "orders", "7", "keep"],
            vec![],
            told(Tell::Keep),
        ),
        (
            vec!["thread-tell", "orders", "7", "throw"],
            vec![],
            told(Tell::Throw),
        ),
        (
            vec!["pr-push", "orders", "7"],
            vec![],
            fix(FixButton::Push(orders())),
        ),
        (
            vec!["pr-ready", "orders", "7"],
            vec![],
            fix(FixButton::MarkReady(orders())),
        ),
        (
            vec!["pr-stop", "orders", "7"],
            vec![],
            Button::PrStop(orders()),
        ),
        (
            vec!["pr-resume", "orders", "7"],
            vec![],
            Button::PrResume(orders()),
        ),
        (
            vec!["quiet-move", "orders", "7"],
            vec![],
            review(ReviewButton::QuietMove(orders())),
        ),
        (
            vec!["mark-finding", "orders", "7", "F1", "done"],
            vec![],
            review(ReviewButton::MarkFinding {
                pr: orders(),
                id: "F1",
                mark: "done",
                why: "",
            }),
        ),
        (
            vec![
                "mark-finding",
                "orders",
                "7",
                "F1",
                "not relevant",
                "it is tested",
            ],
            vec![],
            review(ReviewButton::MarkFinding {
                pr: orders(),
                id: "F1",
                mark: "not relevant",
                why: "it is tested",
            }),
        ),
        (
            vec!["review-close", "orders", "7"],
            vec![],
            review(ReviewButton::Close(orders())),
        ),
        (
            vec!["review-pause", "orders", "7"],
            vec![],
            review(ReviewButton::Pause(orders())),
        ),
        (
            vec!["review-resume", "orders", "7"],
            vec![],
            review(ReviewButton::Resume {
                pr: orders(),
                force: false,
            }),
        ),
        (
            vec!["review-resume", "orders", "7"],
            vec!["--force"],
            review(ReviewButton::Resume {
                pr: orders(),
                force: true,
            }),
        ),
        (
            vec!["review-busy", "orders", "7", "wait"],
            vec![],
            review(ReviewButton::Busy {
                pr: orders(),
                how: "wait",
                always: false,
            }),
        ),
        (
            vec!["review-busy", "orders", "7", "add"],
            vec!["--always"],
            review(ReviewButton::Busy {
                pr: orders(),
                how: "add",
                always: true,
            }),
        ),
    ];
    for (words, raw, button) in presses {
        let args = flags(&raw);
        assert_eq!(
            Button::said(&words, &args).ok(),
            Some(button),
            "prw press {}",
            words.join(" ")
        );
    }
}

#[test]
fn a_word_in_a_wrong_shape_says_how_it_is_written() {
    let said = |words: &[&str]| {
        Button::said(words, &flags(&[]))
            .expect_err("a refusal")
            .line
    };
    assert_eq!(
        said(&["conflict-solve", "orders"]),
        "usage: ticket-workflow press conflict-solve <repo> <pr>"
    );
    assert!(said(&["review-now", "orders", "7"]).contains("ticket-workflow review-now"));
    assert!(said(&["reveal-log"]).contains("it shows a file"));
    assert!(said(&["thread-autofix", "orders", "7", "maybe"]).contains("on|off"));
    let all = said(&[]);
    assert_eq!(all.lines().count(), 37, "{all}");
    assert_eq!(said(&["no-such-button"]), all);
}

#[test]
fn a_switch_press_names_its_opposite() {
    let off = Button::Fix(FixButton::AutoFix {
        pr: orders(),
        on: false,
    });
    assert_eq!(off.switch(), Some(("auto-fix", &orders(), false)));
    assert_eq!(
        off.undo().as_deref(),
        Some("press thread-autofix orders 7 on")
    );
    let push = Button::Fix(FixButton::AutoPush {
        pr: orders(),
        on: true,
    });
    assert_eq!(
        push.undo().as_deref(),
        Some("press thread-autopush orders 7 off")
    );
    let rebase = Button::RebaseNow {
        keys: vec![],
        ask: false,
    };
    assert_eq!(rebase.switch(), None);
    assert_eq!(rebase.undo(), None);
}
