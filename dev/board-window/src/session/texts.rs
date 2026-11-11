// The words a runner session is told, word for word as node said them (they were in runner/ts/session.ts, screen.ts and
// keepworking.ts): the workflows note, what a cut-off session reads when it goes on, the screen rule and its guard, and the
// paragraphs a build or fix on a model that stops early ends with, and a prompt's folders filled in.
use super::Settings;
use std::path::Path;

/// The words a build prompt gets when the dev board turned workflows on for this lane
pub const WORKFLOWS_NOTE: &str = "WORKFLOWS ON, overrides step 4's \"No Workflow tool\" for the review only (the \
maintainer, 2026-10-06: \"yes and it should be a part of the dashboard session configuration alonside model, \
effort, and workflows toggle\"; he turned it on in the dev board): run step 4's review as ONE workflow: 3 or 4 \
reviewers at once on the diff (correctness and edge cases; clean code and the house rules; docs and the tour; \
tests), then one more that checks their findings against the code and keeps only the real ones. Fix what it \
keeps (at most two rounds). No other workflow anywhere in your task.";

/// What a session that was cut off is told when it goes on
pub fn cut_off_prompt(paused: bool) -> String {
    let why = if paused { "the maintainer paused the runners" } else { "the network or Claude's servers dropped" };
    format!(
        "You were cut off mid-work ({why}); it is back now. A step of yours may have been stopped \
halfway (a command, an edit, a commit): look at the state of your folder first, then go on with your task from \
where you were. End as your task says, with its one last line."
    )
}

/// What a session that ended while its background task still ran is told when it goes on
pub const BACKGROUND_PROMPT: &str = "Your session ended while something you started in the background still ran (a \
review agent, a command), so claude -p stopped it and its work is lost. Run it again, in the foreground \
(run_in_background false) where you can, and wait for it to end, then finish your task. End as your task says, \
with its one last line.";

/// The tools no runner session may call: claude -p stays up until a wakeup or a timer fires, so the runner waits for nothing
/// (2026-10-10: a build said READY at 23:57, its 20 min wakeup kept it up to 00:14, a doctor ended it)
pub const NO_WAKEUPS: &str = "ScheduleWakeup,CronCreate,CronDelete";

/// The words every runner session gets after its task (the maintainer, 2026-10-07, when a build's Swift probe opened a window
/// over the terminal: "caught me off guard"): build, fix, rebase, triage, doctor, groom
pub const SCREEN_RULE: &str = "Nothing on the maintainer's screen (the maintainer, 2026-10-07, when a build's test \
window appeared over the terminal: \"caught me off guard\"): no window and no app. No `open` (of a file, a folder, \
a link or an app), no osascript that shows anything, no NSApplication or NSWindow (a Swift probe included). \
Pictures and page checks only through PR Watch's headless browser (tests/browser.py) or the tools' \
pictures/shoot.py (pictures/mock.py and panel-states.py only with --no-open); a check that needs another engine \
(WebKit, Safari, a real window) is not run: write it down as a note for the maintainer instead. Temporary files \
go in your session's scratchpad or in your folder (gone before you commit), never in /tmp. A guard refuses a \
command that names NSWindow or NSApplication, or runs open or osascript; to read or change code that names \
them, use the Read, Grep and Edit tools.";

/// claude's --settings for every runner session: the tools folder's screen guard (run-queue.sh screenguard,
/// cmds/screenguard.rs) sees each command a Bash or a Monitor call runs, before it runs
pub fn guard_settings(tools: &str) -> String {
    let script = format!("{tools}/run-queue.sh").replace('\'', "'\\''"); // one word for the shell
    let command = serde_json::to_string(&format!("'{script}' screenguard")).unwrap_or_default();
    format!(r#"{{"hooks":{{"PreToolUse":[{{"matcher":"Bash|Monitor","hooks":[{{"type":"command","command":{command}}}]}}]}}}}"#)
}

const KEEP_WORKING: &str = "Keep working until everything the user asked for is done, and only stop to ask when you \
can't go on without the user or before a risky step. When the work the user asked for is done and checked, stop \
and report. Don't add new features, docs, or refactors that weren't asked for. If you think one would help, \
mention it at the end instead of doing it.";

const REAL_CHECK: &str = "When you change code that can be run, built, or type-checked, run a real check that \
exercises the change before reporting it done: the project's tests, type-checker, or build, or the changed \
command itself. A syntax-only check, or a check command that failed to start, does not count. Only if no real \
check can run here, say which one you did not run and why instead of reporting the change as done.";

const STOP_AND_REPORT: &str = "When the work the user asked for is done and its checks pass, stop and report. Don't \
start extra rounds of review or hardening on your own, and don't launch reviewer sub-agents unless the user asked \
for a review.";

/// The words a build, fix or retry prompt ends with ("" for none), from the model and effort it runs on (the maintainer,
/// 2026-10-15: "queue the rest"; specs/model-effort-tree.md): Haiku at any effort and Sonnet at medium or low get the
/// keep-working and real-check paragraphs; Sonnet at xhigh or max the stop-and-report line; Opus, and Sonnet at high, nothing
pub fn model_note(s: &Settings) -> String {
    let model = s.model.to_lowercase();
    let both = || format!("{KEEP_WORKING}\n\n{REAL_CHECK}");
    if model.contains("haiku") {
        return both();
    }
    if !model.contains("sonnet") {
        return String::new();
    }
    match s.effort.as_str() {
        "medium" | "low" => both(),
        "xhigh" | "max" => STOP_AND_REPORT.to_string(),
        _ => String::new(),
    }
}

/// A prompt as its session reads it (twin of `fillPrompt` in runner/ts/world.mjs, which the loops keep: change both or neither):
/// {TOOLS} the tools root, {STATE_DIR} PR Watch's state folder, and each ../pr-watch-work/ the work folders beside the clone, or
/// their full path when they are somewhere else (PR_WATCH_WORK, setup's link)
pub fn fill_prompt(text: &str, tools: &Path, state_dir: &Path, work: &Path, repo: &Path) -> String {
    const BESIDE: &str = "../pr-watch-work/";
    let filled = text.replace("{TOOLS}", &tools.display().to_string()).replace("{STATE_DIR}", &state_dir.display().to_string());
    if repo.parent().is_some_and(|around| around.join("pr-watch-work") == work) {
        return filled;
    }
    filled.replace(BESIDE, &format!("{}/", work.display()))
}
