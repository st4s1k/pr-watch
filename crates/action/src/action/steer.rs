use super::{ButtonWord, TicketWord};
use prw_types::failure::{usage, Failure};
use std::fmt::Write as _;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Steer {
    pub call: &'static str,
    pub does: &'static str,
}

impl Steer {
    const fn new(call: &'static str, does: &'static str) -> Steer {
        Steer { call, does }
    }

    pub fn of(button: ButtonWord) -> Result<Steer, &'static str> {
        if let Some(steer) = Self::fix_button(button)
            .or_else(|| Self::pr_button(button))
            .or_else(|| Self::review_button(button))
        {
            return Ok(steer);
        }
        Err(Self::not_card_button(button))
    }

    fn fix_button(button: ButtonWord) -> Option<Steer> {
        match button {
            ButtonWord::RebaseNow => Some(Steer::new(
                "`ticket-workflow press rebase-now <repo#n>... [--ask]`",
                "Rebase now on each PR named. With `--ask` it only says what it would do.",
            )),
            ButtonWord::ConflictSolve => Some(Steer::new(
                "`ticket-workflow press conflict-solve <repo> <pr>`",
                "Solve on a conflict's row: the conflict session starts.",
            )),
            ButtonWord::CheckRerun => Some(Steer::new(
                "`ticket-workflow press check-rerun <repo> <pr> <check>`",
                "Re-run on a failing check's row.",
            )),
            ButtonWord::CheckAgain => Some(Steer::new(
                "`ticket-workflow press check-again <repo> <pr>`",
                "Try the fix again on a check session's call.",
            )),
            ButtonWord::MergeAgain => Some(Steer::new(
                "`ticket-workflow press merge-again <repo> <pr>`",
                "Try the merge again on a merge that failed twice.",
            )),
            ButtonWord::ThreadSend => Some(Steer::new(
                "`ticket-workflow press thread-send <repo> <pr> [<id>...]`",
                "Send to my session: the ids named, or all the open work when none is.",
            )),
            ButtonWord::ThreadAutofix => Some(Steer::new(
                "`ticket-workflow press thread-autofix <repo> <pr> on|off`",
                "The card's own Auto-fix switch.",
            )),
            ButtonWord::ThreadAutopush => Some(Steer::new(
                "`ticket-workflow press thread-autopush <repo> <pr> on|off`",
                "The card's own Auto-push switch, which needs its Auto-fix on.",
            )),
            ButtonWord::ThreadTell => Some(Steer::new(
                "`ticket-workflow press thread-tell <repo> <pr> start | stop <session> | again <session> | keep | throw`",
                "The telling row: start the fix session now, stop telling the session told, tell it again, keep the checkout's unsaved changes or throw them away. `<session>` is the id of the session that holds the PR.",
            )),
            _ => None,
        }
    }

    fn pr_button(button: ButtonWord) -> Option<Steer> {
        match button {
            ButtonWord::PrPush => Some(Steer::new(
                "`ticket-workflow press pr-push <repo> <pr>`",
                "Push the staged fixes on GitHub now.",
            )),
            ButtonWord::PrReady => Some(Steer::new(
                "`ticket-workflow press pr-ready <repo> <pr>`",
                "Mark a draft PR ready for review on GitHub.",
            )),
            ButtonWord::PrStop => Some(Steer::new(
                "`ticket-workflow press pr-stop <repo> <pr>`",
                "Stop a PR's running fix, conflict, check or rework session and hold the PR in Stopped.",
            )),
            ButtonWord::PrResume => Some(Steer::new(
                "`ticket-workflow press pr-resume <repo> <pr>`",
                "Resume a Stopped PR back to the state it left and restart its session.",
            )),
            ButtonWord::PrAutoReview => Some(Steer::new(
                "`ticket-workflow press pr-auto-review <repo> <pr> on|off`",
                "The PR's own Auto review switch in Detail.",
            )),
            ButtonWord::QuietMove => Some(Steer::new(
                "`ticket-workflow press quiet-move <repo> <pr>`",
                "Move to Not reviewed: a teammate's PR held by hand until GitHub asks you again.",
            )),
            _ => None,
        }
    }

    fn review_button(button: ButtonWord) -> Option<Steer> {
        match button {
            ButtonWord::ReviewNow => Some(Steer::new(
                "`ticket-workflow review-now <repo> <pr> [--auto]`",
                "Review now on a teammate's PR: it is queued first, at any hour. With `--auto` the PR's Auto review switch turns on too.",
            )),
            ButtonWord::ReviewMine => Some(Steer::new(
                "`ticket-workflow review-mine <repo> <pr>`",
                "Review now on your own PR: a private review.",
            )),
            ButtonWord::MarkFinding => Some(Steer::new(
                "`ticket-workflow press mark-finding <repo> <pr> <id> <mark> [<why>]`",
                "Your mark on a review's finding, and why you say so. The marks are \"done\", \"not relevant\", \"left as is\", \"pick:review\", \"pick:session\", and \"\" to open it again.",
            )),
            ButtonWord::ReviewStop => Some(Steer::new(
                "`ticket-workflow review-stop <repo> <pr>`",
                "Stop on a running pass: it ends now and does not start again by itself for this head.",
            )),
            ButtonWord::ReviewClose => Some(Steer::new(
                "`ticket-workflow press review-close <repo> <pr>`",
                "Close a finished pass's window.",
            )),
            ButtonWord::ReviewPause => Some(Steer::new(
                "`ticket-workflow press review-pause <repo> <pr>`",
                "Pause on a running pass.",
            )),
            ButtonWord::ReviewResume => Some(Steer::new(
                "`ticket-workflow press review-resume <repo> <pr>`",
                "Resume on a paused pass.",
            )),
            ButtonWord::ReviewBusy => Some(Steer::new(
                "`ticket-workflow press review-busy <repo> <pr> <how> [--always]`",
                "The busy question's answer: `pause`, `add` or `wait`. With `--always` it is kept for next time.",
            )),
            ButtonWord::QueueOrder => Some(Steer::new(
                "`ticket-workflow queue-order [<repo>#<pr> ... | --auto]`",
                "Your own order of the review queue. With `--auto` the order PR Watch picks.",
            )),
            _ => None,
        }
    }

    fn not_card_button(button: ButtonWord) -> &'static str {
        match button {
            ButtonWord::Run
            | ButtonWord::Status
            | ButtonWord::Shutdown
            | ButtonWord::PowerOn
            | ButtonWord::Reopen
            | ButtonWord::Quit => "a button of the app's header, with its own word of prw",
            ButtonWord::RevealLog | ButtonWord::RevealLogs | ButtonWord::SupportBundle => {
                "it shows a file on your user's screen"
            }
            ButtonWord::TakeWatcher | ButtonWord::PauseNoteSeen => "it does nothing any more",
            ButtonWord::ProviderNoteSeen | ButtonWord::MigrationPlusDismiss => {
                "a notice, not a card's move"
            }
            ButtonWord::PrReviewers => {
                "`ticket-workflow pr-edit` adds and takes off reviewers from a session"
            }
            ButtonWord::EndRogue => {
                "it ends a session's window, and Stop and Resume wait for the topic session-no-end"
            }
            ButtonWord::SessionEnd => {
                "it closes an already finished or standalone session from the Sessions sheet"
            }
            ButtonWord::AtOnce
            | ButtonWord::Interval
            | ButtonWord::Hours
            | ButtonWord::WhatsNew => "a setting, not a card's move",
            _ => unreachable!("handled by button tables"),
        }
    }

    pub fn ticket(word: TicketWord) -> Result<Steer, &'static str> {
        match word {
            TicketWord::Start => Ok(Steer::new(
                "`ticket-workflow press start <KEY> [on|off]`",
                "Start on a ticket's row: PR Watch's session plans it. `on` or `off` is Start's own Fully automatic choice; with neither the ticket follows the top switch.",
            ),),
            TicketWord::Build => Ok(Steer::new(
                "`ticket-workflow press build <KEY>`",
                "Build it on a plan that is ready: the plan's session goes on as the build.",
            ),),
            TicketWord::Mine => Ok(Steer::new(
                "`ticket-workflow press mine <KEY>`",
                "Start in my session: your user's own session opens on the ticket.",
            ),),
            TicketWord::Unblock => Ok(Steer::new(
                "`ticket-workflow press unblock <KEY>`",
                "Unblock: clears the ticket's Flagged mark in Jira and moves it out of Blocked to To Do.",
            ),),
            TicketWord::Auto => Ok(Steer::new(
                "`ticket-workflow press auto <KEY> on|off`",
                "The row's Fully automatic switch, for the ticket's open PRs and the ones that come.",
            ),),
            TicketWord::JiraMove => Ok(Steer::new(
                "`ticket-workflow press jiramove <KEY> <point> yes|no`",
                "Move or Not now on the row's Jira move question. `<point>` is the row's `jira.ask.point`.",
            ),),
            TicketWord::Answer => Ok(Steer::new(
                "`ticket-workflow press answer <KEY> \"<text>\"`",
                "Send under the question the ticket's session asks.",
            ),),
            TicketWord::Mark => Ok(Steer::new(
                "`ticket-workflow press mark <KEY> <n> accept | clear | answer \"<text>\"`",
                "A mark on question `<n>` of a round, counted from 0: accept its recommended answer, clear the mark, or give your user's own answer. The round goes to the session once every question has a mark.",
            ),),
            TicketWord::Choose => Ok(Steer::new(
                "`ticket-workflow press choose <KEY> <id> <question> <choice>`",
                "A choice of the dialog open in the session's window: the dialog's `id`, the question's `n` and the choice's place, counted from 0.",
            ),),
            TicketWord::Unclaim => Ok(Steer::new(
                "`ticket-workflow unclaim-ticket <KEY>`",
                "Give back: your user's claim on the ticket goes.",
            ),),
            TicketWord::Decision => Ok(Steer::new(
                "`ticket-workflow decision <KEY> \"<decision>\" [--link <url>]`",
                "Add a decision to the ticket's story.",
            ),),
            TicketWord::Stop | TicketWord::Resume => {
                Err("Stop and Resume wait for the topic session-no-end")
            }
            TicketWord::CommentSeen => Err(
                "it marks a new comment as seen by your user, and opening the ticket's chat does the same",
            ),
            TicketWord::Steps => Err(
                "it ticks a step, hands a step to the other owner or presses Done, and only your user does that in the window",
            ),
            TicketWord::Question => Ok(Steer::new(
                "`ticket-workflow press question <KEY> <id> \"<answer>\" [<link>]`",
                "Your user's answer to the ticket's question `<id>`, decided in the chat: the asking session hears it. The link to where it was decided is optional.",
            ),),
            TicketWord::QuestionDismiss => Ok(Steer::new(
                "`ticket-workflow press question-dismiss <KEY> <id>`",
                "Dismiss a note or question `<id>` without waking a session.",
            ),),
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
