//! The buttons of the page: `POST /api/action {"action": <word>, ...}`. One closed set, written once (`ButtonWord`).
//! A press is parsed once, here, into a `Button`, and prw-serve does each button in one `match`.
//! A button carries its PR and its own fields, so no owner reads the request.
//! Ten of the words are words of `prw` too (`Word`): `prw` says them to the running server or to the same owner.
//! The switches, `<id>-on`, `<id>-off` and `repo-<id>-on|off`, are an open set of the settings.
use serde_json::Value;

use super::Parsed;
use crate::prkey::PrKey;
use crate::wire::refused;

crate::worded! {
    /// A word of the page's buttons, as the request's `action` says it.
    ButtonWord {
        Run = "run",
        Status = "status",
        Shutdown = "shutdown",
        PowerOn = "power-on",
        Reopen = "reopen",
        Quit = "quit",
        RevealLog = "reveal-log",
        RevealLogs = "reveal-logs",
        SupportBundle = "support-bundle",
        RebaseNow = "rebase-now",
        ConflictSolve = "conflict-solve",
        CheckRerun = "check-rerun",
        TakeWatcher = "take-watcher",
        PauseNoteSeen = "pause-note-seen",
        EndRogue = "end-rogue",
        ThreadSend = "thread-send",
        ThreadAutofix = "thread-autofix",
        ThreadAutopush = "thread-autopush",
        ThreadTell = "thread-tell",
        ReviewNow = "review-now",
        ReviewMine = "review-mine",
        QuietMove = "quiet-move",
        QuietBack = "quiet-back",
        MarkFinding = "mark-finding",
        ReviewStop = "review-stop",
        ReviewClose = "review-close",
        ReviewPause = "review-pause",
        ReviewResume = "review-resume",
        ReviewBusy = "review-busy",
        QueueOrder = "queue-order",
        AtOnce = "at-once",
        Interval = "interval",
        Hours = "hours",
        WhatsNew = "whats-new",
    }
}

/// A button of the header that the check loop answers. `prw` says each as a word too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoopButton {
    /// Check now.
    Run,
    Status,
    Shutdown,
    PowerOn,
    Reopen,
}

impl LoopButton {
    /// The word a press of it says.
    pub const fn word(self) -> ButtonWord {
        match self {
            LoopButton::Run => ButtonWord::Run,
            LoopButton::Status => ButtonWord::Status,
            LoopButton::Shutdown => ButtonWord::Shutdown,
            LoopButton::PowerOn => ButtonWord::PowerOn,
            LoopButton::Reopen => ButtonWord::Reopen,
        }
    }
}

/// A press on a card of the fix session, with its PR: Send, the Auto-fix and Auto-push switches, and Tell.
#[derive(Debug, PartialEq, Eq)]
pub enum FixButton<'a> {
    /// Send to my session: the ids named, or all the open work when none is.
    Send {
        pr: PrKey,
        ids: Vec<&'a str>,
    },
    AutoFix {
        pr: PrKey,
        on: bool,
    },
    AutoPush {
        pr: PrKey,
        on: bool,
    },
    Tell {
        pr: PrKey,
        how: Tell<'a>,
    },
}

/// What the telling row asks.
#[derive(Debug, PartialEq, Eq)]
pub enum Tell<'a> {
    /// Keep the unsaved changes of the PR's checkout.
    Keep,
    /// Throw them away.
    Throw,
    /// A word about the session. One that is no way to tell carries its line: the owner says it after its own
    /// checks.
    Session(Parsed<Told<'a>>),
}

/// A word of the telling row about the session: start the fix session now, or stop telling the one told, or tell
/// it again. `name` is how the page names that session, empty when it sent none.
#[derive(Debug, PartialEq, Eq)]
pub enum Told<'a> {
    Start,
    Stop { session: &'a str, name: &'a str },
    Again { session: &'a str, name: &'a str },
}

/// A press of the review queue, with its PR and its own fields.
#[derive(Debug, PartialEq, Eq)]
pub enum ReviewButton<'a> {
    /// Review now, on a teammate's PR and on your own.
    Now(PrKey),
    QuietMove(PrKey),
    QuietBack(PrKey),
    /// Your mark on a finding, and why you say so.
    MarkFinding {
        pr: PrKey,
        id: &'a str,
        mark: &'a str,
        why: &'a str,
    },
    Stop(PrKey),
    Close(PrKey),
    Pause(PrKey),
    Resume(PrKey),
    /// The busy question's answer; `always` keeps it for next time.
    Busy {
        pr: PrKey,
        how: &'a str,
        always: bool,
    },
    /// Your own order of the queue, or `reset` for the automatic one. `moved` is the key you dragged to the front.
    Order {
        keys: Vec<&'a str>,
        reset: bool,
        moved: Option<&'a str>,
    },
    /// How many passes of a queue run at once; `ack` is the yes to a higher number.
    AtOnce {
        queue: &'a str,
        n: Option<u64>,
        ack: bool,
    },
}

/// A button of Settings that is no switch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsButton<'a> {
    /// A check interval in seconds, the after-hours one with `after`. None when the request names no whole number.
    Interval {
        after: bool,
        seconds: Option<i64>,
    },
    /// The working hours. A time left out is empty and `on` left out is none: the saved one stays.
    Hours {
        from: &'a str,
        to: &'a str,
        on: Option<bool>,
    },
    WhatsNew {
        on: Option<bool>,
    },
}

/// One press of a button of the page, parsed.
#[derive(Debug, PartialEq, Eq)]
pub enum Button<'a> {
    Loop(LoopButton),
    Quit,
    /// One log's file, by the log's name.
    RevealLog(&'a str),
    RevealLogs,
    SupportBundle,
    /// Rebase now on the PRs pressed; `ask` only says what it would do. A key stays text: its owner names one that
    /// is no PR as it was sent.
    RebaseNow {
        keys: Vec<&'a str>,
        ask: bool,
    },
    /// Solve on a conflict's row.
    ConflictSolve(PrKey),
    /// Re-run on a failing check's row.
    CheckRerun {
        pr: PrKey,
        check: &'a str,
    },
    /// A word of the LaunchAgent's watcher, which prw serve replaced: no other copy of the watcher runs.
    TakeWatcher,
    /// The other one: no pause from before waits to be seen.
    PauseNoteSeen,
    /// End it on a host no live record knows, by its window.
    EndRogue(&'a str),
    Fix(FixButton<'a>),
    Review(ReviewButton<'a>),
    Settings(SettingsButton<'a>),
}

impl<'a> Button<'a> {
    /// The button `request` presses. None for a word that is not one of the page's buttons: the caller reports
    /// it once.
    pub fn parse(request: &'a Value) -> Option<Button<'a>> {
        let pr = || PrKey::pressed(request);
        let on = |field| request[field].as_bool();
        Some(match ButtonWord::parse(text(request, "action"))? {
            ButtonWord::Run => Button::Loop(LoopButton::Run),
            ButtonWord::Status => Button::Loop(LoopButton::Status),
            ButtonWord::Shutdown => Button::Loop(LoopButton::Shutdown),
            ButtonWord::PowerOn => Button::Loop(LoopButton::PowerOn),
            ButtonWord::Reopen => Button::Loop(LoopButton::Reopen),
            ButtonWord::Quit => Button::Quit,
            ButtonWord::RevealLog => Button::RevealLog(text(request, "name")),
            ButtonWord::RevealLogs => Button::RevealLogs,
            ButtonWord::SupportBundle => Button::SupportBundle,
            ButtonWord::RebaseNow => Button::RebaseNow {
                keys: texts(request, "prs").collect(),
                ask: yes(request, "ask"),
            },
            ButtonWord::ConflictSolve => Button::ConflictSolve(pr()),
            ButtonWord::CheckRerun => Button::CheckRerun {
                pr: pr(),
                check: text(request, "check"),
            },
            ButtonWord::TakeWatcher => Button::TakeWatcher,
            ButtonWord::PauseNoteSeen => Button::PauseNoteSeen,
            // the page's End it names the row's window; `id` is the same
            ButtonWord::EndRogue => Button::EndRogue(
                request["tmux"]
                    .as_str()
                    .unwrap_or_else(|| text(request, "id")),
            ),
            ButtonWord::ThreadSend => Button::Fix(FixButton::Send {
                pr: pr(),
                ids: request["id"]
                    .as_str()
                    .into_iter()
                    .chain(texts(request, "ids"))
                    .collect(),
            }),
            ButtonWord::ThreadAutofix => Button::Fix(FixButton::AutoFix {
                pr: pr(),
                on: yes(request, "on"),
            }),
            ButtonWord::ThreadAutopush => Button::Fix(FixButton::AutoPush {
                pr: pr(),
                on: yes(request, "on"),
            }),
            ButtonWord::ThreadTell => Button::Fix(FixButton::Tell {
                pr: pr(),
                how: Tell::parse(request),
            }),
            ButtonWord::ReviewNow | ButtonWord::ReviewMine => {
                Button::Review(ReviewButton::Now(pr()))
            }
            ButtonWord::QuietMove => Button::Review(ReviewButton::QuietMove(pr())),
            ButtonWord::QuietBack => Button::Review(ReviewButton::QuietBack(pr())),
            ButtonWord::MarkFinding => Button::Review(ReviewButton::MarkFinding {
                pr: pr(),
                id: text(request, "id"),
                mark: text(request, "mark"),
                why: text(request, "why"),
            }),
            ButtonWord::ReviewStop => Button::Review(ReviewButton::Stop(pr())),
            ButtonWord::ReviewClose => Button::Review(ReviewButton::Close(pr())),
            ButtonWord::ReviewPause => Button::Review(ReviewButton::Pause(pr())),
            ButtonWord::ReviewResume => Button::Review(ReviewButton::Resume(pr())),
            ButtonWord::ReviewBusy => Button::Review(ReviewButton::Busy {
                pr: pr(),
                how: text(request, "how"),
                always: yes(request, "always"),
            }),
            ButtonWord::QueueOrder => Button::Review(ReviewButton::Order {
                keys: texts(request, "order").collect(),
                reset: yes(request, "reset"),
                moved: request["moved"].as_str(),
            }),
            ButtonWord::AtOnce => Button::Review(ReviewButton::AtOnce {
                queue: text(request, "queue"),
                n: request["n"].as_u64(),
                ack: yes(request, "ack"),
            }),
            ButtonWord::Interval => Button::Settings(SettingsButton::Interval {
                after: yes(request, "after"),
                seconds: request["seconds"].as_i64(),
            }),
            ButtonWord::Hours => Button::Settings(SettingsButton::Hours {
                from: text(request, "from"),
                to: text(request, "to"),
                on: on("on"),
            }),
            ButtonWord::WhatsNew => Button::Settings(SettingsButton::WhatsNew { on: on("on") }),
        })
    }
}

impl<'a> Tell<'a> {
    /// What the request's `do` asks of the telling row of the PR it names.
    fn parse(request: &'a Value) -> Tell<'a> {
        let (session, name) = (text(request, "session"), text(request, "name"));
        match text(request, "do") {
            "keep" => Tell::Keep,
            "throw" => Tell::Throw,
            "start" => Tell::Session(Ok(Told::Start)),
            "stop" => Tell::Session(Ok(Told::Stop { session, name })),
            "again" => Tell::Session(Ok(Told::Again { session, name })),
            other => Tell::Session(Err(refused(format!(
                "{}: {other} is not a way to tell",
                PrKey::pressed(request).shown()
            )))),
        }
    }
}

/// A field of the request as text; "" when it is left out or is no text.
fn text<'a>(request: &'a Value, field: &str) -> &'a str {
    request[field].as_str().unwrap_or_default()
}

/// The texts of a field of the request that is a list; none when it is left out or is no list.
fn texts<'a>(request: &'a Value, field: &str) -> impl Iterator<Item = &'a str> {
    request[field]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

/// Whether a field of the request is `true`.
fn yes(request: &Value, field: &str) -> bool {
    request[field].as_bool() == Some(true)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::action::Word;

    /// The PR of a request that names none.
    fn none() -> PrKey {
        PrKey::new("", 0)
    }

    fn orders() -> PrKey {
        PrKey::new("orders", 7)
    }

    /// The button a press of `word` is, with no field in the request.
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
            ButtonWord::CheckRerun => Button::CheckRerun {
                pr: none(),
                check: "",
            },
            ButtonWord::TakeWatcher => Button::TakeWatcher,
            ButtonWord::PauseNoteSeen => Button::PauseNoteSeen,
            ButtonWord::EndRogue => Button::EndRogue(""),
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
            ButtonWord::ReviewNow | ButtonWord::ReviewMine => {
                Button::Review(ReviewButton::Now(none()))
            }
            ButtonWord::QuietMove => Button::Review(ReviewButton::QuietMove(none())),
            ButtonWord::QuietBack => Button::Review(ReviewButton::QuietBack(none())),
            ButtonWord::MarkFinding => Button::Review(ReviewButton::MarkFinding {
                pr: none(),
                id: "",
                mark: "",
                why: "",
            }),
            ButtonWord::ReviewStop => Button::Review(ReviewButton::Stop(none())),
            ButtonWord::ReviewClose => Button::Review(ReviewButton::Close(none())),
            ButtonWord::ReviewPause => Button::Review(ReviewButton::Pause(none())),
            ButtonWord::ReviewResume => Button::Review(ReviewButton::Resume(none())),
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
            Some(Button::ConflictSolve(PrKey::new("orders", 7)))
        );
        // a PR left out is carried as it was read: its owner says the line
        assert_eq!(
            Button::parse(&json!({"action": "conflict-solve"})),
            Some(Button::ConflictSolve(PrKey::new("", 0)))
        );
        assert_eq!(
            Button::parse(&json!({"action": "end-rogue", "tmux": "prw-1", "id": "other"})),
            Some(Button::EndRogue("prw-1"))
        );
        assert_eq!(
            Button::parse(&json!({"action": "end-rogue", "id": "prw-2"})),
            Some(Button::EndRogue("prw-2"))
        );
        // Review now on your own PR is the same press
        assert_eq!(
            Button::parse(&json!({"action": "review-mine"})),
            Button::parse(&json!({"action": "review-now"}))
        );
        assert_eq!(
            Button::parse(
                &json!({"action": "thread-autofix", "repo": "orders", "pr": 7, "on": true})
            ),
            Some(Button::Fix(FixButton::AutoFix {
                pr: orders(),
                on: true
            }))
        );

        // a switch is the settings' own word
        assert_eq!(Button::parse(&json!({"action": "auto-fix-on"})), None);
        assert_eq!(Button::parse(&json!({"action": 7})), None);
        assert_eq!(Button::parse(&json!({})), None);
    }

    /// The press of `fields` on orders #7.
    fn on_orders(mut fields: Value) -> Value {
        fields["repo"] = json!("orders");
        fields["pr"] = json!(7);
        fields
    }

    fn fix(button: FixButton<'static>) -> Option<Button<'static>> {
        Some(Button::Fix(button))
    }

    /// The telling row's press of `fields` on orders #7, and the button it is when it asks `how`.
    fn tell(mut fields: Value) -> Value {
        fields["action"] = json!("thread-tell");
        on_orders(fields)
    }

    fn told(how: Tell<'static>) -> Option<Button<'static>> {
        fix(FixButton::Tell { pr: orders(), how })
    }

    fn review(button: ReviewButton<'static>) -> Option<Button<'static>> {
        Some(Button::Review(button))
    }

    fn setting(button: SettingsButton<'static>) -> Option<Button<'static>> {
        Some(Button::Settings(button))
    }

    #[test]
    fn a_press_of_the_fix_card_carries_its_pr_and_its_own_fields() {
        // Send names one id, a list of ids, or none: all the open work
        let send = on_orders(json!({"action": "thread-send", "id": "F1", "ids": ["F2", 3, "F4"]}));
        assert_eq!(
            Button::parse(&send),
            fix(FixButton::Send {
                pr: orders(),
                ids: vec!["F1", "F2", "F4"]
            })
        );
        // a switch is on only on a plain true
        for (said, on) in [
            (json!(true), true),
            (json!(false), false),
            (json!("true"), false),
        ] {
            let switch = on_orders(json!({"action": "thread-autopush", "on": said}));
            assert_eq!(
                Button::parse(&switch),
                fix(FixButton::AutoPush { pr: orders(), on })
            );
        }
        assert_eq!(
            Button::parse(&tell(json!({"do": "keep"}))),
            told(Tell::Keep)
        );
        assert_eq!(
            Button::parse(&tell(json!({"do": "throw"}))),
            told(Tell::Throw)
        );
        assert_eq!(
            Button::parse(&tell(json!({"do": "start"}))),
            told(Tell::Session(Ok(Told::Start)))
        );
        assert_eq!(
            Button::parse(&tell(
                json!({"do": "stop", "session": "0a1b", "name": "fix-orders"})
            )),
            told(Tell::Session(Ok(Told::Stop {
                session: "0a1b",
                name: "fix-orders"
            })))
        );
        // a session left out is empty: the owner asks which
        assert_eq!(
            Button::parse(&tell(json!({"do": "again"}))),
            told(Tell::Session(Ok(Told::Again {
                session: "",
                name: ""
            })))
        );
        // a word that is no way to tell carries the line its owner says
        assert_eq!(
            Button::parse(&tell(json!({"do": "nudge"}))),
            told(Tell::Session(Err(refused(
                "orders #7: nudge is not a way to tell"
            ))))
        );
    }

    #[test]
    fn a_press_of_the_review_queue_carries_its_pr_and_its_own_fields() {
        for (word, button) in [
            ("review-now", ReviewButton::Now(orders())),
            ("review-mine", ReviewButton::Now(orders())),
            ("quiet-move", ReviewButton::QuietMove(orders())),
            ("quiet-back", ReviewButton::QuietBack(orders())),
            ("review-stop", ReviewButton::Stop(orders())),
            ("review-close", ReviewButton::Close(orders())),
            ("review-pause", ReviewButton::Pause(orders())),
            ("review-resume", ReviewButton::Resume(orders())),
        ] {
            let press = on_orders(json!({"action": word}));
            assert_eq!(Button::parse(&press), review(button), "{word}");
        }
        let mark = on_orders(
            json!({"action": "mark-finding", "id": "F2", "mark": "left as is", "why": "by design"}),
        );
        assert_eq!(
            Button::parse(&mark),
            review(ReviewButton::MarkFinding {
                pr: orders(),
                id: "F2",
                mark: "left as is",
                why: "by design"
            })
        );
        let busy = on_orders(json!({"action": "review-busy", "how": "pause", "always": true}));
        assert_eq!(
            Button::parse(&busy),
            review(ReviewButton::Busy {
                pr: orders(),
                how: "pause",
                always: true
            })
        );
        let order = json!({"action": "queue-order", "order": ["orders#7", 3, "orders#3"], "moved": "orders#3"});
        assert_eq!(
            Button::parse(&order),
            review(ReviewButton::Order {
                keys: vec!["orders#7", "orders#3"],
                reset: false,
                moved: Some("orders#3")
            })
        );
        assert_eq!(
            Button::parse(&json!({"action": "queue-order", "reset": true})),
            review(ReviewButton::Order {
                keys: vec![],
                reset: true,
                moved: None
            })
        );
        let said_as_text = on_orders(json!({"action": "review-busy", "always": "true"}));
        assert_eq!(
            Button::parse(&said_as_text),
            review(ReviewButton::Busy {
                pr: orders(),
                how: "",
                always: false
            })
        );
        assert_eq!(
            Button::parse(&json!({"action": "queue-order", "reset": "true"})),
            review(ReviewButton::Order {
                keys: vec![],
                reset: false,
                moved: None
            })
        );
        assert_eq!(
            Button::parse(&json!({"action": "at-once", "queue": "team", "n": 3, "ack": true})),
            review(ReviewButton::AtOnce {
                queue: "team",
                n: Some(3),
                ack: true
            })
        );
        // a number that is no whole count is none: the owner says the range
        assert_eq!(
            Button::parse(&json!({"action": "at-once", "queue": "team", "n": "3"})),
            review(ReviewButton::AtOnce {
                queue: "team",
                n: None,
                ack: false
            })
        );
    }

    #[test]
    fn a_rebase_a_check_and_a_setting_carry_their_own_fields() {
        // a key stays as the page sent it, a PR or not
        assert_eq!(
            Button::parse(
                &json!({"action": "rebase-now", "prs": ["orders#007", "orders", 7], "ask": true})
            ),
            Some(Button::RebaseNow {
                keys: vec!["orders#007", "orders"],
                ask: true
            })
        );
        // a yes is a plain true, never a text, and a list is a list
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
            setting(SettingsButton::Interval {
                after: true,
                seconds: Some(300)
            })
        );
        // seconds that are no whole number are none: the owner says the field's rule
        for seconds in [json!(1.5), json!("300"), json!(null)] {
            assert_eq!(
                Button::parse(&json!({"action": "interval", "seconds": seconds})),
                setting(SettingsButton::Interval {
                    after: false,
                    seconds: None
                })
            );
        }
        assert_eq!(
            Button::parse(&json!({"action": "hours", "from": "09:00", "to": "17:30", "on": false})),
            setting(SettingsButton::Hours {
                from: "09:00",
                to: "17:30",
                on: Some(false)
            })
        );
        // a time left out is empty, and `on` left out is none
        assert_eq!(
            Button::parse(&json!({"action": "hours", "to": "18:00"})),
            setting(SettingsButton::Hours {
                from: "",
                to: "18:00",
                on: None
            })
        );
        assert_eq!(
            Button::parse(&json!({"action": "whats-new", "on": true})),
            setting(SettingsButton::WhatsNew { on: Some(true) })
        );
        assert_eq!(
            Button::parse(&json!({"action": "whats-new", "on": "yes"})),
            setting(SettingsButton::WhatsNew { on: None })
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
}
