// The dev tools' commands, in Rust: what a press of the devboard runs in the window's own process (run.rs's Shell tries `run`
// first), and what `prw-dev run <command>` runs from a shell, a hook or a tmux session. Each command
// is the twin of the node tool it replaced and writes the same files under the same locks. The tools' own new Rust commands
// live here too (overlap).
// `side-by-side` (the pictures, pictures/) is here too, with `progress`, `health-check`, `tools-flight` and `live`.
// `queuedir` (queuedir.rs) runs here whole: the moves, the verbs that make an item from text, and sync. `queue-add` (queueadd.rs),
// `unpark` (unpark.rs) run here whole too, with the fold question (`queue-propose`, queuepropose.rs).
// `groom` (groom.rs, its session groomrun.rs) and `docsweep` (docsweep/) run here whole (part 6, the seventh slice). The runners' switches (control/: pause, resume, pause-at, status, start-<runner>, stop-<runner>, start-tests,
// stop-tests, stop-errors, unwatch), the starts (start, boot, restart, restart-wait) and the Stop (stop, stop-all, stop-wait) run here whole, as do the health loop (health-loop), the lock on origin (origin-lock take) and `health` (control/health.rs).
// `vip` and `unvip` (queue/vip.rs) and `part-built` (partbuilt.rs) run here whole too (part 6, the first slice), as do `park` and `release`
// (ship/, the second slice) and `push`, the doctor's push (ship/push.rs, the third). `ship-docs` (shipdocs/, the fourth) runs here whole too, with its checks.
// `ship` (ship/shipping.rs, the fifth) too. One runner session (`session`) and the settings tool (`settings`) run here (session/, the sixth): node's loops start `session` and read its end.
// `tools-land` (toolsland/, the eighth) runs here whole: the tools runner's check, landing, park and the clone's take of main.
// `tools-loop` (loops/, the ninth) is the tools runner's loop itself, which calls that landing in its own process.
// `gate-ask` (loops/gate.rs, the tenth) is a runner's ask at the usage gate: every loop calls it in its own process.
// `loop` (loops/, the eleventh) is the loop of LANE's runner: the feature, bug, tests and Refactor runners' build loop, or the tools runner's.
// `sonar-check` (sonarcheck.rs) and `linux-test` (linuxtest.rs), the two checks a build session runs, run here whole (part 7, the first slice).
// `systems-day` (systemsday.rs, its run on the copy: systemsrun.rs) and `refactor-find` (refactorfind.rs), the two daily jobs the watchdog starts, run here whole (the second slice).
// `tests` (testsjob/, the third slice) is the tests job: each release tested beside the builds, then the bundled files' and SonarQube's looks.
// `errors` (errors/, the fourth slice) is the errors loop, and `errorwatch` one call of the error watch: the triage session's, and the devboard's Clear in the window's own process.
// `watch` (watchdog/, the fifth slice) is the watchdog: every lane's trouble gets a doctor session, and the daily jobs start by its clock.
// `check` (check/, part 8, the third slice) is the dev side's check: the settle mod's tests, the types, the plugin, the Python left, the window and the strings.
// `strings` (strings.rs) is the personal and company strings check: the words are in ~/.pr-watch-dev/strings.txt, never in the repo.
// Any other name is refused: no shell and no node behind this door.
pub mod buildcost;
pub mod check;
pub mod devsetup;
pub mod docsweep;
pub mod eguiversion;
pub mod endsession;
pub mod files;
pub mod gateset;
pub mod groom;
pub mod groomcheck;
pub mod groomcut;
pub mod groomrun;
pub mod healthcheck;
pub mod lanemark;
pub mod limitalert;
pub mod limited;
pub mod linuxtest;
pub mod livestream;
pub mod mergedrivers;
pub mod mock;
pub mod mode;
pub mod overlap;
pub mod partbuilt;
pub mod queueadd;
pub mod queuepropose;
pub mod queuedir;
pub mod refactorfind;
pub mod restart;
pub mod screenguard;
pub mod setorder;
pub mod setsetting;
pub mod shipdocs;
pub mod sidebyside;
pub mod sizereminder;
pub mod sonar;
pub mod sonarcheck;
pub mod sonarscan;
pub mod splitchangelog;
pub mod splitdecisions;
pub mod strings;
pub mod uikit;
pub mod survived;
pub mod switches;
pub mod systemsday;
pub mod systemsrun;
pub mod targetsweep;
pub mod testsweep;
pub mod told;
pub mod toolsflight;
pub mod unpark;
pub mod usage;

use buildcost::BuildCost;
use check::Check;
use crate::control;
use crate::Error;
use devsetup::mirror::Mirror;
use devsetup::Setup;
use eguiversion::EguiVersion;
use endsession::EndSession;
use gateset::GateSet;
use lanemark::LaneMark;
use limitalert::LimitAlert;
use mergedrivers::MergeDriver;
use partbuilt::PartBuilt;
use restart::Relaunch;
use screenguard::ScreenGuard;
use setorder::SetOrder;
use setsetting::SetSetting;
use shipdocs::ShipDocs;
use sizereminder::SizeReminder;
use strings::Strings;
use std::path::{Path, PathBuf};
use switches::Switches;
use targetsweep::TargetSweep;
use testsweep::TestSweep;
use unpark::Unpark;

/// Each moved command: its name, its arguments and what it does (the words of `prw-dev run help`)
const HELP: &[(&str, &str, &str)] = &[
    ("gate-set", "<json>", "the usage gate's file written whole: its fields now, the json's fields over them, e.g. '{\"mode\":\"auto\"}'."),
    ("mode", "[normal|away]", "the dev chat's mode in ~/.pr-watch/dev-mode.json: away takes no quiz and no push to the phone, a blocker becomes a topic raised at normal. No word prints the mode and, when away, the notes file dev/topics/away.md."),
    ("lane-mark", "<lane> <kind> <text>", "the devboard's Mark all seen: that lane's mark of that kind kept in state/lane-<lane>.json."),
    ("endsession", "<pid> <session id|runner> [<pid> <session id|runner> ...]", "the devboard's End and Clean up on its Sessions card: each pid ended only while it is still that session."),
    ("set-setting", "<runner|bugs|testfix|tools|refactor> <part> [value] | <groom|docsweep|doctor|triage> <model|effort|source> <value> | <docsweep|systems> when \"<cron line, empty for off>\" | keep-logs-days <7 to 365> | by-size <plan|build> <S|M|L|XL> <effort> | auto-update <on|off>", "one runner or job setting changed in state/sessions.json (the devboard's presses run it); workflows takes true or false. when: the job's cron line, refused when croner cannot read it; an empty line is Off."),
    ("api-credit", "on|off", "the API credit switch of the devboard's Settings: on puts state/api-key.on and starts the dollar count; off takes the flag away."),
    ("antigravity", "on|off", "the Antigravity master switch of the devboard's Settings: on puts state/antigravity.on and keeps its waits; off takes the flag away."),
    ("prw-dev", "[restart] [place]", "the devboard opens (one at a time); restart [x,y,w,h]: builds, then opens a new one at that place (Restart to update)."),
    ("board-window", "[restart] [place]", "an old window's name for prw-dev."),
    ("overlap", "<item id | title start>", "each queued or later item, in any lane, that names a file the item names, with the shared files (the dev chat folds them by hand)."),
    ("groom-check", "[tick | tend | add <title>... | sweep [--now] | start]", "the queue groom's code checks over every lane, parked and later, no model: its flags the model sweep's short list (nothing dropped, nothing asked). tick: the watchdog's call, at most hourly and on a queue change; tend: later or parked items whose needs are done go back, a down runner whose lane holds an item starts; add: whether just-added items need the model; sweep: the model sweep's task when one is due (--now: the weekly one even when none is); start: the devboard's Run, the model sweep now in its own tmux session, none while it runs."),
    ("sonar-up", "", "makes sure the local SonarQube (localhost:9000) is up before a scan, starting its stopped Docker container: exit 0 up, 3 it cannot be (one line says why)."),
    ("sonar-rescan", "[--quiet] [--project <key>] [--dir <path>] [--only <a,b>]", "scans origin/main (or a folder) into the local SonarQube and prints the open Reliability, Security and Maintainability counts and the gate; --quiet: the scan only; exit 3: Docker or the server is down, 1: the scan failed."),
    ("sonar-check", "<worktree>", "the SonarQube look of a build, on its worktree: one line per new issue, then a last line that starts with Sonar:.\nAlways exit 0."),
    ("linux-test", "<worktree>", "cargo test of the folder's Rust workspace on Linux in one named Docker container (prw-linux-test-<lane>), always removed: at the end, on a failure, past its limit, or when this command is stopped.\nLast line: Linux: green, fails, timed out or skipped. Exit 0 green, 1 not."),
    ("systems-day", "", "the three systems' daily run on main's head, when it changed crates/ since the last one: a system that fails is a\nline in the log and a devboard notification (and a fix item in the Bugs lane when QUEUE_FIX_ITEMS in cmds/systemsday.rs is on),\none that is silent a line in the log. The watchdog starts it at its When time (18:40 till set), in tmux pr-watch-systems."),
    ("refactor-find", "", "the Refactor lane's finder pass: with under 3 Refactor items queued, the worst measures (long and complex functions, the shape guard's strays, unused dependencies, the slowest tests, clippy pedantic lints, biggest files) fill the lane to 3, each item with its gain as a number, and once a week a session reads the three worst crates (Refactor finder in Jobs).\nThe watchdog starts it once a day, in tmux pr-watch-finder."),
    ("tests", "", "the tests job: each new release tested beside the builds, one at a time; what still fails in the rerun is queued for the tests runner.\nIts state is in state/tests-job.json. start starts it."),
    ("watch", "", "the watchdog: every lane's trouble gets a doctor session (specs/watchdog.md). start starts it."),
    ("errors", "", "the errors loop: PR Watch's new error records triaged by one short session per batch (state/errors.json). start starts it."),
    ("errorwatch", "--take|--outcome|--back|--settle|--lines|--ack|--untake|--clear-shown ...", "the installed PR Watch's error records, for the errors loop and the board's Errors card. One call at a time, under a lock.\nA wrong call says each option."),
    ("git-hooks", "", "the git hooks installed: dev-git-hook linked as commit-msg, pre-commit, pre-push and post-merge in state/git-hooks, and core.hooksPath set to that folder (prw-dev run setup githooks)."),
    ("live-after", "<sha> [part]...", "what the post-merge hook starts after a pull: the program built from main, then setup with the parts the pulled commits named (none: the build alone). Its output is in state/live-after.log."),
    ("mock", "<folder> [--theme T] [--width W] [--height H] [--no-open] [--plain]", "shoots a mockup folder (body.html, extra.css) with the dashboard's real styles and prints the PNG's path (-h lists every option)."),
    ("side-by-side", "<built.png> <mockup.png> --out <picture.png>", "the built part next to its accepted mockup, in one picture (-h lists every option)."),
    ("setup", "[part]...", "this Mac ready to develop from this clone: the parts work, state, agent, board, hooks, memory, githooks, rust, mirror, sonar, ci, macos, check, or only those named; changes only what is missing, says what it did; exit 0 ready, 1 something still needed, 2 a wrong call."),
    ("set-order", "<plan|build> add <api|antigravity|subscription> | remove|up|down <n> | source <n> <word> | model <n> <value> | exclude <api|antigravity|subscription> add|remove <model> | equal add <fm> <fe> <tm> <te> | equal set <n> <from-model|from-effort|to-model|to-effort> <value> | equal remove <n>", "the Sources card's Plan order, Build order, excluded models or equal levels changed in state/sources.json (the devboard's presses run it); n counts from 1."),
    ("source", "<runner|bugs|testfix|tools|refactor> <order|subscription|api|antigravity>", "what a runner's sessions run on, as the board's Settings radio sets it (the maintainer, 2026-10-25); \"runner\" is the feature runner."),
    ("session-size-reminder", "", "the dev session's UserPromptSubmit hook: past 5 MB of transcript it asks Claude to save progress and run /handover, again after 5 MB more. Never blocks."),
    ("chat-room", "", "the dev chat's UserPromptSubmit hook: the week used, the week's line and the room it climbs to the next 07:00, as context on each prompt. Never blocks."),
    ("buildcost", "[since]", "each runner build session's own time and cost since that answer-file stamp (like 20261007-0148): its stamp, model, how, minutes, main and subagent M units, agent logs, result."),
    ("limit-alert", "", "one macOS notification when the week's Claude limit really blocks, then it ends (it looks every 5 min)."),
    ("changelog-merge", "%O %A %B", "git's merge driver for pr-watch's CHANGELOG.md: main's file plus the item's new Unreleased sections on top; the result goes to %A."),
    ("ratchet-merge", "%O %A %B", "git's merge driver for pr-watch's architecture ratchet file: both sides' counts add up; the result goes to %A."),
    ("screenguard", "", "the runner sessions' PreToolUse hook on Bash and Monitor: its JSON on stdin; a command that could put a window or an app on the screen (open, osascript, docker run, naming a window class) is refused: the reason on stderr, exit 2."),
    ("egui-version", "[--accept]", "says whether the egui skill's references are for the latest egui crates (crates.io): one line, current or STALE. Always exit 0. --accept stamps the references with the latest versions, after they were rewritten for them."),
    ("release-mirror", "", "copies each release of the company repo that the personal copy lacks: tags and branches first, then notes and files, oldest first (bin/release.sh runs it through git config prwatch.afterRelease)."),
    ("progress", "[--since ISO|--all] [--peek] [--json] [--tests-job PATH] [--log PATH] [--gate PATH]", "/progress outside the dev board, for the progress skill: the same read as the board in plain lines; --json: what the runner reads; --peek: leave the look as it was."),
    ("health-check", "[--cached N]", "GitHub, Claude's servers and Claude's login asked at once, state/health.json written, one line printed. Exit 0 green, 1 red; --cached N: the file while it is younger than N s."),
    ("tools-flight", "<stage> [--item TITLE] [--note WORDS] [--link URL] [--branch NAME] [--by hand|runner] [--if STAGE] [--failed WHAT] [--to FILE]", "the tools item in flight, for the board: state/tools-flight.json written whole (a temp file, then a rename). Stage: build, check, merge, live, done or clear."),
    ("live", "<answer file> [<label>]", "a headless Claude session's stream, read from stdin, as one line per step on the screen, in state/live.log and in <answer file>.live; its final answer goes in <answer file>."),
    ("usage", "[--series | --figures | --gate [POINTS] [--cost C] [--running R] | --session SID.. | --since ISO | --calibrate W F WEEK_RESET WINDOW_RESET]", "no argument: the units used, the week in words, per day, the biggest sessions and the builds' share; --series: the week every 15 minutes as JSON, for the devboard's chart; --figures: the Usage card's numbers as JSON; --gate: before a build, exit 2 and the words why when it waits for room (R: what the builds running still spend, C: this build's cost, both in % of the week); --session: the units of those sessions alone; --since: all use since a moment; --calibrate: what /usage says now, W % of the week, F % of the 5 h window and when each resets."),
    ("target-sweep", "stamp <folder> | used <folder> | drop <folder> | drop --hook | net", "cargo's build files deleted once their use is over: stamp before a runner's build and used after it (cargo-sweep deletes what the build did not read, and the incremental files); drop: an ended worktree's target/ folders, unless in use (--hook: the SubagentStop hook's agent worktree); net: the watchdog's, at most hourly, a work folder's or agent worktree's target/ idle 24 h, or any not in use under 30 GB free. Each delete says its GB in queue.log; always exit 0 but a cargo-sweep error."),
    ("test-sweep", "<folder>", "what dead test processes left in the temp folder goes (prw-sandbox-<pid>-<n> and prw-alone-<pid> folders, and the session hosts they started): runs <folder>/target/debug/sweep-leftovers, the testkit's sweep, at the end of a session, a cargo check and a tests job run; says nothing when <folder> never built it."),
    ("pause", "[queue|bugs|testfix|tools|refactor|tests|groom|docsweep|doctor|errors]", "the Claude sessions stop now and go on at resume; suites and pushes go on.\nWith a runner: that runner only. tests: the suite running now ends, the newest release is tested at resume.\nWith a job (groom, docsweep, doctor, errors): A job's next start waits, and a running session finishes."),
    ("resume", "[queue|bugs|testfix|tools|refactor|tests|groom|docsweep|doctor|errors]", "pause undone: the sessions go on where they were. A runner paused on its own stays so until its own resume."),
    ("pause-at", "<queue|bugs|testfix|tools|refactor> [<title>]", "that runner pauses before the item <title>; no title takes the mark away (the board's ‖)."),
    ("status", "", "what runs, the tests job's state, who holds the lock on origin, and the log's last lines."),
    ("start-queue", "", "the feature runner alone runs (the board's Start on its row); the others stay as they are."),
    ("start-bugs", "", "the bug runner alone runs (the board's Start on its row); the others stay as they are."),
    ("start-testfix", "", "the tests runner alone runs (the board's Start on its row); the others stay as they are."),
    ("start-tools", "", "the tools runner alone runs (the board's Start on its row); the others stay as they are."),
    ("start-refactor", "", "the Refactor runner alone runs (the board's Start on its row); the others stay as they are."),
    ("start-tests", "", "the tests job runs, whatever turned it off (the board's Start on its card)."),
    ("stop-bugs", "", "the bug runner stops after the item it runs now."),
    ("stop-testfix", "", "the tests runner stops after the item it runs now."),
    ("stop-tools", "", "the tools runner stops after the item it runs now."),
    ("stop-refactor", "", "the Refactor runner stops after the item it runs now."),
    ("stop-tests", "", "end the tests job (start starts it); the watchdog leaves it off."),
    ("stop-errors", "", "end the errors loop (start starts it)."),
    ("unwatch", "", "end the watchdog (start starts it), e.g. before working on a stopped runner by hand."),
    ("start", "[sha]", "every loop that does not run starts: the watchdog, the health, errors and tests loops, the five runners.\nWith a sha, the feature runner tests and ships that built commit first."),
    ("boot", "", "at login, run by `prw-dev tray` (the LaunchAgent local.pr-watch-runner): start, unless you stopped them (the board's Stop)."),
    ("restart", "", "each runner that runs stops after its item and starts again (new runner files); one you stopped stays stopped."),
    ("restart-wait", "", "the end of restart, run in tmux pr-watch-restart: waits for each runner to end, then starts it again."),
    ("stop", "", "Stop after the current items: every loop finishes its item, then everything ends (the board's Stop after)."),
    ("stop-all", "<now|after>", "the board's Stop. now: no session or push starts, a push under way finishes, then every loop and runner session ends.\nafter: each loop ends after its item. start starts them all again."),
    ("stop-wait", "", "the end of stop-all, run in tmux pr-watch-stop: waits as Stop asked, then every loop ends."),
    ("health", "[--json]", "green (\"dev: green\", exit 0), or the dev side's problems, one line each (exit 1); --json: the same as {\"green\", \"problems\"}. Reads only."),
    ("health-loop", "", "the health loop: state/health.json every 30 s, the lock on origin renewed, the logs' daily step. start starts it."),
    ("origin-lock", "take", "the lock on origin taken or renewed before a build: nothing printed when this Mac holds it, else why no build starts."),
    ("queue-add", queueadd::ARGS, queueadd::HELP),
    ("queue-propose", queuepropose::ARGS, queuepropose::HELP),
    ("unpark", unpark::ARGS, unpark::HELP),
    ("groom", groom::ARGS, groom::HELP),
    ("docsweep", docsweep::ARGS, docsweep::HELP),
    ("split-decisions", splitdecisions::ARGS, splitdecisions::HELP),
    ("split-changelog", splitchangelog::ARGS, splitchangelog::HELP),
    ("vip", "<queue|bugs|testfix|tools|refactor> <item name or title start>", "mark an item VIP: it builds first in its lane, in the order marked, past the Bugs wait only.\nThe usage gate, Pause, Pause here and Stop still hold it."),
    ("unvip", "<queue|bugs|testfix|tools|refactor> <item name or title start>", "take the VIP mark off an item."),
    ("part-built", "<N> <words>", "a fold's build says it finished part N: one line in the lane's log, \"part N of M built: <words>\" (M: the fold's part files).\nExit 1 when the lane builds no fold or N is out of range."),
    ("park", "<sha|-> <why> [title] [app|bugs|tests|tools]", "an item out of the queue: its file moves to dev/queue/parked/<lane>/ with the why, its build is kept at refs/parked/<slug>,\nand the queue goes on. The lane is the queue folder of the board's row."),
    ("release", "[again]", "main's head cut as the next release: it waits for the bugs queued at the last release, then runs the full suite (red: nothing is cut).\nagain: a doctor's cut again, which does not wait for the bugs but runs the suite."),
    ("push", "<sha>", "the doctor's push: that commit pushed to main, its bump kept for the next release; the item in flight leaves its queue too."),
    ("ship", "<sha> [answer file] [title]", "the runner's second half by hand: the checks and the push of a built commit.\nExit 0 shipped, 2 parked, 1 held back or not pushed. The answer file gets the word."),
    ("ship-docs", shipdocs::ARGS, shipdocs::HELP),
    ("check", check::ARGS, check::HELP),
    ("strings", strings::ARGS, strings::HELP),
    ("ui-kit", uikit::ARGS, uikit::HELP),
    ("session", crate::session::cmd::ARGS, "one runner session in that folder (claude, or agy when the lane runs on Antigravity), until it answers or stops for good.\nIts end is written to the end file as JSON. Exit 0 written, 2 a wrong call, 1 the end could not be written."),
    ("settings", "[lane] [--stage plan|build] [--size S|M|L|XL] | --job <key> | [lane|--job <key>] --source", "a runner's or a job's session settings from state/sessions.json: \"<model> <effort> <workflows>\", or its source alone."),
    ("loop", "", "the runner loop for LANE (feature, bug, tests, Refactor or tools), one queue item at a time; start runs it in tmux.\nFIRST: a built commit shipped first while the next item builds on it. Exit 0 stopped, 1 stopping (said why in queue.log: the watchdog looks)."),
    ("tools-loop", "", "the tools runner's loop (tmux pr-watch-tools-runner): the tools' own queue built one item at a time, each in a fresh worktree, then checked and landed or parked.\nIt ends on its stop (stop-tools). Exit 0 stopped, 1 stopping (said why in queue.log: the watchdog looks)."),
    ("gate-ask", "", "a runner's ask at the usage gate before its next build (LANE names the runner): the build's cost and what the other runners' builds still spend, then `usage --gate`.\nOne ask at a time (state/.gate-ask); one let go leaves its claim (state/.gate-claims.json). Exit 0 there is room, 1 it waits (state/queue.log says why)."),
    ("tools-land", crate::toolsland::ToolsLand::ARGS, "the tools runner's second half by hand: land (its own check, one fix session, the push to main, the item out of its queue, the clone taking main),\npark (the item to parked/tools/ with the why, its branch kept) and settle (the clone takes main once nothing is in the way). Exit 0 done, parked too; 2 a wrong call."),
    ("queuedir", "<ensure|sync|done|fold|drop|remove|replace|replace-part|drop-part|park|retry|unpark|later|move|queue-it> ...", "the queue folder by hand and for the runner, one commit on branch queue pushed at once: ensure (the worktree there), sync (files written by hand committed, the branch pulled and pushed), done <lane> <name> <sha>, fold <lane> <size> <title> <id> <id>..., drop <lane> <name> <why>, remove <lane> <name> <word>, replace <lane> <name> <file> [sha], replace-part <lane> <name> <part> <file>, drop-part <lane> <name> <part> <why>, park|retry|later <lane> <name> <why>, unpark|queue-it <lane> <name>, move <lane> <name> <to lane>. Exit 0 when the change is on origin, 1 when refused or not pushed; a wrong call says each form."),
];

/// Runs a moved command with the words after `prw-dev run`; none when the command is not one of the moved ones.
/// `board`: the press came from the devboard (queue.log then says "by you, on the board")
pub fn run(tools: &Path, args: &[String], board: bool) -> Option<Result<String, Error>> {
    let (name, rest) = args.split_first()?;
    let done = match name.as_str() {
        "usage" => usage::World::run(tools, rest),
        "set-setting" => SetSetting::run(tools, rest, board),
        "side-by-side" => sidebyside::run(tools, rest),
        "mock" => mock::run(tools, rest),
        "ui-kit" => uikit::UiKit::run(),
        "set-order" => SetOrder::run(tools, rest, board),
        "source" => source(tools, rest, board),
        "prw-dev" | "board-window" => Relaunch::run(tools, rest),
        "groom-check" => groomcheck::run(tools, rest),
        "queuedir" => queuedir::run(tools, rest),
        "target-sweep" => TargetSweep::run(tools, rest),
        "gate-set" => GateSet::run(tools, rest, board),
        "lane-mark" => LaneMark::run(tools, rest),
        "mode" => mode::Mode::new(tools).run(rest),
        "endsession" => EndSession::run(rest),
        "api-credit" => Switches::api_credit(tools, rest),
        "antigravity" => Switches::antigravity(tools, rest),
        "overlap" => overlap::run(tools, rest),
        "split-decisions" => splitdecisions::Split::run(tools, rest),
        "split-changelog" => splitchangelog::Split::run(tools, rest),
        "test-sweep" => TestSweep::run(tools, rest),
        "vip" | "unvip" => crate::queue::vip::Vip::main(tools, args).press(),
        n if control::NAMES.contains(&n) => control::World::press(tools, args, board),
        "git-hooks" => crate::githooks::GitHooks::install(tools),
        "park" => crate::ship::park::Park::press(tools, rest),
        "errorwatch" => crate::errors::watch::ErrorWatch::press(tools, rest), // the devboard's Clear: no node
        _ => return None,
    };
    Some(done)
}

const SOURCE_USAGE: &str = "usage: prw-dev run source <runner|bugs|testfix|tools|refactor> <order|subscription|api|antigravity>";

/// `source <runner> <source>`: what a runner's sessions run on (set-setting's `source` part, its two words checked first)
fn source(tools: &Path, rest: &[String], board: bool) -> Result<String, Error> {
    let (Some(runner), Some(value)) = (rest.first(), rest.get(1)) else { return Err(Error::Usage(SOURCE_USAGE.to_string())) };
    if !setsetting::RUNNERS.contains(&runner.as_str()) || !setsetting::SOURCES.contains(&value.as_str()) {
        return Err(Error::Usage(SOURCE_USAGE.to_string()));
    }
    SetSetting::run(tools, &[runner.clone(), "source".to_string(), value.clone()], board)
}

/// One command's block of the help: the call, then what it does
fn block((name, args, help): &(&str, &str, &str)) -> String {
    format!("prw-dev run {name} {args}\n      {help}")
}

/// The tools folder: PR_WATCH_TOOLS, else the one this program was built in
pub fn tools_folder() -> Option<PathBuf> {
    std::env::var_os("PR_WATCH_TOOLS").map(PathBuf::from).or_else(|| std::env::current_exe().ok().and_then(|e| crate::program::Program::tools_of(&e)))
}

/// `prw-dev run <command> <args>`: every command runs here; a name that is none is refused, with no shell started. The exit
/// status: 0 done, 2 a wrong call, 1 failed
pub fn main(args: &[String]) -> i32 {
    let Some(name) = args.first() else {
        println!("{}", HELP.iter().map(block).collect::<Vec<_>>().join("\n"));
        return 2;
    };
    if name == "help" || args.get(1).is_some_and(|a| a == "--help") {
        let shown: Vec<String> = HELP.iter().filter(|(n, _, _)| name == "help" || n == name).map(block).collect();
        println!("{}", shown.join("\n"));
        return 0;
    }
    if name == "screenguard" {
        return ScreenGuard::main(); // a hook on every Bash call: it needs no tools folder
    }
    crate::nowindow::NoWindow::stay_out_of_the_dock(); // before anything else: no command shows an icon in the Dock
    let Some(tools) = tools_folder() else {
        eprintln!("prw-dev run: no tools folder (set PR_WATCH_TOOLS)");
        return 1;
    };
    let board = std::env::var("PRW_BY").is_ok_and(|v| v == "board");
    crate::pictures::chrome::Chrome::export(); // every headless page a command shoots uses the headless shell
    match name.as_str() {
        n if control::NAMES.contains(&n) => return control::World::main(&tools, args, board).print(), // the runners' switches: 2 a wrong call
        "sonar-up" | "sonar-rescan" => return sonar::main(&tools, args), // they exit 3 when the server cannot be up, which `run` cannot
        "sonar-check" => return sonarcheck::main(&tools, &args[1..]), // 0 whatever it found (a check that cannot run says skipped), 2 a wrong call
        "linux-test" => return linuxtest::main(&tools, &args[1..]), // 0 green, 1 not
        "systems-day" => return systemsday::main(&tools), // always 0: queue.log says what it found
        "refactor-find" => return refactorfind::main(&tools), // always 0 too
        "tests" => return crate::testsjob::TestsJob::main(&tools), // 0 at Stop: it runs until then
        "watch" => return crate::watchdog::watch::Watch::main(&tools), // 0 at Stop too, or when its pane starts it again on new code
        "errors" => return crate::errors::ErrorsLoop::main(&tools), // 0 at Stop too
        "errorwatch" => return crate::errors::watch::ErrorWatch::main(&tools, &args[1..]), // 1 a call that failed or a wrong one
        "setup" => return Setup::main(&tools, &args[1..]), // it exits 1 when this Mac still needs something, and 2 on a wrong call
        "live-after" => return crate::githooks::GitHooks::live_after(&tools, &args[1..]), // setup's exit status, 1 a build that failed
        "release-mirror" => return Mirror::main(&tools),
        "session-size-reminder" => return SizeReminder::main(&tools), // a hook: it never blocks, exit 0
        "chat-room" => return usage::chatroom::ChatRoom::main(&tools), // a hook: it never blocks, exit 0
        "buildcost" => return BuildCost::main(&tools, &args[1..]),
        "limit-alert" => return LimitAlert::main(&tools),
        "progress" => return crate::progress::Progress::main(&[&[tools.display().to_string()], &args[1..]].concat()), // the tools folder first, then its words
        "health-check" => return healthcheck::main(&tools, &args[1..]), // exit 1 is red
        "health-loop" => return control::healthloop::main(&tools), // it never ends
        "origin-lock" => return control::originlock::main(&tools, &args[1..]), // 2 a wrong call
        "tools-flight" => return toolsflight::main(&tools, &args[1..]),
        "live" => return livestream::main(&tools, &args[1..]), // the stream on stdin; exit 1 on a call with no answer file
        "changelog-merge" | "ratchet-merge" => return MergeDriver::main(name, &args[1..]), // exit 1 is a conflict for git
        "egui-version" => return EguiVersion::main(&tools, &args[1..]), // always 0, so the skill always loads
        "queuedir" => return queuedir::main(&tools, &args[1..]), // 1 refused or not pushed
        "queue-add" => return queueadd::main(&tools, &args[1..]), // 1 refused, 2 a lane that is none
        "unpark" => return Unpark::main(&tools, &args[1..]),
        "vip" | "unvip" => return crate::queue::vip::Vip::main(&tools, args).print(), // 2 a wrong call, no such item, or no mark to take off
        "part-built" => return PartBuilt::main(&tools, &args[1..]), // 1 no fold or a wrong N
        "park" => return crate::ship::park::Park::main(&tools, &args[1..]), // 1 no item, 2 a wrong call
        "release" => return crate::ship::release::ReleaseCut::main(&tools, &args[1..]), // 0 whatever the cut did: queue.log says
        "push" => return crate::ship::push::Push::main(&tools, &args[1..]), // 1 not pushed, 2 a wrong call
        "ship" => return crate::ship::shipping::Shipping::main(&tools, &args[1..]), // 2 parked or a wrong call, 1 held back, not pushed or stopping
        "ship-docs" => return ShipDocs::main(&tools, &args[1..]), // 1 refused
        "session" => return crate::session::cmd::SessionCmd::main(&tools, &args[1..]), // 2 a wrong call, 1 its end not written
        "settings" => return crate::session::settingsline::SettingsLine::main(&tools, &args[1..]),
        "loop" => return crate::loops::cmd::LoopCmd::loop_main(&tools), // 0 stopped, 1 stopping
        "tools-loop" => return crate::loops::cmd::LoopCmd::main(&tools),
        "gate-ask" => return crate::loops::gate::GateAsk::main(&tools), // 0 there is room, 1 it waits
        "tools-land" => return crate::toolsland::ToolsLand::main(&tools, &args[1..]), // 0 landed or parked, 2 a wrong call
        "queue-propose" => return queuepropose::main(&tools, &args[1..]), // always 0: the item is queued alone whatever comes back
        "groom" => return groom::main(&tools, &args[1..]), // 1 refused or no such item, 2 a wrong call
        "docsweep" => return docsweep::main(&tools, &args[1..]), // 1 a wrong call or a record not written
        "check" => return Check::main(&tools, &args[1..]), // 0 every part passed, 1 one failed or left something behind, 2 a wrong call, 130 stopped
        "strings" => return Strings::main(&tools, &args[1..]), // 1 a hit or no words file, 2 a wrong call
        _ => {}
    }
    match run(&tools, args, board) {
        Some(Ok(said)) => {
            if !said.is_empty() {
                println!("{said}");
            }
            0
        }
        Some(Err(why)) => {
            eprintln!("{why}");
            why.exit_code()
        }
        None => {
            eprintln!("prw-dev run: no command {name}");
            2
        }
    }
}
