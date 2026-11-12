//! The buttons of the page: `POST /api/action {"action": <word>, ...}`. One closed set, written once (`ButtonWord`).
//! A press is parsed once, here, into a `Button`, and prw-serve does each button in one `match`.
//! A button carries what the server itself reads from the request: a log's name, a PR, a window. The fields its
//! owner reads (of a fix, a review, a rebase, a check or a setting) stay in the request.
//! Ten of the words are words of `prw` too (`Word`): `prw` says them to the running server or to the same owner.
//! The switches, `<id>-on`, `<id>-off` and `repo-<id>-on|off`, are an open set of the settings.
use serde_json::Value;

use crate::prkey::PrKey;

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

/// A button of the header that the check loop answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoopButton {
    Status,
    Shutdown,
    PowerOn,
    Reopen,
}

/// A press on a card of the fix session: Send, the Auto-fix and Auto-push switches, and Tell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FixButton {
    Send,
    AutoFix,
    AutoPush,
    Tell,
}

/// A press of the review queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewButton {
    /// Review now, on a teammate's PR and on your own.
    Now,
    QuietMove,
    QuietBack,
    MarkFinding,
    Stop,
    Close,
    Pause,
    Resume,
    /// The busy question's answer.
    Busy,
    Order,
    AtOnce,
}

/// A button of Settings that is no switch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsButton {
    Interval,
    Hours,
    WhatsNew,
}

/// One press of a button of the page, parsed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Button<'a> {
    /// Check now.
    Run,
    Loop(LoopButton),
    Quit,
    /// One log's file, by the log's name.
    RevealLog(&'a str),
    RevealLogs,
    SupportBundle,
    RebaseNow,
    /// Solve on a conflict's row. A PR left out is repo "" and number 0: its owner says it is not yours.
    ConflictSolve(PrKey),
    CheckRerun,
    /// A word of the LaunchAgent's watcher, which prw serve replaced: no other copy of the watcher runs.
    TakeWatcher,
    /// The other one: no pause from before waits to be seen.
    PauseNoteSeen,
    /// End it on a host no live record knows, by its window.
    EndRogue(&'a str),
    Fix(FixButton),
    Review(ReviewButton),
    Settings(SettingsButton),
}

impl<'a> Button<'a> {
    /// The button `request` presses. None for a word that is not one of the page's buttons: the caller reports
    /// it once.
    pub fn parse(request: &'a Value) -> Option<Button<'a>> {
        Some(match ButtonWord::parse(text(request, "action"))? {
            ButtonWord::Run => Button::Run,
            ButtonWord::Status => Button::Loop(LoopButton::Status),
            ButtonWord::Shutdown => Button::Loop(LoopButton::Shutdown),
            ButtonWord::PowerOn => Button::Loop(LoopButton::PowerOn),
            ButtonWord::Reopen => Button::Loop(LoopButton::Reopen),
            ButtonWord::Quit => Button::Quit,
            ButtonWord::RevealLog => Button::RevealLog(text(request, "name")),
            ButtonWord::RevealLogs => Button::RevealLogs,
            ButtonWord::SupportBundle => Button::SupportBundle,
            ButtonWord::RebaseNow => Button::RebaseNow,
            ButtonWord::ConflictSolve => Button::ConflictSolve(PrKey::new(
                text(request, "repo"),
                request["pr"].as_u64().unwrap_or_default(),
            )),
            ButtonWord::CheckRerun => Button::CheckRerun,
            ButtonWord::TakeWatcher => Button::TakeWatcher,
            ButtonWord::PauseNoteSeen => Button::PauseNoteSeen,
            // the page's End it names the row's window; `id` is the same
            ButtonWord::EndRogue => Button::EndRogue(
                request["tmux"]
                    .as_str()
                    .unwrap_or_else(|| text(request, "id")),
            ),
            ButtonWord::ThreadSend => Button::Fix(FixButton::Send),
            ButtonWord::ThreadAutofix => Button::Fix(FixButton::AutoFix),
            ButtonWord::ThreadAutopush => Button::Fix(FixButton::AutoPush),
            ButtonWord::ThreadTell => Button::Fix(FixButton::Tell),
            ButtonWord::ReviewNow | ButtonWord::ReviewMine => Button::Review(ReviewButton::Now),
            ButtonWord::QuietMove => Button::Review(ReviewButton::QuietMove),
            ButtonWord::QuietBack => Button::Review(ReviewButton::QuietBack),
            ButtonWord::MarkFinding => Button::Review(ReviewButton::MarkFinding),
            ButtonWord::ReviewStop => Button::Review(ReviewButton::Stop),
            ButtonWord::ReviewClose => Button::Review(ReviewButton::Close),
            ButtonWord::ReviewPause => Button::Review(ReviewButton::Pause),
            ButtonWord::ReviewResume => Button::Review(ReviewButton::Resume),
            ButtonWord::ReviewBusy => Button::Review(ReviewButton::Busy),
            ButtonWord::QueueOrder => Button::Review(ReviewButton::Order),
            ButtonWord::AtOnce => Button::Review(ReviewButton::AtOnce),
            ButtonWord::Interval => Button::Settings(SettingsButton::Interval),
            ButtonWord::Hours => Button::Settings(SettingsButton::Hours),
            ButtonWord::WhatsNew => Button::Settings(SettingsButton::WhatsNew),
        })
    }
}

/// A field of the request as text; "" when it is left out or is no text.
fn text<'a>(request: &'a Value, field: &str) -> &'a str {
    request[field].as_str().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::action::Word;

    /// The button a press of `word` is, with no field in the request.
    fn bare(word: ButtonWord) -> Button<'static> {
        match word {
            ButtonWord::Run => Button::Run,
            ButtonWord::Status => Button::Loop(LoopButton::Status),
            ButtonWord::Shutdown => Button::Loop(LoopButton::Shutdown),
            ButtonWord::PowerOn => Button::Loop(LoopButton::PowerOn),
            ButtonWord::Reopen => Button::Loop(LoopButton::Reopen),
            ButtonWord::Quit => Button::Quit,
            ButtonWord::RevealLog => Button::RevealLog(""),
            ButtonWord::RevealLogs => Button::RevealLogs,
            ButtonWord::SupportBundle => Button::SupportBundle,
            ButtonWord::RebaseNow => Button::RebaseNow,
            ButtonWord::ConflictSolve => Button::ConflictSolve(PrKey::new("", 0)),
            ButtonWord::CheckRerun => Button::CheckRerun,
            ButtonWord::TakeWatcher => Button::TakeWatcher,
            ButtonWord::PauseNoteSeen => Button::PauseNoteSeen,
            ButtonWord::EndRogue => Button::EndRogue(""),
            ButtonWord::ThreadSend => Button::Fix(FixButton::Send),
            ButtonWord::ThreadAutofix => Button::Fix(FixButton::AutoFix),
            ButtonWord::ThreadAutopush => Button::Fix(FixButton::AutoPush),
            ButtonWord::ThreadTell => Button::Fix(FixButton::Tell),
            ButtonWord::ReviewNow | ButtonWord::ReviewMine => Button::Review(ReviewButton::Now),
            ButtonWord::QuietMove => Button::Review(ReviewButton::QuietMove),
            ButtonWord::QuietBack => Button::Review(ReviewButton::QuietBack),
            ButtonWord::MarkFinding => Button::Review(ReviewButton::MarkFinding),
            ButtonWord::ReviewStop => Button::Review(ReviewButton::Stop),
            ButtonWord::ReviewClose => Button::Review(ReviewButton::Close),
            ButtonWord::ReviewPause => Button::Review(ReviewButton::Pause),
            ButtonWord::ReviewResume => Button::Review(ReviewButton::Resume),
            ButtonWord::ReviewBusy => Button::Review(ReviewButton::Busy),
            ButtonWord::QueueOrder => Button::Review(ReviewButton::Order),
            ButtonWord::AtOnce => Button::Review(ReviewButton::AtOnce),
            ButtonWord::Interval => Button::Settings(SettingsButton::Interval),
            ButtonWord::Hours => Button::Settings(SettingsButton::Hours),
            ButtonWord::WhatsNew => Button::Settings(SettingsButton::WhatsNew),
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
            (Word::Run, Button::Run),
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
        assert_eq!(Button::parse(&json!({"action": "run"})), Some(Button::Run));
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
            Button::parse(&json!({"action": "thread-autofix", "on": true})),
            Some(Button::Fix(FixButton::AutoFix))
        );

        // a switch is the settings' own word
        assert_eq!(Button::parse(&json!({"action": "auto-fix-on"})), None);
        assert_eq!(Button::parse(&json!({"action": 7})), None);
        assert_eq!(Button::parse(&json!({})), None);
    }
}
