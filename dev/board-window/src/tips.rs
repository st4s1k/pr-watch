pub struct Tips;

impl Tips {
    const BUTTONS: &[(&str, &str, &str)] = &[
        ("Clean up", "", "Ends your pr-watch sessions that sit idle and were not named by hand. It asks first, naming them; never a busy one, one you named, or pr-watch-dev."),
        ("Session", "", "Shows the session's steps under this card."),
        ("Log", "", "Shows the runners' last log lines under this card."),
        ("Log", "tests job", "Shows the tests job's log of this release."),
        ("Stop all", "", "Ends every runner: now, or after the items they are on. Pause keeps their place instead."),
        ("Start all", "", "Starts every loop that does not run: the five runners, the tests job, the watchdog, and the health and errors loops."),
        ("Mark all seen", "", "Empties this lane's Done. What finishes after this shows again."),
        ("Mark all seen", "notifications", "Hides these notifications. A new one shows again."),
        ("Clear done", "", "Takes the errors marked done off this list."),
        ("Read again", "", "Read PR Watch's errors now, not in up to 10 minutes. A triage starts only if new errors came in."),
        ("Urgent", "", "Builds next in its lane, past the App bugs wait and the usage gate. A build in flight goes on; the week's limit still holds it."),
        ("High", "", "Builds first in its lane, past the App bugs wait. The usage gate and a pause still hold it."),
        ("Medium", "", "The usual priority: built in queue order."),
        ("Low", "", "Built after the medium and higher items of its lane."),
        ("Let groom decide", "", "Groom takes over next pass"),
        ("Let groom decide", "urgent", "Urgent is yours only"),
        ("Let groom decide", "groom", "Groom already decides this"),
        ("Pause here", "", "The runner stops before this item; the items above it still build."),
        ("Unpause", "", "The runner no longer stops before this item."),
        ("Queue it", "", "Back into its lane's queue, as newly queued."),
        ("Follow pace to reset", "", "On: builds pause at the violet Pause line: an even pace to the reset, set at each day's start."),
        ("Mirror Plan", "", "On: builds walk the Plan order and the Build table hides. Off: Build has its own order."),
        ("Claude API credit", "", "On: the runners whose Source is Claude API credit use the API key. It goes off by itself when the credit is used up."),
        ("Antigravity Claude subscription", "", "On: sessions may run on Antigravity Claude subscription. Off: none does."),
        ("Antigravity Gemini subscription", "", "On: sessions may run on Antigravity Gemini subscription. Off: none does."),
        ("Claude subscription", "", "On: sessions may run on Claude subscription. Off: none does."),
        ("Antigravity Claude API", "", "On: sessions may run on Antigravity Claude API. Off: none does."),
        ("Antigravity Gemini API", "", "On: sessions may run on Antigravity Gemini API. Off: none does."),
        ("Run now", "groom", "Starts the model sweep of the queues now, in its own session: the due one, else a weekly one over every live item. It runs a model session."),
        ("Running", "groom", "A sweep runs now (session pr-watch-groom-sweep). Another cannot start until it ends."),
        ("Run now", "docsweep", "Starts the release docs sweep now (it runs by itself after each release), in its own session. It runs a model session."),
        ("Run now", "docsfull", "Starts the full docs sweep now (it runs by itself once a day), in its own session. It runs a model session."),
        ("Run now", "dig", "Starts the next queued dig now, in its own session. It runs a model session."),
        ("Running", "dig", "A dig runs now (session pr-watch-dig). The next starts when it ends."),
        ("Running", "docsweep", "A docs sweep runs now (session pr-watch-docs-sweep). Another cannot start until it ends."),
        ("Running", "docsfull", "A docs sweep runs now (session pr-watch-docs-sweep). Another cannot start until it ends."),
        ("Run now", "optimizer", "Starts the Optimizer pass now, in its own session. It updates the 30-day scorecard and digs the top bottleneck."),
        ("Running", "optimizer", "An optimizer pass runs now (session pr-watch-optimizer). Another cannot start until it ends."),
        ("Run now", "finder", "Starts the Refactor finder pass now, in its own session. It runs the daily diff audit, fills the Refactor lane and checks code health."),
        ("Running", "finder", "A refactor finder pass runs now (session pr-watch-finder). Another cannot start until it ends."),
        ("Pause", "", ""),
        ("Resume", "", ""),
        ("Start", "", ""),
        ("Pause runner", "", ""),
        ("Resume runner", "", ""),
        ("Pause job", "", ""),
        ("Resume job", "", ""),
        ("Start job", "", ""),
        ("Auto-scale workers", "", "On: idle lanes lend worker slots (up to 8 total on this Mac) to lanes with waiting items while load, disk and pacing allow. Changing a lane's workers by hand turns it off."),
        ("Add a worker", "", "Writes one more worker for this lane and starts it when the lane runs. It builds the next free item."),
        ("Park", "", ""),
        ("Unpark", "", ""),
        ("Yes", "", "Confirms the drawn picture so the item can build."),
        ("Discuss", "", "Opens Dev chat with this item ready to discuss."),
        ("Open picture", "", "Opens the mockup picture."),
        ("Close log", "", ""),
        ("Close", "", ""),
        ("Dismiss", "", ""),
        ("Pause all", "", ""),
        ("Resume all", "", ""),
        ("Clear", "", ""),
        ("Building…", "", ""),
    ];

    pub fn tip(words: &str, owner: &str) -> &'static str {
        if let Some(tip) = Self::find(words, owner) {
            tip
        } else {
            debug_assert!(false, "no hover text, or none needed, is given for the button {words:?}: add it to tips.rs");
            ""
        }
    }

    pub fn switch_tip(name: &str) -> &str {
        Self::find(name, "")
            .filter(|tip| !tip.is_empty())
            .unwrap_or(name)
    }

    fn find(words: &str, owner: &str) -> Option<&'static str> {
        let row = |o: &str| Self::BUTTONS.iter().find(|b| b.0 == words && b.1 == o);
        row(owner).or_else(|| row("")).map(|b| b.2)
    }
}
