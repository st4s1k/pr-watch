use super::{ButtonWord, TicketWord};
use crate::wire::{usage, Failure};
use std::fmt::Write as _;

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

    pub fn ticket(word: TicketWord) -> Result<Steer, &'static str> {
        match word {
            TicketWord::Start => Steer::new(
                "`prw press start <KEY> [on|off]`",
                "Start on a ticket's row: PR Watch's session plans it. `on` or `off` is Start's own Fully automatic choice; with neither the ticket follows the top switch.",
            ),
            TicketWord::Build => Steer::new(
                "`prw press build <KEY>`",
                "Build it on a plan that is ready: the plan's session goes on as the build.",
            ),
            TicketWord::Mine => Steer::new(
                "`prw press mine <KEY>`",
                "Start in my session: your user's own session opens on the ticket.",
            ),
            TicketWord::Auto => Steer::new(
                "`prw press auto <KEY> on|off`",
                "The row's Fully automatic switch, for the ticket's open PRs and the ones that come.",
            ),
            TicketWord::JiraMove => Steer::new(
                "`prw press jiramove <KEY> <point> yes|no`",
                "Move or Not now on the row's Jira move question. `<point>` is the row's `jira.ask.point`.",
            ),
            TicketWord::Answer => Steer::new(
                "`prw press answer <KEY> \"<text>\"`",
                "Send under the question the ticket's session asks.",
            ),
            TicketWord::Mark => Steer::new(
                "`prw press mark <KEY> <n> accept | clear | answer \"<text>\"`",
                "A mark on question `<n>` of a round, counted from 0: accept its recommended answer, clear the mark, or give your user's own answer. The round goes to the session once every question has a mark.",
            ),
            TicketWord::Choose => Steer::new(
                "`prw press choose <KEY> <id> <question> <choice>`",
                "A choice of the dialog open in the session's window: the dialog's `id`, the question's `n` and the choice's place, counted from 0.",
            ),
            TicketWord::Unclaim => Steer::new(
                "`prw unclaim-ticket <KEY>`",
                "Give back: your user's claim on the ticket goes.",
            ),
            TicketWord::Decision => Steer::new(
                "`prw decision <KEY> \"<decision>\" [--link <url>]`",
                "Add a decision to the ticket's story.",
            ),
            TicketWord::Stop | TicketWord::Resume => {
                Err("Stop and Resume wait for the topic session-no-end")
            }
            TicketWord::CommentSeen => Err(
                "it marks a new comment as seen by your user, and opening the ticket's chat does the same",
            ),
            TicketWord::Question => Steer::new(
                "`prw press question <KEY> <id> \"<answer>\" [<link>]`",
                "Your user's answer to the ticket's question `<id>`, decided in the chat: the asking session hears it. The link to where it was decided is optional.",
            ),
        }
    }

    pub fn lines() -> String {
        ButtonWord::ALL
            .iter()
            .map(|button| Steer::of(*button))
            .chain(TicketWord::ALL.iter().map(|word| Steer::ticket(*word)))
            .filter_map(Result::ok)
            .fold(String::new(), |mut out, steer| {
                let _ = writeln!(out, "- {}: {}", steer.call, steer.does);
                out
            })
    }

    pub fn how(button: ButtonWord) -> Failure {
        Self::wrong_shape(Self::of(button), button.as_str(), "card's button")
    }

    pub fn how_ticket(word: TicketWord) -> Failure {
        Self::wrong_shape(Self::ticket(word), word.as_str(), "press of a ticket's row")
    }

    fn wrong_shape(row: Result<Steer, &str>, word: &str, kind: &str) -> Failure {
        match row {
            Ok(steer) => usage(format!("usage: {}", steer.call.replace('`', ""))),
            Err(why) => usage(format!("{word} is no {kind}: {why}")),
        }
    }
}

#[cfg(test)]
#[path = "tests/steer.rs"]
mod tests;
