use prw_types::binary::Binary;
use serde_json::Value;

use super::{Parsed, Steer};
use crate::wire::Args;
use prw_types::failure::{refused, usage};
use prw_types::prkey::PrKey;

prw_types::worded! {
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
        ProviderNoteSeen = "provider-note-seen",
        MigrationPlusDismiss = "migration-plus-dismiss",
        EndRogue = "end-rogue",
        SessionEnd = "session-end",
        ThreadSend = "thread-send",
        ThreadAutofix = "thread-autofix",
        ThreadAutopush = "thread-autopush",
        ThreadTell = "thread-tell",
        PrPush = "pr-push",
        PrReady = "pr-ready",
        PrStop = "pr-stop",
        PrResume = "pr-resume",
        PrReviewers = "pr-reviewers",
        ReviewNow = "review-now",
        PrAutoReview = "pr-auto-review",
        ReviewMine = "review-mine",
        QuietMove = "quiet-move",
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
    pub const REVIEW_STOP_MINE: &'static str = "Its session closes; nothing of it was on GitHub. Review now on My PRs starts a new private review.";
    pub const REVIEW_STOP_THEIRS: &'static str = "Its session closes, its claim and its lock come off. Nothing starts by itself. Resume on its card goes on in the same conversation while the head is the same. A new push gets a new pass.";
    pub const TICKET_STOP_ONE: &'static str =
        "Its session ends. Its branch, worktree and plan stay.";
    pub const TICKET_STOP_MANY: &'static str =
        "The subtask that runs ends its session. The ones waiting are dropped and never start. Branches, worktrees and plans stay.";
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoopButton {
    Run,
    Status,
    Shutdown,
    PowerOn,
    Reopen,
}

impl LoopButton {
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

#[derive(Debug, PartialEq, Eq)]
pub enum FixButton<'a> {
    Send { pr: PrKey, ids: Vec<&'a str> },
    AutoFix { pr: PrKey, on: bool },
    AutoPush { pr: PrKey, on: bool },
    Tell { pr: PrKey, how: Tell<'a> },
    Push(PrKey),
    MarkReady(PrKey),
}

#[derive(Debug, PartialEq, Eq)]
pub enum Tell<'a> {
    Keep,
    Throw,
    Session(Parsed<Told<'a>>),
}

#[derive(Debug, PartialEq, Eq)]
pub enum Told<'a> {
    Start,
    Stop { session: &'a str, name: &'a str },
    Again { session: &'a str, name: &'a str },
}

#[derive(Debug, PartialEq, Eq)]
pub enum ReviewButton<'a> {
    Now {
        pr: PrKey,
        auto: bool,
    },
    AutoReview {
        pr: PrKey,
        on: bool,
    },
    QuietMove(PrKey),
    MarkFinding {
        pr: PrKey,
        id: &'a str,
        mark: &'a str,
        why: &'a str,
    },
    Stop(PrKey),
    Close(PrKey),
    Pause(PrKey),
    Resume {
        pr: PrKey,
        force: bool,
    },
    Busy {
        pr: PrKey,
        how: &'a str,
        always: bool,
    },
    Order {
        keys: Vec<&'a str>,
        reset: bool,
        moved: Option<&'a str>,
    },
    Move {
        key: &'a str,
        dir: &'a str,
    },
    AtOnce {
        queue: &'a str,
        n: Option<u64>,
        ack: bool,
    },
}

impl<'a> ReviewButton<'a> {
    fn now(pr: PrKey, auto: bool) -> Self {
        ReviewButton::Now { pr, auto }
    }

    fn queue_order(request: &'a Value) -> Self {
        if let Some(key) = request["key"].as_str() {
            return ReviewButton::Move {
                key,
                dir: text(request, "dir"),
            };
        }
        ReviewButton::Order {
            keys: texts(request, "order").collect(),
            reset: yes(request, "reset"),
            moved: request["moved"].as_str(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsButton<'a> {
    Interval {
        after: bool,
        seconds: Option<i64>,
    },
    Hours {
        from: &'a str,
        to: &'a str,
        on: Option<bool>,
    },
    WhatsNew {
        on: Option<bool>,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub enum Button<'a> {
    Loop(LoopButton),
    Quit,
    RevealLog(&'a str),
    RevealLogs,
    SupportBundle,
    RebaseNow {
        keys: Vec<&'a str>,
        ask: bool,
    },
    ConflictSolve(PrKey),
    CheckRerun {
        pr: PrKey,
        check: &'a str,
    },
    CheckAgain(PrKey),
    MergeAgain(PrKey),
    TakeWatcher,
    PauseNoteSeen,
    ProviderNoteSeen,
    MigrationPlusDismiss,
    EndRogue(&'a str),
    SessionEnd(&'a str),
    PrStop(PrKey),
    PrResume(PrKey),
    PrReviewers {
        pr: PrKey,
        add: Vec<&'a str>,
        remove: Vec<&'a str>,
    },
    Fix(FixButton<'a>),
    Review(ReviewButton<'a>),
    Settings(SettingsButton<'a>),
}

impl<'a> Button<'a> {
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
            ButtonWord::ProviderNoteSeen => Button::ProviderNoteSeen,
            ButtonWord::MigrationPlusDismiss => Button::MigrationPlusDismiss,
            ButtonWord::EndRogue => Button::EndRogue(
                request["tmux"]
                    .as_str()
                    .unwrap_or_else(|| text(request, "id")),
            ),
            ButtonWord::SessionEnd => Button::SessionEnd(text(request, "id")),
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
            ButtonWord::PrStop => Button::PrStop(pr()),
            ButtonWord::PrResume => Button::PrResume(pr()),
            ButtonWord::PrReviewers => Button::PrReviewers {
                pr: pr(),
                add: texts(request, "add").collect(),
                remove: texts(request, "remove").collect(),
            },
            ButtonWord::ReviewNow | ButtonWord::ReviewMine => {
                Button::Review(ReviewButton::now(pr(), yes(request, "auto")))
            }
            ButtonWord::PrAutoReview => Button::Review(ReviewButton::AutoReview {
                pr: pr(),
                on: yes(request, "on"),
            }),
            ButtonWord::QuietMove => Button::Review(ReviewButton::QuietMove(pr())),
            ButtonWord::MarkFinding => Button::Review(ReviewButton::MarkFinding {
                pr: pr(),
                id: text(request, "id"),
                mark: text(request, "mark"),
                why: text(request, "why"),
            }),
            ButtonWord::ReviewStop => Button::Review(ReviewButton::Stop(pr())),
            ButtonWord::ReviewClose => Button::Review(ReviewButton::Close(pr())),
            ButtonWord::ReviewPause => Button::Review(ReviewButton::Pause(pr())),
            ButtonWord::ReviewResume => Button::Review(ReviewButton::Resume {
                pr: pr(),
                force: yes(request, "force"),
            }),
            ButtonWord::ReviewBusy => Button::Review(ReviewButton::Busy {
                pr: pr(),
                how: text(request, "how"),
                always: yes(request, "always"),
            }),
            ButtonWord::QueueOrder => Button::Review(ReviewButton::queue_order(request)),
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
                "usage: {} press <button> ...\n{}",
                Binary::name(),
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
            ButtonWord::PrAutoReview => match rest {
                [repo, pr, on] => Ok(Button::Review(ReviewButton::AutoReview {
                    pr: PrKey::said(repo, pr)?,
                    on: Self::on_off(on).ok_or_else(wrong)?,
                })),
                _ => Err(wrong()),
            },
            ButtonWord::PrPush => Ok(Button::Fix(FixButton::Push(on_pr()?))),
            ButtonWord::PrReady => Ok(Button::Fix(FixButton::MarkReady(on_pr()?))),
            ButtonWord::PrStop => Ok(Button::PrStop(on_pr()?)),
            ButtonWord::PrResume => Ok(Button::PrResume(on_pr()?)),
            ButtonWord::QuietMove => Ok(Button::Review(ReviewButton::QuietMove(on_pr()?))),
            ButtonWord::MarkFinding => match rest {
                [repo, pr, id, mark] => Ok(Self::marked(PrKey::said(repo, pr)?, id, mark, "")),
                [repo, pr, id, mark, why] => {
                    Ok(Self::marked(PrKey::said(repo, pr)?, id, mark, why))
                }
                _ => Err(wrong()),
            },
            ButtonWord::ReviewClose => Ok(Button::Review(ReviewButton::Close(on_pr()?))),
            ButtonWord::ReviewPause => Ok(Button::Review(ReviewButton::Pause(on_pr()?))),
            ButtonWord::ReviewResume => Ok(Button::Review(ReviewButton::Resume {
                pr: on_pr()?,
                force: args.has("--force"),
            })),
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
            | ButtonWord::ProviderNoteSeen
            | ButtonWord::MigrationPlusDismiss
            | ButtonWord::EndRogue
            | ButtonWord::SessionEnd
            | ButtonWord::ReviewNow
            | ButtonWord::ReviewMine
            | ButtonWord::ReviewStop
            | ButtonWord::QueueOrder
            | ButtonWord::AtOnce
            | ButtonWord::Interval
            | ButtonWord::Hours
            | ButtonWord::WhatsNew
            | ButtonWord::PrReviewers => Err(wrong()),
        }
    }

    pub fn switch(&self) -> Option<(&'static str, &PrKey, bool)> {
        let (_, id, pr, on) = self.toggle()?;
        Some((id, pr, on))
    }

    pub fn undo(&self) -> Option<String> {
        let (word, _, pr, on) = self.toggle()?;
        Some(format!(
            "press {} {} {} {}",
            word.as_str(),
            pr.repo(),
            pr.number(),
            Self::on_word(!on)
        ))
    }

    fn toggle(&self) -> Option<(ButtonWord, &'static str, &PrKey, bool)> {
        let Button::Fix(button) = self else {
            return None;
        };
        match button {
            FixButton::AutoFix { pr, on } => Some((ButtonWord::ThreadAutofix, "auto-fix", pr, *on)),
            FixButton::AutoPush { pr, on } => {
                Some((ButtonWord::ThreadAutopush, "auto-push", pr, *on))
            }
            FixButton::Send { .. }
            | FixButton::Tell { .. }
            | FixButton::Push(_)
            | FixButton::MarkReady(_) => None,
        }
    }

    fn marked(pr: PrKey, id: &'a str, mark: &'a str, why: &'a str) -> Button<'a> {
        Button::Review(ReviewButton::MarkFinding { pr, id, mark, why })
    }

    pub fn on_word(on: bool) -> &'static str {
        if on {
            "on"
        } else {
            "off"
        }
    }

    pub(super) fn on_off(word: &str) -> Option<bool> {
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

pub(super) fn text<'a>(request: &'a Value, field: &str) -> &'a str {
    request[field].as_str().unwrap_or_default()
}

fn texts<'a>(request: &'a Value, field: &str) -> impl Iterator<Item = &'a str> {
    request[field]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

pub(super) fn yes(request: &Value, field: &str) -> bool {
    request[field].as_bool() == Some(true)
}

#[cfg(test)]
#[path = "tests/button.rs"]
mod tests;
