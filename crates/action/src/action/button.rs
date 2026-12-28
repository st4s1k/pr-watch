use prw_types::binary::Binary;
use prw_types::AskFor;
use serde_json::Value;

use super::{Parsed, Steer};
use crate::wire::Args;
use prw_types::failure::usage;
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
        ask: AskFor,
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
    pub fn starts_check(&self) -> bool {
        matches!(self, Button::MergeAgain(_))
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
        if let Some(parsed) = Self::said_pr(word, rest, args) {
            return parsed;
        }
        if let Some(parsed) = FixButton::said(word, rest) {
            return parsed.map(Button::Fix);
        }
        if let Some(parsed) = ReviewButton::said(word, rest, args) {
            return parsed.map(Button::Review);
        }
        Err(Steer::how(word))
    }

    fn said_pr(word: ButtonWord, rest: &'a [&'a str], args: &Args) -> Option<Parsed<Button<'a>>> {
        Some(match word {
            ButtonWord::RebaseNow => Ok(Button::RebaseNow {
                keys: rest.to_vec(),
                ask: args.has("--ask"),
            }),
            ButtonWord::ConflictSolve => on_pr(word, rest).map(Button::ConflictSolve),
            ButtonWord::CheckRerun => match rest {
                [repo, pr, check] => {
                    PrKey::said(repo, pr).map(|pr| Button::CheckRerun { pr, check })
                }
                _ => Err(Steer::how(word)),
            },
            ButtonWord::CheckAgain => on_pr(word, rest).map(Button::CheckAgain),
            ButtonWord::MergeAgain => on_pr(word, rest).map(Button::MergeAgain),
            ButtonWord::PrStop => on_pr(word, rest).map(Button::PrStop),
            ButtonWord::PrResume => on_pr(word, rest).map(Button::PrResume),
            _ => return None,
        })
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

impl<'a> FixButton<'a> {
    fn said(word: ButtonWord, rest: &'a [&'a str]) -> Option<Parsed<FixButton<'a>>> {
        Some(match word {
            ButtonWord::ThreadSend => match rest {
                [repo, pr, ids @ ..] => PrKey::said(repo, pr).map(|pr| FixButton::Send {
                    pr,
                    ids: ids.to_vec(),
                }),
                _ => Err(Steer::how(word)),
            },
            ButtonWord::ThreadAutofix => {
                pr_toggle(word, rest).map(|(pr, on)| FixButton::AutoFix { pr, on })
            }
            ButtonWord::ThreadAutopush => {
                pr_toggle(word, rest).map(|(pr, on)| FixButton::AutoPush { pr, on })
            }
            ButtonWord::ThreadTell => Self::said_tell(word, rest),
            ButtonWord::PrPush => on_pr(word, rest).map(FixButton::Push),
            ButtonWord::PrReady => on_pr(word, rest).map(FixButton::MarkReady),
            _ => return None,
        })
    }

    fn said_tell(word: ButtonWord, rest: &'a [&'a str]) -> Parsed<FixButton<'a>> {
        match rest {
            [repo, pr, how @ ..] => Ok(FixButton::Tell {
                pr: PrKey::said(repo, pr)?,
                how: Tell::said(how).ok_or_else(|| Steer::how(word))?,
            }),
            _ => Err(Steer::how(word)),
        }
    }
}

impl<'a> ReviewButton<'a> {
    fn said(
        word: ButtonWord,
        rest: &'a [&'a str],
        args: &Args,
    ) -> Option<Parsed<ReviewButton<'a>>> {
        Some(match word {
            ButtonWord::PrAutoReview => {
                pr_toggle(word, rest).map(|(pr, on)| ReviewButton::AutoReview { pr, on })
            }
            ButtonWord::QuietMove => on_pr(word, rest).map(ReviewButton::QuietMove),
            ButtonWord::MarkFinding => match rest {
                [repo, pr, id, mark] => {
                    PrKey::said(repo, pr).map(|pr| Self::marked(pr, id, mark, ""))
                }
                [repo, pr, id, mark, why] => {
                    PrKey::said(repo, pr).map(|pr| Self::marked(pr, id, mark, why))
                }
                _ => Err(Steer::how(word)),
            },
            ButtonWord::ReviewClose => on_pr(word, rest).map(ReviewButton::Close),
            ButtonWord::ReviewPause => on_pr(word, rest).map(ReviewButton::Pause),
            ButtonWord::ReviewResume => on_pr(word, rest).map(|pr| ReviewButton::Resume {
                pr,
                force: args.has("--force"),
            }),
            ButtonWord::ReviewBusy => match rest {
                [repo, pr, how] => PrKey::said(repo, pr).map(|pr| ReviewButton::Busy {
                    pr,
                    how,
                    always: args.has("--always"),
                }),
                _ => Err(Steer::how(word)),
            },
            _ => return None,
        })
    }

    fn marked(pr: PrKey, id: &'a str, mark: &'a str, why: &'a str) -> ReviewButton<'a> {
        ReviewButton::MarkFinding { pr, id, mark, why }
    }
}

fn on_pr(word: ButtonWord, rest: &[&str]) -> Parsed<PrKey> {
    match rest {
        [repo, pr] => PrKey::said(repo, pr),
        _ => Err(Steer::how(word)),
    }
}

fn pr_toggle(word: ButtonWord, rest: &[&str]) -> Parsed<(PrKey, bool)> {
    match rest {
        [repo, pr, on] => Ok((
            PrKey::said(repo, pr)?,
            Button::on_off(on).ok_or_else(|| Steer::how(word))?,
        )),
        _ => Err(Steer::how(word)),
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
}

pub(super) fn text<'a>(request: &'a Value, field: &str) -> &'a str {
    request[field].as_str().unwrap_or_default()
}

pub(super) fn yes(request: &Value, field: &str) -> bool {
    request[field].as_bool() == Some(true)
}

#[cfg(test)]
#[path = "tests/button.rs"]
mod tests;
