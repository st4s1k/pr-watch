use crate::cmds::devhome::DevHome;
use crate::program::PROGRAM;
use prw_core::cli::Cli;
use std::path::Path;

pub const WORKFLOWS_NOTE: &str = "WORKFLOWS ON, overrides step 4's \"No Workflow tool\" for the review only (the \
maintainer, 2026-10-06: \"yes and it should be a part of the dashboard session configuration alonside model, \
effort, and workflows toggle\"; he turned it on in the dev board): run step 4's review as ONE workflow: 3 or 4 \
reviewers at once on the diff (correctness and edge cases; clean code and the house rules; docs; \
tests), then one more that checks their findings against the code and keeps only the real ones. Fix what it \
keeps (at most two rounds). No other workflow anywhere in your task.";

pub const BACKGROUND_PROMPT: &str = "Your session ended while something you started in the background still ran (a \
review agent, a command), so claude -p stopped it and its work is lost. Run it again, in the foreground \
(run_in_background false) where you can, and wait for it to end, then finish your task. End as your task says, \
with its one last line.";

pub const NO_WAKEUPS: &str = "ScheduleWakeup,CronCreate,CronDelete";

pub const READ_TOOLS: &str = "Bash,Read";
pub const BASE_TOOLS: &str = "Bash,Read,Edit,Write,Agent,ToolSearch";
pub const WAIT_TOOLS: &str = "Bash,Read,Edit,Write,Agent,ToolSearch,Monitor,TaskStop";

pub fn tools_of(label: &str) -> Option<&'static str> {
    match label {
        "build" | "review" | "fix" | "groom" | "retry" => Some(WAIT_TOOLS),
        "plan" | "queue-add" | "triage" | "rebase" | "dig" => Some(BASE_TOOLS),
        "docsfull" | "docsweep" => Some(READ_TOOLS),
        _ => None,
    }
}

pub const SCREEN_RULE: &str = "Nothing on the maintainer's screen (the maintainer, 2026-10-07, when a build's test \
window appeared over the terminal: \"caught me off guard\"): no window and no app. No `open` (of a file, a folder, \
a link or an app), no osascript that shows anything, no NSApplication or NSWindow (a Swift probe included). \
Pictures only through headless egui_kittest renders (dev/skills/egui/SKILL.md); \
a check that needs a real window is not run: write it down as a note for the maintainer instead. Temporary files \
go in your session's scratchpad or in your folder (gone before you commit), never in /tmp. A guard refuses a \
command that names NSWindow or NSApplication, or runs open or osascript; to read or change code that names \
them, use the Read and Edit tools.";

pub struct Texts;

impl Texts {
    pub fn cut_off(paused: bool) -> String {
        let why = if paused {
            "the maintainer paused the runners"
        } else {
            "the network or Claude's servers dropped"
        };
        format!(
            "You were cut off mid-work ({why}); it is back now. A step of yours may have been stopped \
    halfway (a command, an edit, a commit): look at the state of your folder first, then go on with your task from \
    where you were. End as your task says, with its one last line."
        )
    }

    fn guard_command(tools: &str) -> String {
        let program = format!("{tools}/{PROGRAM}").replace('\'', "'\\''");
        format!("'{program}' run screenguard")
    }

    pub fn guard_settings(tools: &str) -> String {
        Cli::Claude
            .provider()
            .guard_hook_settings(&Self::guard_command(tools))
    }

    fn stage_task_command(tools: &str, dir: &str) -> String {
        let program = format!("{tools}/{PROGRAM}").replace('\'', "'\\''");
        let folder = dir.replace('\'', "'\\''");
        format!("'{program}' run stage-task '{folder}'")
    }

    pub fn agy_guard_hooks(tools: &str, dir: &str) -> String {
        prw_core::cli::hooks::Hooks::agy_stage_hooks(
            &Self::guard_command(tools),
            &Self::stage_task_command(tools, dir),
        )
    }

    pub fn fill(text: &str, tools: &Path, state_dir: &Path, work: &Path, repo: &Path) -> String {
        const BESIDE: &str = "../pr-watch-work/";
        let filled = text
            .replace("{TOOLS}", &tools.display().to_string())
            .replace("{DEV_HOME}", &DevHome::of(tools).display().to_string())
            .replace("{STATE_DIR}", &state_dir.display().to_string());
        if repo
            .parent()
            .is_some_and(|around| around.join("pr-watch-work") == work)
        {
            return filled;
        }
        filled.replace(BESIDE, &format!("{}/", work.display()))
    }
}
