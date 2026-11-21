// The hover text of every button whose words do not say what it does (the maintainer, 2026-10-30: "I want tooltips on
// vague buttons"), in one table so a new button cannot miss its text: a button not in it fails the tests. A button whose
// words say it all is in the table with no text. A row of the table is the button's words, its owner ("" for any owner; an
// exact owner is looked for first) and its text.
/// The hover text of the buttons, as one type
pub struct Tips;

impl Tips {
    const BUTTONS: &[(&str, &str, &str)] = &[
        ("Update", "", "Restarts the devboard on the newest code, at this size and place."),
        ("Update", "auto-update", "Restarts by itself. Untick Auto-update to restart now."),
        ("Clean up", "", "Ends your pr-watch sessions that sit idle and were not named by hand. It asks first, naming them; never a busy one, one you named, or pr-watch-dev."),
        ("Session", "", "Shows the session's steps under this card."),
        ("Log", "", "Shows the runners' last log lines under this card."),
        ("Log", "tests job", "Shows the tests job's log of this release."),
        ("Stop all", "", "Ends every runner: now, or after the items they are on. Pause keeps their place instead."),
        ("Start all", "", "Starts every loop that does not run: the five runners, the tests job, the watchdog, and the health and errors loops."),
        ("Mark all seen", "", "Empties this lane's Done. What finishes after this shows again."),
        ("Mark all seen", "notifications", "Hides these notifications. A new one shows again."),
        ("Clear done", "", "Takes the errors marked done off this list."),
        ("VIP", "", "Builds first in its lane, past the Bugs wait. The usage gate and a pause still hold it."),
        ("Pause here", "", "The runner stops before this item; the items above it still build."),
        ("Unpause", "", "The runner no longer stops before this item."),
        ("Queue it", "", "Back into its lane's queue, as newly queued."),
        ("API credit", "", "On: the runners whose Source is API credit use the API key. It goes off by itself when the credit is used up."),
        ("Run now", "groom", "Starts the model sweep of the queues now, in its own tmux session: the due one, else a weekly one over every live item. It uses Claude."),
        ("Running", "groom", "A sweep runs now (tmux pr-watch-groom-sweep). Another cannot start until it ends."),
        ("Run now", "docsweep", "Starts the docs sweep now, in its own tmux session. It uses Claude."),
        ("Running", "docsweep", "A docs sweep runs now (tmux pr-watch-docs-sweep). Another cannot start until it ends."),
        // the words say all
        ("Pause", "", ""),
        ("Resume", "", ""),
        ("Start", "", ""),
        ("Pause runner", "", ""),
        ("Resume runner", "", ""),
        ("Pause job", "", ""),
        ("Resume job", "", ""),
        ("Start job", "", ""),
        ("Add builder", "", "Writes one more builder for this lane. It starts when the lane runs, then builds the next free item."),
        ("Add level", "", "Adds one equal-levels row to the Sources table."),
        ("Park", "", ""),
        ("Unpark", "", ""),
        ("Close log", "", ""),
        ("Close", "", ""),
        ("Dismiss", "", ""),
        ("Pause all", "", ""),
        ("Resume all", "", ""),
        ("un-VIP", "", ""),
        ("Clear", "", ""),
        ("Building…", "", ""),
    ];

    /// The hover text of the button `words` of `owner`; none (empty) when its words say all. A button not in the table is a
    /// mistake of the code: the tests fail on it
    pub fn tip(words: &str, owner: &str) -> &'static str {
        match Self::find(words, owner) {
            Some(tip) => tip,
            None => {
                debug_assert!(false, "no hover text, or none needed, is given for the button {words:?}: add it to tips.rs");
                ""
            }
        }
    }

    /// A switch's hover text: its table text when it has one (API credit), else its own name
    pub fn switch_tip<'a>(name: &'a str) -> &'a str {
        Self::find(name, "").filter(|tip| !tip.is_empty()).unwrap_or(name)
    }

    fn find(words: &str, owner: &str) -> Option<&'static str> {
        let words = if words.starts_with("un-VIP ") { "un-VIP" } else { words }; // a lifted row's names the marked item
        let row = |o: &str| Self::BUTTONS.iter().find(|b| b.0 == words && b.1 == o);
        row(owner).or_else(|| row("")).map(|b| b.2)
    }
}

#[cfg(test)]
#[path = "tests/tips.rs"]
mod tests;
