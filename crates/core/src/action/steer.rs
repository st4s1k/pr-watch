use super::ButtonWord;
use crate::wire::{usage, Failure};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Steer {
    pub call: &'static str,
    pub does: &'static str,
}

impl Steer {
    const fn new(call: &'static str, does: &'static str) -> Result<Steer, &'static str> {
        Ok(Steer { call, does })
    }

    pub fn of(button: ButtonWord) -> Result<Steer, &'static str> {
        match button {
            ButtonWord::RebaseNow => Steer::new(
                "`prw press rebase-now <repo#n>... [--ask]`",
                "Rebase now on each PR named. With `--ask` it only says what it would do.",
            ),
            ButtonWord::ConflictSolve => Steer::new(
                "`prw press conflict-solve <repo> <pr>`",
                "Solve on a conflict's row: the conflict session starts.",
            ),
            ButtonWord::CheckRerun => Steer::new(
                "`prw press check-rerun <repo> <pr> <check>`",
                "Re-run on a failing check's row.",
            ),
            ButtonWord::CheckAgain => Steer::new(
                "`prw press check-again <repo> <pr>`",
                "Try the fix again on a check session's call.",
            ),
            ButtonWord::MergeAgain => Steer::new(
                "`prw press merge-again <repo> <pr>`",
                "Try the merge again on a merge that failed twice.",
            ),
            ButtonWord::ThreadSend => Steer::new(
                "`prw press thread-send <repo> <pr> [<id>...]`",
                "Send to my session: the ids named, or all the open work when none is.",
            ),
            ButtonWord::ThreadAutofix => Steer::new(
                "`prw press thread-autofix <repo> <pr> on|off`",
                "The card's own Auto-fix switch.",
            ),
            ButtonWord::ThreadAutopush => Steer::new(
                "`prw press thread-autopush <repo> <pr> on|off`",
                "The card's own Auto-push switch, which needs its Auto-fix on.",
            ),
            ButtonWord::ThreadTell => Steer::new(
                "`prw press thread-tell <repo> <pr> start | stop <session> | again <session> | keep | throw`",
                "The telling row: start the fix session now, stop telling the session told, tell it again, keep the checkout's unsaved changes or throw them away. `<session>` is the id of the session that holds the PR.",
            ),
            ButtonWord::PrPush => Steer::new(
                "`prw press pr-push <repo> <pr>`",
                "Push the staged fixes on GitHub now.",
            ),
            ButtonWord::PrReady => Steer::new(
                "`prw press pr-ready <repo> <pr>`",
                "Mark a draft PR ready for review on GitHub.",
            ),
            ButtonWord::ReviewNow => Steer::new(
                "`prw review-now <repo> <pr>`",
                "Review now on a teammate's PR: it is queued first, at any hour.",
            ),
            ButtonWord::ReviewMine => Steer::new(
                "`prw review-mine <repo> <pr>`",
                "Review now on your own PR: a private review.",
            ),
            ButtonWord::QuietMove => Steer::new(
                "`prw press quiet-move <repo> <pr>`",
                "Move to Quiet: a teammate's PR held by hand.",
            ),
            ButtonWord::QuietBack => Steer::new(
                "`prw press quiet-back <repo> <pr>`",
                "Back to Your turn: a PR held in Quiet is released.",
            ),
            ButtonWord::MarkFinding => Steer::new(
                "`prw press mark-finding <repo> <pr> <id> <mark> [<why>]`",
                "Your mark on a review's finding, and why you say so. The marks are \"done\", \"not relevant\", \"left as is\", \"pick:review\", \"pick:session\", and \"\" to open it again.",
            ),
            ButtonWord::ReviewStop => Steer::new(
                "`prw review-stop <repo> <pr>`",
                "Stop on a running pass: it ends now and does not start again by itself for this head.",
            ),
            ButtonWord::ReviewClose => Steer::new(
                "`prw press review-close <repo> <pr>`",
                "Close a finished pass's window.",
            ),
            ButtonWord::ReviewPause => Steer::new(
                "`prw press review-pause <repo> <pr>`",
                "Pause on a running pass.",
            ),
            ButtonWord::ReviewResume => Steer::new(
                "`prw press review-resume <repo> <pr>`",
                "Resume on a paused pass.",
            ),
            ButtonWord::ReviewBusy => Steer::new(
                "`prw press review-busy <repo> <pr> <how> [--always]`",
                "The busy question's answer: `pause`, `add` or `wait`. With `--always` it is kept for next time.",
            ),
            ButtonWord::QueueOrder => Steer::new(
                "`prw queue-order [<repo>#<pr> ... | --auto]`",
                "Your own order of the review queue. With `--auto` the order PR Watch picks.",
            ),
            ButtonWord::Run
            | ButtonWord::Status
            | ButtonWord::Shutdown
            | ButtonWord::PowerOn
            | ButtonWord::Reopen
            | ButtonWord::Quit => Err("a button of the app's header, with its own word of prw"),
            ButtonWord::RevealLog | ButtonWord::RevealLogs | ButtonWord::SupportBundle => {
                Err("it shows a file on your user's screen")
            }
            ButtonWord::TakeWatcher | ButtonWord::PauseNoteSeen => Err("it does nothing any more"),
            ButtonWord::EndRogue => Err(
                "it ends a session's window, and Stop and Resume wait for the topic session-no-end",
            ),
            ButtonWord::AtOnce
            | ButtonWord::Interval
            | ButtonWord::Hours
            | ButtonWord::WhatsNew => Err("a setting, not a card's move"),
        }
    }

    pub fn lines() -> String {
        ButtonWord::ALL
            .iter()
            .filter_map(|button| Steer::of(*button).ok())
            .map(|steer| format!("- {}: {}\n", steer.call, steer.does))
            .collect()
    }

    pub fn how(button: ButtonWord) -> Failure {
        match Steer::of(button) {
            Ok(steer) => usage(format!("usage: {}", steer.call.replace('`', ""))),
            Err(why) => usage(format!("{} is no card's button: {why}", button.as_str())),
        }
    }
}

#[cfg(test)]
#[path = "tests/steer.rs"]
mod tests;
