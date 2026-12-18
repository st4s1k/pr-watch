use serde_json::json;

use super::*;
use crate::action::Word;

fn none() -> PrKey {
    PrKey::empty(prw_types::PrNumber::new(0))
}

fn orders() -> PrKey {
    PrKey::new("orders".parse().unwrap(), prw_types::PrNumber::new(7))
}

fn bare(word: ButtonWord) -> Button<'static> {
    match word {
        ButtonWord::Run => Button::Loop(LoopButton::Run),
        ButtonWord::Status => Button::Loop(LoopButton::Status),
        ButtonWord::Shutdown => Button::Loop(LoopButton::Shutdown),
        ButtonWord::PowerOn => Button::Loop(LoopButton::PowerOn),
        ButtonWord::Reopen => Button::Loop(LoopButton::Reopen),
        ButtonWord::Quit => Button::Quit,
        ButtonWord::RevealLog => Button::RevealLog(""),
        ButtonWord::RevealLogs => Button::RevealLogs,
        ButtonWord::SupportBundle => Button::SupportBundle,
        ButtonWord::RebaseNow => Button::RebaseNow {
            keys: vec![],
            ask: false,
        },
        ButtonWord::ConflictSolve => Button::ConflictSolve(none()),
        ButtonWord::CheckAgain => Button::CheckAgain(none()),
        ButtonWord::MergeAgain => Button::MergeAgain(none()),
        ButtonWord::CheckRerun => Button::CheckRerun {
            pr: none(),
            check: "",
        },
        ButtonWord::TakeWatcher => Button::TakeWatcher,
        ButtonWord::PauseNoteSeen => Button::PauseNoteSeen,
        ButtonWord::ProviderNoteSeen => Button::ProviderNoteSeen,
        ButtonWord::MigrationPlusDismiss => Button::MigrationPlusDismiss,
        ButtonWord::EndRogue => Button::EndRogue(""),
        ButtonWord::SessionEnd => Button::SessionEnd(""),
        ButtonWord::ThreadSend => Button::Fix(FixButton::Send {
            pr: none(),
            ids: vec![],
        }),
        ButtonWord::ThreadAutofix => Button::Fix(FixButton::AutoFix {
            pr: none(),
            on: false,
        }),
        ButtonWord::ThreadAutopush => Button::Fix(FixButton::AutoPush {
            pr: none(),
            on: false,
        }),
        ButtonWord::ThreadTell => Button::Fix(FixButton::Tell {
            pr: none(),
            how: Tell::Session(Err(refused(" #0:  is not a way to tell"))),
        }),
        ButtonWord::PrPush => Button::Fix(FixButton::Push(none())),
        ButtonWord::PrReady => Button::Fix(FixButton::MarkReady(none())),
        ButtonWord::PrStop => Button::PrStop(none()),
        ButtonWord::PrResume => Button::PrResume(none()),
        ButtonWord::PrReviewers => Button::PrReviewers {
            pr: none(),
            add: vec![],
            remove: vec![],
        },
        ButtonWord::ReviewNow | ButtonWord::ReviewMine => Button::Review(ReviewButton::Now {
            pr: none(),
            auto: false,
        }),
        ButtonWord::PrAutoReview => Button::Review(ReviewButton::AutoReview {
            pr: none(),
            on: false,
        }),
        ButtonWord::QuietMove => Button::Review(ReviewButton::QuietMove(none())),
        ButtonWord::MarkFinding => Button::Review(ReviewButton::MarkFinding {
            pr: none(),
            id: "",
            mark: "",
            why: "",
        }),
        ButtonWord::ReviewStop => Button::Review(ReviewButton::Stop(none())),
        ButtonWord::ReviewClose => Button::Review(ReviewButton::Close(none())),
        ButtonWord::ReviewPause => Button::Review(ReviewButton::Pause(none())),
        ButtonWord::ReviewResume => Button::Review(ReviewButton::Resume {
            pr: none(),
            force: false,
        }),
        ButtonWord::ReviewBusy => Button::Review(ReviewButton::Busy {
            pr: none(),
            how: "",
            always: false,
        }),
        ButtonWord::QueueOrder => Button::Review(ReviewButton::Order {
            keys: vec![],
            reset: false,
            moved: None,
        }),
        ButtonWord::AtOnce => Button::Review(ReviewButton::AtOnce {
            queue: "",
            n: None,
            ack: false,
        }),
        ButtonWord::Interval => Button::Settings(SettingsButton::Interval {
            after: false,
            seconds: None,
        }),
        ButtonWord::Hours => Button::Settings(SettingsButton::Hours {
            from: "",
            to: "",
            on: None,
        }),
        ButtonWord::WhatsNew => Button::Settings(SettingsButton::WhatsNew { on: None }),
    }
}

#[test]
fn every_button_word_parses_into_its_button_and_no_two_share_a_text() {
    for word in ButtonWord::ALL {
        assert_eq!(ButtonWord::parse(word.as_str()), Some(*word));
        let request = json!({"action": word.as_str()});
        assert_eq!(Button::parse(&request), Some(bare(*word)), "{word:?}");
    }
}

#[test]
fn the_words_prw_says_to_the_server_are_its_buttons() {
    for (word, button) in [
        (Word::Status, Button::Loop(LoopButton::Status)),
        (Word::Run, Button::Loop(LoopButton::Run)),
        (Word::Shutdown, Button::Loop(LoopButton::Shutdown)),
        (Word::PowerOn, Button::Loop(LoopButton::PowerOn)),
        (Word::Reopen, Button::Loop(LoopButton::Reopen)),
    ] {
        let request = json!({"action": word.as_str()});
        assert_eq!(Button::parse(&request), Some(button), "prw {word}");
    }
}

#[test]
fn a_press_parses_once_into_its_button_and_a_word_of_no_button_into_none() {
    assert_eq!(
        Button::parse(&json!({"action": "run"})),
        Some(Button::Loop(LoopButton::Run))
    );
    assert_eq!(
        Button::parse(&json!({"action": "power-on"})),
        Some(Button::Loop(LoopButton::PowerOn))
    );
    assert_eq!(
        Button::parse(&json!({"action": "reveal-log", "name": "events"})),
        Some(Button::RevealLog("events"))
    );
    assert_eq!(
        Button::parse(&json!({"action": "conflict-solve", "repo": "orders", "pr": 7})),
        Some(Button::ConflictSolve(PrKey::new(
            "orders".parse().unwrap(),
            prw_types::PrNumber::new(7)
        )))
    );
    assert_eq!(
        Button::parse(&json!({"action": "conflict-solve"})),
        Some(Button::ConflictSolve(PrKey::empty(
            prw_types::PrNumber::new(0)
        )))
    );
    assert_eq!(
        Button::parse(&json!({"action": "end-rogue", "tmux": "prw-1", "id": "other"})),
        Some(Button::EndRogue("prw-1"))
    );
    assert_eq!(
        Button::parse(&json!({"action": "end-rogue", "id": "prw-2"})),
        Some(Button::EndRogue("prw-2"))
    );
    assert_eq!(
        Button::parse(&json!({"action": "review-mine"})),
        Button::parse(&json!({"action": "review-now"}))
    );
    assert_eq!(
        Button::parse(&json!({"action": "thread-autofix", "repo": "orders", "pr": 7, "on": true})),
        Some(Button::Fix(FixButton::AutoFix {
            pr: orders(),
            on: true
        }))
    );

    assert_eq!(Button::parse(&json!({"action": "auto-fix-on"})), None);
    assert_eq!(Button::parse(&json!({"action": 7})), None);
    assert_eq!(Button::parse(&json!({})), None);
}

fn on_orders(mut fields: Value) -> Value {
    fields["repo"] = json!("orders");
    fields["pr"] = json!(7);
    fields
}

fn fix(button: FixButton<'static>) -> Button<'static> {
    Button::Fix(button)
}

fn tell(mut fields: Value) -> Value {
    fields["action"] = json!("thread-tell");
    on_orders(fields)
}

fn told(how: Tell<'static>) -> Button<'static> {
    fix(FixButton::Tell { pr: orders(), how })
}

fn review(button: ReviewButton<'static>) -> Button<'static> {
    Button::Review(button)
}

fn setting(button: SettingsButton<'static>) -> Button<'static> {
    Button::Settings(button)
}

#[test]
fn a_press_of_the_fix_card_carries_its_pr_and_its_own_fields() {
    let send = on_orders(json!({"action": "thread-send", "id": "F1", "ids": ["F2", 3, "F4"]}));
    assert_eq!(
        Button::parse(&send),
        Some(fix(FixButton::Send {
            pr: orders(),
            ids: vec!["F1", "F2", "F4"]
        }))
    );
    for (said, on) in [
        (json!(true), true),
        (json!(false), false),
        (json!("true"), false),
    ] {
        let switch = on_orders(json!({"action": "thread-autopush", "on": said}));
        assert_eq!(
            Button::parse(&switch),
            Some(fix(FixButton::AutoPush { pr: orders(), on }))
        );
    }
    assert_eq!(
        Button::parse(&tell(json!({"do": "keep"}))),
        Some(told(Tell::Keep))
    );
    assert_eq!(
        Button::parse(&tell(json!({"do": "throw"}))),
        Some(told(Tell::Throw))
    );
    assert_eq!(
        Button::parse(&tell(json!({"do": "start"}))),
        Some(told(Tell::Session(Ok(Told::Start))))
    );
    assert_eq!(
        Button::parse(&tell(
            json!({"do": "stop", "session": "0a1b", "name": "fix-orders"})
        )),
        Some(told(Tell::Session(Ok(Told::Stop {
            session: "0a1b",
            name: "fix-orders"
        }))))
    );
    assert_eq!(
        Button::parse(&tell(json!({"do": "again"}))),
        Some(told(Tell::Session(Ok(Told::Again {
            session: "",
            name: ""
        }))))
    );
    assert_eq!(
        Button::parse(&tell(json!({"do": "nudge"}))),
        Some(told(Tell::Session(Err(refused(
            "orders #7: nudge is not a way to tell"
        )))))
    );
}

#[test]
fn review_now_carries_auto_only_when_the_press_says_so() {
    let on = on_orders(json!({"action": "review-now", "auto": true}));
    assert_eq!(
        Button::parse(&on),
        Some(review(ReviewButton::Now {
            pr: orders(),
            auto: true
        }))
    );
    let off = on_orders(json!({"action": "review-now", "auto": false}));
    assert_eq!(
        Button::parse(&off),
        Some(review(ReviewButton::Now {
            pr: orders(),
            auto: false
        }))
    );
}

#[test]
fn a_press_of_the_review_queue_carries_its_pr_and_its_own_fields() {
    for (word, button) in [
        (
            "review-now",
            ReviewButton::Now {
                pr: orders(),
                auto: false,
            },
        ),
        (
            "review-mine",
            ReviewButton::Now {
                pr: orders(),
                auto: false,
            },
        ),
        ("quiet-move", ReviewButton::QuietMove(orders())),
        (
            "pr-auto-review",
            ReviewButton::AutoReview {
                pr: orders(),
                on: false,
            },
        ),
        ("review-stop", ReviewButton::Stop(orders())),
        ("review-close", ReviewButton::Close(orders())),
        ("review-pause", ReviewButton::Pause(orders())),
        (
            "review-resume",
            ReviewButton::Resume {
                pr: orders(),
                force: false,
            },
        ),
    ] {
        let press = on_orders(json!({"action": word}));
        assert_eq!(Button::parse(&press), Some(review(button)), "{word}");
    }
    let mark = on_orders(
        json!({"action": "mark-finding", "id": "F2", "mark": "left as is", "why": "by design"}),
    );
    assert_eq!(
        Button::parse(&mark),
        Some(review(ReviewButton::MarkFinding {
            pr: orders(),
            id: "F2",
            mark: "left as is",
            why: "by design"
        }))
    );
    let busy = on_orders(json!({"action": "review-busy", "how": "pause", "always": true}));
    assert_eq!(
        Button::parse(&busy),
        Some(review(ReviewButton::Busy {
            pr: orders(),
            how: "pause",
            always: true
        }))
    );
    let order =
        json!({"action": "queue-order", "order": ["orders#7", 3, "orders#3"], "moved": "orders#3"});
    assert_eq!(
        Button::parse(&order),
        Some(review(ReviewButton::Order {
            keys: vec!["orders#7", "orders#3"],
            reset: false,
            moved: Some("orders#3")
        }))
    );
    assert_eq!(
        Button::parse(&json!({"action": "queue-order", "key": "orders#7", "dir": "down"})),
        Some(review(ReviewButton::Move {
            key: "orders#7",
            dir: "down"
        }))
    );
    assert_eq!(
        Button::parse(&json!({"action": "queue-order", "reset": true})),
        Some(review(ReviewButton::Order {
            keys: vec![],
            reset: true,
            moved: None
        }))
    );
    let said_as_text = on_orders(json!({"action": "review-busy", "always": "true"}));
    assert_eq!(
        Button::parse(&said_as_text),
        Some(review(ReviewButton::Busy {
            pr: orders(),
            how: "",
            always: false
        }))
    );
    assert_eq!(
        Button::parse(&json!({"action": "queue-order", "reset": "true"})),
        Some(review(ReviewButton::Order {
            keys: vec![],
            reset: false,
            moved: None
        }))
    );
    assert_eq!(
        Button::parse(&json!({"action": "at-once", "queue": "team", "n": 3, "ack": true})),
        Some(review(ReviewButton::AtOnce {
            queue: "team",
            n: Some(3),
            ack: true
        }))
    );
    assert_eq!(
        Button::parse(&json!({"action": "at-once", "queue": "team", "n": "3"})),
        Some(review(ReviewButton::AtOnce {
            queue: "team",
            n: None,
            ack: false
        }))
    );
}

#[test]
fn a_rebase_a_check_and_a_setting_carry_their_own_fields() {
    assert_eq!(
        Button::parse(
            &json!({"action": "rebase-now", "prs": ["orders#007", "orders", 7], "ask": true})
        ),
        Some(Button::RebaseNow {
            keys: vec!["orders#007", "orders"],
            ask: true
        })
    );
    assert_eq!(
        Button::parse(&json!({"action": "rebase-now", "prs": "orders#7", "ask": "true"})),
        Some(Button::RebaseNow {
            keys: vec![],
            ask: false
        })
    );
    assert_eq!(
        Button::parse(&on_orders(
            json!({"action": "check-rerun", "check": "build"})
        )),
        Some(Button::CheckRerun {
            pr: orders(),
            check: "build"
        })
    );
    assert_eq!(
        Button::parse(&json!({"action": "interval", "seconds": 300, "after": true})),
        Some(setting(SettingsButton::Interval {
            after: true,
            seconds: Some(300)
        }))
    );
    for seconds in [json!(1.5), json!("300"), json!(null)] {
        assert_eq!(
            Button::parse(&json!({"action": "interval", "seconds": seconds})),
            Some(setting(SettingsButton::Interval {
                after: false,
                seconds: None
            }))
        );
    }
    assert_eq!(
        Button::parse(&json!({"action": "hours", "from": "09:00", "to": "17:30", "on": false})),
        Some(setting(SettingsButton::Hours {
            from: "09:00",
            to: "17:30",
            on: Some(false)
        }))
    );
    assert_eq!(
        Button::parse(&json!({"action": "hours", "to": "18:00"})),
        Some(setting(SettingsButton::Hours {
            from: "",
            to: "18:00",
            on: None
        }))
    );
    assert_eq!(
        Button::parse(&json!({"action": "whats-new", "on": true})),
        Some(setting(SettingsButton::WhatsNew { on: Some(true) }))
    );
    assert_eq!(
        Button::parse(&json!({"action": "whats-new", "on": "yes"})),
        Some(setting(SettingsButton::WhatsNew { on: None }))
    );
}

#[test]
fn each_button_of_the_header_says_its_own_word() {
    for button in [
        LoopButton::Run,
        LoopButton::Status,
        LoopButton::Shutdown,
        LoopButton::PowerOn,
        LoopButton::Reopen,
    ] {
        let request = json!({"action": button.word().as_str()});
        assert_eq!(Button::parse(&request), Some(Button::Loop(button)));
    }
}

fn flags(raw: &[&str]) -> Args {
    let raw: Vec<String> = raw.iter().map(std::string::ToString::to_string).collect();
    Args::parse(&raw).expect("the flags")
}

#[test]
fn a_pressed_word_is_the_same_button_as_the_press() {
    let pr = |action: &str| json!({"action": action, "repo": "orders", "pr": 7});
    let with = |action: &str, fields: Value| {
        let mut request = pr(action);
        for (name, value) in fields.as_object().into_iter().flatten() {
            request[name] = value.clone();
        }
        request
    };
    let presses = [
        (
            vec!["rebase-now", "orders#7", "orders#8"],
            vec![],
            json!({"action": "rebase-now", "prs": ["orders#7", "orders#8"]}),
        ),
        (
            vec!["rebase-now", "orders#7"],
            vec!["--ask"],
            json!({"action": "rebase-now", "prs": ["orders#7"], "ask": true}),
        ),
        (
            vec!["conflict-solve", "orders", "7"],
            vec![],
            pr("conflict-solve"),
        ),
        (
            vec!["check-rerun", "orders", "7", "build"],
            vec![],
            with("check-rerun", json!({"check": "build"})),
        ),
        (
            vec!["check-again", "orders", "7"],
            vec![],
            pr("check-again"),
        ),
        (
            vec!["merge-again", "orders", "7"],
            vec![],
            pr("merge-again"),
        ),
        (
            vec!["thread-send", "orders", "7"],
            vec![],
            pr("thread-send"),
        ),
        (
            vec!["thread-send", "orders", "7", "F1", "F2"],
            vec![],
            with("thread-send", json!({"ids": ["F1", "F2"]})),
        ),
        (
            vec!["thread-autofix", "orders", "7", "on"],
            vec![],
            with("thread-autofix", json!({"on": true})),
        ),
        (
            vec!["thread-autofix", "orders", "7", "off"],
            vec![],
            with("thread-autofix", json!({"on": false})),
        ),
        (
            vec!["thread-autopush", "orders", "7", "on"],
            vec![],
            with("thread-autopush", json!({"on": true})),
        ),
        (
            vec!["thread-autopush", "orders", "7", "off"],
            vec![],
            with("thread-autopush", json!({"on": false})),
        ),
        (
            vec!["thread-tell", "orders", "7", "start"],
            vec![],
            with("thread-tell", json!({"do": "start"})),
        ),
        (
            vec!["thread-tell", "orders", "7", "stop", "0a1b"],
            vec![],
            with("thread-tell", json!({"do": "stop", "session": "0a1b"})),
        ),
        (
            vec!["thread-tell", "orders", "7", "again", "0a1b"],
            vec![],
            with("thread-tell", json!({"do": "again", "session": "0a1b"})),
        ),
        (
            vec!["thread-tell", "orders", "7", "keep"],
            vec![],
            with("thread-tell", json!({"do": "keep"})),
        ),
        (
            vec!["thread-tell", "orders", "7", "throw"],
            vec![],
            with("thread-tell", json!({"do": "throw"})),
        ),
        (vec!["pr-push", "orders", "7"], vec![], pr("pr-push")),
        (vec!["pr-ready", "orders", "7"], vec![], pr("pr-ready")),
        (vec!["pr-stop", "orders", "7"], vec![], pr("pr-stop")),
        (vec!["pr-resume", "orders", "7"], vec![], pr("pr-resume")),
        (vec!["quiet-move", "orders", "7"], vec![], pr("quiet-move")),
        (
            vec!["mark-finding", "orders", "7", "F1", "done"],
            vec![],
            with("mark-finding", json!({"id": "F1", "mark": "done"})),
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
            with(
                "mark-finding",
                json!({"id": "F1", "mark": "not relevant", "why": "it is tested"}),
            ),
        ),
        (
            vec!["review-close", "orders", "7"],
            vec![],
            pr("review-close"),
        ),
        (
            vec!["review-pause", "orders", "7"],
            vec![],
            pr("review-pause"),
        ),
        (
            vec!["review-resume", "orders", "7"],
            vec![],
            pr("review-resume"),
        ),
        (
            vec!["review-resume", "orders", "7"],
            vec!["--force"],
            with("review-resume", json!({"force": true})),
        ),
        (
            vec!["review-busy", "orders", "7", "wait"],
            vec![],
            with("review-busy", json!({"how": "wait"})),
        ),
        (
            vec!["review-busy", "orders", "7", "add"],
            vec!["--always"],
            with("review-busy", json!({"how": "add", "always": true})),
        ),
    ];
    for (words, raw, request) in &presses {
        let mut said = vec![words[0]];
        said.extend(&words[1..]);
        let args = flags(raw);
        assert_eq!(
            Button::said(&said, &args).ok(),
            Button::parse(request),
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
    let rebase = bare(ButtonWord::RebaseNow);
    assert_eq!(rebase.switch(), None);
    assert_eq!(rebase.undo(), None);
}
