//! The buttons of the page: `POST /api/action {"action": <word>, ...}`. One closed set, written once (`ButtonWord`).
//! A press is parsed once, here, into a `Button`, and prw-serve does each button in one `match`.
//! A button carries its PR and its own fields, so no owner reads the request.
//! The switches, `<id>-on`, `<id>-off` and `repo-<id>-on|off`, are an open set of the settings.
use serde_json::Value;

use super::{Parsed, Steer};
use crate::prkey::PrKey;
use crate::wire::{refused, usage, Args};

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
        CheckAgain = "check-again",
        MergeAgain = "merge-again",
        TakeWatcher = "take-watcher",
        PauseNoteSeen = "pause-note-seen",
        EndRogue = "end-rogue",
        ThreadSend = "thread-send",
        ThreadAutofix = "thread-autofix",
        ThreadAutopush = "thread-autopush",
        ThreadTell = "thread-tell",
        PrPush = "pr-push",
        PrReady = "pr-ready",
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

impl ButtonWord {
    /// What Stop asks before it ends a private review of your own PR: what goes and what stays.
    pub const REVIEW_STOP_MINE: &'static str = "Its session closes; nothing of it was on GitHub. Review now on My PRs starts a new private review.";
    /// What Stop asks before it ends a review of someone else's PR.
    pub const REVIEW_STOP_THEIRS: &'static str = "Its session closes, its claim and its lock come off. It is not tried again by itself: its next event, or Review now on its card, starts a new pass.";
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
    Push(PrKey),
    MarkReady(PrKey),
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
    /// Try the fix again on a check session's call.
    CheckAgain(PrKey),
    /// Try the merge again on a merge refused twice.
    MergeAgain(PrKey),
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
            ButtonWord::CheckAgain => Button::CheckAgain(pr()),
            ButtonWord::MergeAgain => Button::MergeAgain(pr()),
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
            ButtonWord::PrPush => Button::Fix(FixButton::Push(pr())),
            ButtonWord::PrReady => Button::Fix(FixButton::MarkReady(pr())),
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

    pub fn said(rest: &'a [&'a str], args: &Args) -> Parsed<Button<'a>> {
        let word = rest.first().and_then(|first| ButtonWord::parse(first));
        let (Some(word), Some(rest)) = (word, rest.get(1..)) else {
            return Err(usage(format!(
                "usage: prw press <button> ...\n{}",
                Steer::lines().trim_end()
            )));
        };
        let wrong = || Steer::how(word);
        let on_pr = || match rest {
            [repo, pr] => PrKey::said(repo, pr),
            _ => Err(wrong()),
        };
        match word {
            ButtonWord::RebaseNow => Ok(Button::RebaseNow {
                keys: rest.to_vec(),
                ask: args.has("--ask"),
            }),
            ButtonWord::ConflictSolve => Ok(Button::ConflictSolve(on_pr()?)),
            ButtonWord::CheckRerun => match rest {
                [repo, pr, check] => Ok(Button::CheckRerun {
                    pr: PrKey::said(repo, pr)?,
                    check,
                }),
                _ => Err(wrong()),
            },
            ButtonWord::CheckAgain => Ok(Button::CheckAgain(on_pr()?)),
            ButtonWord::MergeAgain => Ok(Button::MergeAgain(on_pr()?)),
            ButtonWord::ThreadSend => match rest {
                [repo, pr, ids @ ..] => Ok(Button::Fix(FixButton::Send {
                    pr: PrKey::said(repo, pr)?,
                    ids: ids.to_vec(),
                })),
                _ => Err(wrong()),
            },
            ButtonWord::ThreadAutofix => match rest {
                [repo, pr, on] => Ok(Button::Fix(FixButton::AutoFix {
                    pr: PrKey::said(repo, pr)?,
                    on: Self::on_off(on).ok_or_else(wrong)?,
                })),
                _ => Err(wrong()),
            },
            ButtonWord::ThreadAutopush => match rest {
                [repo, pr, on] => Ok(Button::Fix(FixButton::AutoPush {
                    pr: PrKey::said(repo, pr)?,
                    on: Self::on_off(on).ok_or_else(wrong)?,
                })),
                _ => Err(wrong()),
            },
            ButtonWord::ThreadTell => match rest {
                [repo, pr, how @ ..] => Ok(Button::Fix(FixButton::Tell {
                    pr: PrKey::said(repo, pr)?,
                    how: Tell::said(how).ok_or_else(wrong)?,
                })),
                _ => Err(wrong()),
            },
            ButtonWord::PrPush => Ok(Button::Fix(FixButton::Push(on_pr()?))),
            ButtonWord::PrReady => Ok(Button::Fix(FixButton::MarkReady(on_pr()?))),
            ButtonWord::QuietMove => Ok(Button::Review(ReviewButton::QuietMove(on_pr()?))),
            ButtonWord::QuietBack => Ok(Button::Review(ReviewButton::QuietBack(on_pr()?))),
            ButtonWord::MarkFinding => match rest {
                [repo, pr, id, mark] => Ok(Self::marked(PrKey::said(repo, pr)?, id, mark, "")),
                [repo, pr, id, mark, why] => {
                    Ok(Self::marked(PrKey::said(repo, pr)?, id, mark, why))
                }
                _ => Err(wrong()),
            },
            ButtonWord::ReviewClose => Ok(Button::Review(ReviewButton::Close(on_pr()?))),
            ButtonWord::ReviewPause => Ok(Button::Review(ReviewButton::Pause(on_pr()?))),
            ButtonWord::ReviewResume => Ok(Button::Review(ReviewButton::Resume(on_pr()?))),
            ButtonWord::ReviewBusy => match rest {
                [repo, pr, how] => Ok(Button::Review(ReviewButton::Busy {
                    pr: PrKey::said(repo, pr)?,
                    how,
                    always: args.has("--always"),
                })),
                _ => Err(wrong()),
            },
            ButtonWord::Run
            | ButtonWord::Status
            | ButtonWord::Shutdown
            | ButtonWord::PowerOn
            | ButtonWord::Reopen
            | ButtonWord::Quit
            | ButtonWord::RevealLog
            | ButtonWord::RevealLogs
            | ButtonWord::SupportBundle
            | ButtonWord::TakeWatcher
            | ButtonWord::PauseNoteSeen
            | ButtonWord::EndRogue
            | ButtonWord::ReviewNow
            | ButtonWord::ReviewMine
            | ButtonWord::ReviewStop
            | ButtonWord::QueueOrder
            | ButtonWord::AtOnce
            | ButtonWord::Interval
            | ButtonWord::Hours
            | ButtonWord::WhatsNew => Err(wrong()),
        }
    }

    fn marked(pr: PrKey, id: &'a str, mark: &'a str, why: &'a str) -> Button<'a> {
        Button::Review(ReviewButton::MarkFinding { pr, id, mark, why })
    }

    fn on_off(word: &str) -> Option<bool> {
        match word {
            "on" => Some(true),
            "off" => Some(false),
            _ => None,
        }
    }
}

impl<'a> Tell<'a> {
    fn said(how: &'a [&'a str]) -> Option<Tell<'a>> {
        match how {
            ["keep"] => Some(Tell::Keep),
            ["throw"] => Some(Tell::Throw),
            ["start"] => Some(Tell::Session(Ok(Told::Start))),
            ["stop", session] => Some(Tell::Session(Ok(Told::Stop { session, name: "" }))),
            ["again", session] => Some(Tell::Session(Ok(Told::Again { session, name: "" }))),
            _ => None,
        }
    }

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
#[path = "tests/button.rs"]
mod tests;
