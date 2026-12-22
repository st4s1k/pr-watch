pub mod agentspan;
pub mod artifact;
pub mod brokenlist;
pub mod brokentests;
pub mod buildcost;
pub mod chatsize;
pub mod check;
pub mod devedition;
pub mod devhome;
pub mod devsetup;
pub mod digadd;
pub mod digwait;
pub mod docsweep;
pub mod eguiversion;
pub mod endsession;
pub mod files;
pub mod gateset;
pub mod githubrelease;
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
pub mod measure;
pub mod mergedrivers;
pub mod mode;
pub mod optimizer;
pub mod overlap;
pub mod partbuilt;
pub mod queueadd;
pub mod queuedir;
pub mod queuepropose;
pub mod realtickets;
pub mod refactorfind;
pub mod replycheck;
pub mod say;
pub mod screenguard;
pub mod sessionmux;
pub mod setorder;
pub mod setsetting;
pub mod shipdocs;
pub mod sidebyside;
pub mod sizereminder;
pub mod sonar;
pub mod sonarissues;
pub mod sonarscan;
pub mod stagetask;
pub mod streamspan;
pub mod strings;
pub mod survived;
pub mod switches;
pub mod systemsday;
pub mod systemsrun;
pub mod targetsweep;
pub mod testsweep;
pub mod told;
pub mod toolsflight;
pub mod trace;
pub mod tracetally;
pub mod unpark;
pub mod usage;
pub mod windowstest;

use crate::control;
use crate::loops::digs;
use crate::queue::priority::{Priorities, Setter};
use crate::queue::Queue;
use crate::ship::lints::{self, Lints};
use crate::Error;
use buildcost::BuildCost;
use check::Check;
use devsetup::Setup;
use eguiversion::EguiVersion;
use endsession::EndSession;
use gateset::GateSet;
use lanemark::LaneMark;
use limitalert::LimitAlert;
use mergedrivers::MergeDriver;
use partbuilt::PartBuilt;
use replycheck::ReplyCheck;
use say::Say;
use screenguard::ScreenGuard;
use setorder::SetOrder;
use setsetting::SetSetting;
use shipdocs::ShipDocs;
use sizereminder::SizeReminder;
use stagetask::StageTask;
use std::path::{Path, PathBuf};
use strings::Strings;
use switches::Switches;
use targetsweep::TargetSweep;
use testsweep::TestSweep;
use unpark::Unpark;

const HELP: &[(&str, &str, &str)] = &[
    ("gate-set", "<json>", "the usage gate's file written whole: its fields now, the json's fields over them (mode, points, gap, pause_start, corner, keep_day, follow_line, spend, spend_until, spend_at, spend_end), e.g. '{\"spend\":4,\"spend_until\":\"tools\"}'."),
    ("mode", "[normal|away]", "the dev chat's mode in ~/.pr-watch/dev-mode.json: away takes no quiz and no push to the phone, a blocker becomes a topic raised at normal. No word prints the mode and, when away, the notes file ~/.pr-watch-dev/topics/away.md."),
    ("lane-mark", "<lane> <kind> <text>", "the devboard's Mark all seen: that lane's mark of that kind kept in state/lane-<lane>.json."),
    ("endsession", "<pid> <session id|runner> [<pid> <session id|runner> ...]", "the devboard's End and Clean up on its Sessions card: each pid ended only while it is still that session."),
    ("set-setting", "<runner|bugs|testfix|tools|refactor> <part> [value] | <groom|dig|docsweep|docsfull|doctor|triage|finder|optimizer|retry|queue-add> <model|effort|source> <value> | <groom|dig|docsweep|docsfull|doctor|triage|finder|optimizer|retry|queue-add> <source word> <model|effort> <value> | keep-logs-days <7 to 365> | by-size <source word> <plan|build|review> <S|M|L|XL> <model|effort> <value> | auto-update <on|off> | autoScaleWorkers <true|false>", "one runner or job setting changed in state/sessions.json (the devboard's presses run it); workflows takes true or false; cache-ttl takes 5m, 1h or default (the lane's Claude sessions' prompt cache time). The source words of by-size and job cells are the six of set-order."),
    ("source-switch", "<source word> on|off", "one source's switch on the devboard's Sources card, kept in state/sources-on.json; Claude API credit on starts the dollar count."),
    ("dev-edition", devedition::ARGS, devedition::HELP),
    ("overlap", "<item id | title start>", "each queued or later item, in any lane, that names a file the item names, with the shared files (the dev chat folds them by hand)."),
    ("groom-check", "[tick | tend | add <title>... | sweep [--now] | start]", "the queue groom's code checks over every lane, parked and later, no model: its flags the model sweep's short list (nothing dropped, nothing asked). tick: the watchdog's call, at most hourly and on a queue change; tend: later or parked items whose needs are done go back, a down runner whose lane holds an item starts; add: whether just-added items need the model; sweep: the model sweep's task when one is due (--now: the weekly one even when none is); start: the devboard's Run, the model sweep now in its own pr-watch-session, none while it runs."),
    ("sonar-up", "", "makes sure the local SonarQube (localhost:9000) is up before a scan, starting its stopped Docker container: exit 0 up, 3 it cannot be (one line says why)."),
    ("sonar-rescan", "[--quiet] [--project <key>] [--dir <path>] [--only <a,b>]", "scans origin/main (or a folder) into the local SonarQube and prints the open Reliability, Security and Maintainability counts and the gate; --quiet: the scan only; exit 3: Docker or the server is down, 1: the scan failed."),
    ("linux-test", "<worktree>", "cargo test of the folder's Rust workspace on Linux in one named Docker container (prw-linux-test-<lane>-<folder>-<hash>), always removed: at the end, on a failure, past its limit, or when the run is stopped.\nThe run goes in the pr-watch-session prw-linux-test-<lane>-<folder>-<hash>. A call waits up to 8 minutes.\nLast line: Linux: green, fails, timed out, skipped or still running. Exit 0 green, 1 not, 3 still running: run the same line again.\nThe whole output of the last run is in state/prw-linux-test-<lane>-<folder>-<hash>.out. <folder> is cut to its first 20 letters: the session name is part of a socket path of at most 103 bytes. A worktree's own prw-dev keeps its sessions inside its target, so the path is too long whatever the folder name: run it with the prw-dev on PATH."),
    ("windows-test", "<worktree> '<nextest filter>'", "the chosen tests of the folder's HEAD on GitHub's Windows, the twin of linux-test: HEAD goes to a branch windows-test/<lane>-<folder>-<hash> (through the pre-push strings check), rust.yml is dispatched with system windows and the filter, and the branch is always removed. Prints the failed and hung tests with their messages. A call waits up to 8 minutes; the run goes in the pr-watch-session prw-windows-test-<lane>-<folder>-<hash>. Uncommitted changes are not tested.\nLast line: Windows: green, fails, timed out, stopped or skipped, or still running. Exit 0 green, 1 not, 3 still running: run the same line again. GitHub refuses the dispatch (422) while the folder's rust.yml has no inputs: rebase onto main first. The whole log of the last run is in state/prw-windows-test-<lane>-<folder>-<hash>.out. <folder> is cut to its first 20 letters: the session name is part of a socket path of at most 103 bytes. A worktree's own prw-dev keeps its sessions inside its target, so the path is too long whatever the folder name: run it with the prw-dev on PATH."),
    ("systems-day", "", "the three systems' run on main's head, when it changed crates/ since the last one: a system that fails is a\nline in the log and a devboard notification (and a fix item in the App bugs lane when QUEUE_FIX_ITEMS in cmds/systemsday.rs is on),\none that is silent a line in the log. The watchdog starts it after each release (a new tag), in session pr-watch-systems."),
    ("refactor-find", "", "the Refactor lane's finder pass: with under 3 Refactor items queued, the worst code-health measures (long and complex functions, unused dependencies, clippy pedantic lints, and biggest files) fill the lane to 3, each item with its gain as a number, and once a week a session reads the three worst crates (Refactor finder in Jobs).\nThe watchdog starts it once a day, in session pr-watch-finder."),
    ("optimizer", "[start]", "the daily Optimizer pass: updates state/perf-scorecard.json, checks shipped fixes, opens S-bug tools items for failing steps and hook refusals, digs the top bottleneck, and auto-queues up to 2 dev-only tools items at high priority (Optimizer in Jobs). start: the devboard's Run now in session pr-watch-optimizer."),
    ("tests", "", "the tests job: each new release tested beside the builds, one at a time; what still fails in the rerun is queued for the tests runner.\nIts state is in state/tests-job.json. start starts it."),
    ("watch", "", "the watchdog: every lane's trouble gets a doctor session (specs/watchdog.md). start starts it."),
    ("errors", "", "the errors loop: PR Watch's new error records triaged by one short session per batch (state/errors.json). start starts it."),
    ("errorwatch", "--take|--outcome|--back|--settle|--ack|--untake|--clear-shown ...", "the installed PR Watch's error records, for the errors loop and the board's Errors card. One call at a time, under a lock.\nA wrong call says each option."),
    ("git-hooks", "", "the git hooks installed: dev-git-hook linked as commit-msg, pre-commit, pre-push and post-merge in state/git-hooks, and core.hooksPath set to that folder (prw-dev run setup githooks)."),
    ("live-after", "<sha> [part]...", "what the post-merge hook starts after a pull: the program built from main, then setup with the parts the pulled commits named (none: the build alone). Its output is in state/live-after.log."),
    ("side-by-side", "<built.png> <mockup.png> --out <picture.png>", "the built part next to its accepted mockup, in one picture (-h lists every option)."),
    ("setup", "[part]...", "this Mac ready to develop from this clone: the parts work, state, agent, board, hooks, memory, githooks, rust, sonar, ci, macos, check, or only those named; changes only what is missing, says what it did; exit 0 ready, 1 something still needed, 2 a wrong call."),
    ("set-order", "<plan|build> add <source word> | remove|up|down <n> | build mirror on|off | gate-fallback on|off | pin <source word|auto>", "the Sources card's Plan order or Build order changed in state/sources.json (the devboard's presses run it); n counts from 1. build mirror on makes Build follow the Plan order and refuses any other build change; off gives Build its own saved list back. gate-fallback on|off sets whether a source paused by the usage gate falls back to the next subscription (off by default). pin <source word|auto> pins every Auto lane and job to one source with no fallback, or returns to priority order while keeping saved Plan and Build lists untouched. The source words are api, subscription, antigravity-claude-subscription, antigravity-gemini-subscription, antigravity-claude-api and antigravity-gemini-api."),
    ("source", "<runner|bugs|testfix|tools|refactor> <order|subscription|api|antigravity>", "what a runner's sessions run on, as the board's Settings radio sets it (the maintainer, 2026-10-25); \"runner\" is the feature runner."),
    ("session-size-reminder", "", "the dev session's UserPromptSubmit hook: from 250,000 tokens of chat it asks the session to save progress and run /handover, again at every 25,000 more; from 300,000 it asks for /handover in that reply. Never blocks."),
    ("compact-hold", "", "the dev session's PreCompact hook for an automatic compaction: exit 2 holds it while the dev chat is under 800,000 tokens, so the chat hands over first, and the next prompt is reminded again. Exit 0 above that, in every other session, and when the chat's size cannot be read."),
    ("trace", "<item|session|sums|slow|tokens> [words] [--day YYYY-MM-DD]", "the dev tools' trace, today's or a kept day's. item <title or id>: that item's spans in start order, with its streams and hooks. session <name|sid>: one session's. sums: count, minutes and fails by lane and step. slow [n]: the n longest spans, 10 by default. tokens: count, M tokens and $ by kind."),
    ("agent-span", "", "the dev chat's SubagentStop hook: one agent span in state/trace.log, with the agent's turns, tokens, cost and time, read from its transcript."),
    ("reply-check", "", "the dev chat's Stop hook: a pick (\"my pick is\") in the last reply needs \"because\" and \"downside\" in its paragraph or the next, else it exits 2 and says what is missing. Never loops: it nudges once."),
    ("chat-room", "", "the dev chat's UserPromptSubmit hook: the week used, the week's line and the room it climbs to the next 07:00, as context on each prompt. While the dev mode is not normal, each prompt also carries the mode line; the first prompt after it returns to normal carries a recap line for the away notes. Never blocks."),
    ("buildcost", "[since]", "each runner build session's own time and cost since that answer-file stamp (like 20261007-0148): its stamp, model, how, minutes, main and subagent M units, agent logs, result."),
    ("limit-alert", "", "one macOS notification when a provider's usage limit really blocks, then it ends (it looks every 5 min)."),
    ("changelog-merge", "%O %A %B", "git's merge driver for pr-watch's CHANGELOG.md: main's file plus the item's new Unreleased sections on top; the result goes to %A."),
    ("screenguard", "", "the runner sessions' PreToolUse hook for Claude (Bash, Monitor) and agy (run_command, schedule): its JSON on stdin; a screen command, docker run or agy schedule is refused (stderr and exit 2 for Claude; JSON decision on stdout and exit 0 for agy)."),
    ("stage-task", "<stage folder>", "the runner sessions' PreInvocation hook for agy: atomically renames task.txt to task.given once and prints the userMessage reply JSON; prints {} and exits 0 otherwise."),
    ("egui-version", "[--accept]", "says whether the egui skill's references are for the latest egui crates (crates.io): one line, current or STALE. Always exit 0. --accept stamps the references with the latest versions, after they were rewritten for them."),
    ("measure", measure::ARGS, measure::HELP),
    ("github-release", githubrelease::ARGS, githubrelease::HELP),
    ("artifact", artifact::ARGS, artifact::HELP),
    ("progress", "[--since ISO|--all] [--peek] [--json] [--tests-job PATH] [--log PATH] [--gate PATH]", "/progress outside the dev board, for the progress skill: the same read as the board in plain lines; --json: what the runner reads; --peek: leave the look as it was."),
    ("health-check", "[--cached N]", "GitHub and each installed provider checked at once, state/health.json written, one line printed. Exit 0 green, 1 red; --cached N: the file while it is younger than N s."),
    ("tools-flight", "<stage> [--item TITLE] [--note WORDS] [--branch NAME] [--by hand|runner] [--if STAGE] [--failed WHAT] [--to FILE]", "the tools item in flight, for the board: state/standing-tools.json written whole (a temp file, then a rename). Stage: build, check, merge, live, done or clear."),
    ("live", "<answer file> [<label>]", "a headless session's stream, read from stdin, as one line per step on the screen, in state/live.log and in <answer file>.live; its final answer goes in <answer file>."),
    ("usage", "[--series | --figures | --gate [POINTS] [--cost C] [--running R] | --session SID.. | --since ISO | --calibrate W F WEEK_RESET WINDOW_RESET]", "no argument: the units used, the week in words, per day, the biggest sessions and the builds' share; --series: the week every 15 minutes as JSON, for the devboard's chart; --figures: the Usage card's numbers as JSON; --gate: before a build, exit 2 and the words why when it waits for room (R: what the builds running still spend, C: this build's cost, both in % of the week); --session: the units of those sessions alone; --since: all use since a moment; --calibrate: what /usage says now, W % of the week, F % of the 5 h window and when each resets."),
    ("target-sweep", "stamp <folder> | used <folder> | drop <folder> | drop --hook | net", "cargo's build files deleted once their use is over: stamp before a runner's build and used after it (cargo-sweep deletes what the build did not read, and the incremental files); drop: an ended worktree's target/ folders, unless in use (--hook: the SubagentStop hook's agent worktree); net: the watchdog's, at most hourly, a work folder's or agent worktree's target/ idle 24 h, or any not in use under 30 GB free. Each delete says its GB in queue.log; always exit 0 but a cargo-sweep error."),
    ("test-sweep", "<folder>", "what dead test processes left in the temp folder goes (prw-sandbox-<pid>-<n> and prw-alone-<pid> folders, and the session hosts they started): runs <folder>/target/debug/sweep-leftovers, the testkit's sweep, at the end of a session, a cargo check and a tests job run; says nothing when <folder> never built it."),
    ("pause", "[all|queue|bugs|testfix|tools|refactor|tests|groom|dig|docsweep|docsfull|doctor|errors|optimizer] [reason]", "the sessions stop now and go on at resume; suites and pushes go on. An optional reason is saved and logged.\nWith a runner: that runner only. tests: the suite running now ends, the newest release is tested at resume.\nWith a job (groom, dig, docsweep, docsfull, doctor, errors, optimizer): A job's next start waits, and a running session finishes."),
    ("say", "<lane> [--by <name>] \"<line>\"", "writes a step line for a lane worked by hand to queue.log and live.log."),
    ("plan", "<id> <folder> [--wrong <why>]", "plans a queued item built by hand, on its lane's plan model and effort for its size, and holds it from the runners for 12 hours at most: READY <plan file>, its lane, then the part's plan. Exit 1: no plan."),
    ("resume", "[queue|bugs|testfix|tools|refactor|tests|groom|dig|docsweep|docsfull|doctor|errors|optimizer]", "pause undone: the sessions go on where they were. A runner paused on its own stays so until its own resume."),
    ("pause-at", "<queue|bugs|testfix|tools|refactor> [<title> [reason]]", "that runner pauses before the item <title>, keeping an optional reason; no title takes the mark away (the board's ‖)."),
    ("status", "", "what runs, the tests job's state, who holds the lock on origin, and the log's last lines."),
    ("start-queue", "", "the feature runner alone runs (the board's Start on its row); the others stay as they are."),
    ("start-bugs", "", "the bug runner alone runs (the board's Start on its row); the others stay as they are."),
    ("start-testfix", "", "the tests runner alone runs (the board's Start on its row); the others stay as they are."),
    ("start-tools", "", "the tools runner alone runs (the board's Start on its row); the others stay as they are."),
    ("start-refactor", "", "the Refactor runner alone runs (the board's Start on its row); the others stay as they are."),
    ("start-tests", "", "the tests job runs, whatever turned it off (the board's Start on its card)."),
    ("stop-bugs", "[reason]", "the bug runner stops after the item it runs now, keeping an optional reason."),
    ("stop-testfix", "[reason]", "the tests runner stops after the item it runs now, keeping an optional reason."),
    ("stop-tools", "[reason]", "the tools runner stops after the item it runs now, keeping an optional reason."),
    ("stop-refactor", "[reason]", "the Refactor runner stops after the item it runs now, keeping an optional reason."),
    ("stop-tests", "", "end the tests job (start starts it); the watchdog leaves it off."),
    ("stop-errors", "", "end the errors loop (start starts it)."),
    ("unwatch", "", "end the watchdog (start starts it), e.g. before working on a stopped runner by hand."),
    ("start", "[sha]", "every loop that does not run starts: the watchdog, the health, errors and tests loops, the five runners.\nWith a sha, the feature runner tests and ships that built commit first."),
    ("boot", "", "at login, run by `prw-dev tray` (the LaunchAgent local.pr-watch-runner): start, unless you stopped them (the board's Stop)."),
    ("restart", "", "each runner that runs stops after its item and starts again (new runner files); one you stopped stays stopped."),
    ("restart-wait", "", "the end of restart, run in session pr-watch-restart: waits for each runner to end, then starts it again."),
    ("stop", "[reason]", "Stop after the current items: every loop finishes its item, then everything ends, keeping an optional reason (the board's Stop after)."),
    ("stop-all", "<now|after> [reason]", "the board's Stop. now: no session or push starts, a push under way finishes, then every loop and runner session ends.\nafter: each loop ends after its item, keeping an optional reason. start starts them all again."),
    ("stop-wait", "", "the end of stop-all, run in session pr-watch-stop: waits as Stop asked, then every loop ends."),
    ("health", "[--json]", "green (\"dev: green\", exit 0), or the dev side's problems, one line each (exit 1); --json: the same as {\"green\", \"problems\"}. Reads only."),
    ("health-loop", "", "the health loop: state/health.json every 30 s, the lock on origin renewed, the logs' daily step. start starts it."),
    ("origin-lock", "take", "the lock on origin taken or renewed before a build: nothing printed when this Mac holds it, else why no build starts."),
    ("attach", "<name>", "attaches the terminal to a running dev tool session (Ctrl-] detaches)."),
    ("screen", "<name>", "prints the current screen of a running dev tool session."),
    ("queue-add", queueadd::ARGS, queueadd::HELP),
    ("dig-add", "<topic> \"<brief>\"", "a waiting topic's dig queued in the queue's digs/ folder; the watchdog runs it as the Dig job"),
    ("dig-wait", digwait::DigWait::ARGS, digwait::DigWait::HELP),
    ("dig", "[start]", "one queued dig, open topics first, in its own session on the Dig job's model, effort and source: the watchdog's call in session pr-watch-dig; start: the devboard's Run now, at once, none while one runs"),
    ("queue-propose", queuepropose::ARGS, queuepropose::HELP),
    ("unpark", unpark::ARGS, unpark::HELP),
    ("groom", groom::ARGS, groom::HELP),
    ("docsweep", docsweep::ARGS, docsweep::HELP),
    ("priority", crate::queue::priority::ARGS, "set an item's priority. A lane builds the highest first. Urgent passes the usage gate and only the maintainer sets it (the devboard).\nFrom a shell it never sets urgent and never changes a priority the maintainer set. Use groom (the devboard) to hand a non-urgent level the maintainer set back to the groom."),
    ("priority-move", crate::queue::priority::MOVE_ARGS, "move a queued item before or after another one of its own priority, and keep that order (a drag on the devboard runs it).\nRefused across priorities."),
    ("part-built", "<N> <words>", "a fold's build says it finished part N: one line in the lane's log, \"part N of M built: <words>\" (M: the fold's part files).\nExit 1 when the lane builds no fold or N is out of range."),
    ("park", "<sha|-> <why> [title] [app|bugs|tests|tools]", "an item out of the queue: its file moves to ~/.pr-watch-dev/queue/parked/<lane>/ with the why, its build is kept at refs/parked/<slug>,\nand the queue goes on. The lane is the queue folder of the board's row."),
    ("release", "[again]", "main's head cut as the next release: it waits for the bugs queued at the last release, until that release is 12 hours old at the latest (3 hours while the usage gate holds the builds), then runs the full suite (red: nothing is cut).\nagain: a doctor's cut again, which does not wait for the bugs but runs the suite."),
    ("docs-pictures", "<repo> [--version <tag>] [--force]", "the docs pictures drawn again from the app and dev window test scenes once per full release (vX.Y.0), or on patch cuts when docs/screenshots.json has missing or stale entries, or with --force; changed pictures and docs/screenshots.json are staged.\nThe release cut runs it. Exit 0 also when a draw fails (said in the log, and a Stuck row until a draw works), 2 a wrong call."),
    ("push", "<sha>", "the doctor's push: that commit pushed to main, its bump kept for the next release; the item in flight leaves its queue too."),
    ("hand-push", "", "a push to main by hand: fetches, rebases the current branch on origin's main (--autostash) and starts the cloud's check of the commit. When the commit changes Rust, the quick checks (fmt, clippy, guard tests) run here beside the cloud's, and a red one cancels it. When the cloud gives no answer, the other cargo steps run here. It then takes its turn at the landing lock, checks again only when main moved, and pushes the checked commit to main under the ship lock.\nExit 1 on a clash, a failed check or a failed push."),
    ("ship", "<sha> [answer file] [title]", "a built commit's checks and push, in a folder of its own that goes at the end. LANE names the runner that starts it; without it the ship is by hand.\nBy hand, a red check or a clash with main starts no session: it ends with what failed and its log, and the answer file gets that line.\nExit 0 shipped, 2 parked, 1 held back or not pushed. The answer file gets the word."),
    ("ship-docs", shipdocs::ARGS, shipdocs::HELP),
    ("check", check::ARGS, check::HELP),
    ("lints", lints::ARGS, lints::HELP),
    ("strings", strings::ARGS, strings::HELP),
    ("session", crate::session::cmd::ARGS, "one runner session in that folder (claude, or agy when the lane runs on Antigravity), until it answers or stops for good.\nIts end is written to the end file as JSON. Exit 0 written, 2 a wrong call, 1 the end could not be written."),
    ("settings", "[lane] [--stage plan|build] [--size S|M|L|XL] | --job <key> | [lane|--job <key>] --source", "a runner's or a job's session settings from state/sessions.json: \"<model> <effort> <workflows>\", or its source alone."),
    ("loop", "", "the runner loop for LANE (feature, bug, tests, Refactor or tools), one queue item at a time; start runs it in pr-watch-session.\nFIRST: a built commit shipped first while the next item builds on it. Exit 0 stopped, 1 stopping (said why in queue.log: the watchdog looks)."),
    ("gate-ask", "", "a runner's ask at the usage gate before its next build (LANE names the runner): the build's cost and what the other runners' builds still spend, then `usage --gate`.\nOne ask at a time (state/.gate-ask); one let go leaves its claim (state/.gate-claims.json). Exit 0 there is room, 1 it waits (state/queue.log says why)."),
    ("tools-land", crate::toolsland::ToolsLand::ARGS, "the tools runner's second half by hand: land (its own check, one fix session, the push to main, the item out of its queue, the clone taking main),\npark (the item to parked/tools/ with the why, its branch kept) and settle (the clone takes main once nothing is in the way). Exit 0 done, parked too; 2 a wrong call."),
    ("queuedir", "<ensure|sync|done|fold|drop|remove|replace|replace-part|drop-part|park|retry|unpark|later|move|queue-it> ...", "the queue folder by hand and for the runner, one commit on branch queue pushed at once: ensure (the worktree there), sync (files written by hand committed, the branch pulled and pushed), done <lane> <name> <sha>, fold <lane> <size> <title> <id> <id>..., drop <lane> <name> <why>, remove <lane> <name> <word>, replace <lane> <name> <file> [sha], replace-part <lane> <name> <part> <file>, drop-part <lane> <name> <part> <why>, park|retry|later <lane> <name> <why>, unpark|queue-it <lane> <name>, move <lane> <name> <to lane>. Exit 0 when the change is on origin, 1 when refused or not pushed; a wrong call says each form."),
];

pub fn run(tools: &Path, args: &[String], board: bool) -> Option<Result<String, Error>> {
    let (name, rest) = args.split_first()?;
    let done = match name.as_str() {
        "usage" => usage::World::run(tools, rest),
        "trace" => trace::TraceViews::run(tools, rest),
        "set-setting" => SetSetting::run(tools, rest, board),
        "side-by-side" => sidebyside::run(tools, rest),
        "set-order" => SetOrder::run(tools, rest, board),
        "source" => source(tools, rest, board),
        "dev-edition" => devedition::DevEdition::run(tools, rest),
        "groom-check" => groomcheck::run(tools, rest),
        "queuedir" => queuedir::run(tools, rest),
        "target-sweep" => TargetSweep::run(tools, rest),
        "gate-set" => GateSet::run(tools, rest, board),
        "lane-mark" => LaneMark::run(tools, rest),
        "mode" => mode::Mode::new(tools).run(rest),
        "endsession" => EndSession::run(rest),
        "source-switch" => Switches::source(tools, rest),
        "overlap" => overlap::run(tools, rest),
        "test-sweep" => TestSweep::run(tools, rest),
        "priority" => Priorities::of(&Queue::at(tools))
            .set(rest, &Setter::Maintainer)
            .press(),
        "priority-move" => Priorities::of(&Queue::at(tools))
            .move_row(rest, &Setter::Maintainer)
            .press(),
        n if control::NAMES.contains(&n) => {
            control::World::press(tools, args, files::Who::of(board))
        }
        "git-hooks" => crate::githooks::GitHooks::install(tools),
        "park" => crate::ship::park::Park::press(tools, rest),
        "errorwatch" => crate::errors::watch::ErrorWatch::press(tools, rest),
        _ => return None,
    };
    Some(done)
}

const SOURCE_USAGE: &str = "usage: prw-dev run source <runner|bugs|testfix|tools|refactor> <order|subscription|api|antigravity>";

fn source(tools: &Path, rest: &[String], board: bool) -> Result<String, Error> {
    let (Some(runner), Some(value)) = (rest.first(), rest.get(1)) else {
        return Err(Error::Usage(SOURCE_USAGE.to_string()));
    };
    if !setsetting::RUNNERS.contains(&runner.as_str())
        || !setsetting::SOURCES.contains(&value.as_str())
    {
        return Err(Error::Usage(SOURCE_USAGE.to_string()));
    }
    SetSetting::run(
        tools,
        &[runner.clone(), "source".to_string(), value.clone()],
        board,
    )
}

fn block((name, args, help): &(&str, &str, &str)) -> String {
    format!("prw-dev run {name} {args}\n      {help}")
}

pub fn tools_folder() -> Option<PathBuf> {
    std::env::var_os("PR_WATCH_TOOLS")
        .or_else(|| std::env::var_os("PRW_DEV_TOOLS"))
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::current_exe()
                .ok()
                .and_then(|e| crate::program::Program::tools_of(&e))
        })
        .or_else(|| devhome::DevHome::mac().saved_tools())
}

pub fn trace_to(tools: &Path) {
    prw_core::trace::start(&devhome::DevHome::of(tools).join("state/trace.log"));
}

pub fn own_folder(word: &str) -> Option<PathBuf> {
    let tools = tools_folder()?;
    let (a, b) = (
        std::fs::canonicalize(word).ok()?,
        std::fs::canonicalize(&tools).ok()?,
    );
    (a == b).then_some(tools)
}

fn early(name: &str, args: &[String]) -> Option<i32> {
    match name {
        "screenguard" => Some(ScreenGuard::main()),
        "stage-task" => Some(StageTask::main(&args[1..])),
        "github-release" => {
            crate::nowindow::NoWindow::stay_out_of_the_dock();
            Some(githubrelease::GithubRelease::main(&args[1..]))
        }
        "measure" => Some(measure::Measure::main(&args[1..])),
        "artifact" => {
            crate::nowindow::NoWindow::stay_out_of_the_dock();
            Some(artifact::Artifact::main(&args[1..]))
        }
        _ => None,
    }
}

pub fn main(args: &[String]) -> i32 {
    let Some(name) = args.first() else {
        println!("{}", HELP.iter().map(block).collect::<Vec<_>>().join("\n"));
        return 2;
    };
    if name == "help" || args.get(1).is_some_and(|a| a == "--help") {
        let shown: Vec<String> = HELP
            .iter()
            .filter(|(n, _, _)| name == "help" || n == name)
            .map(block)
            .collect();
        println!("{}", shown.join("\n"));
        return 0;
    }
    if let Some(code) = early(name, args) {
        return code;
    }
    crate::nowindow::NoWindow::stay_out_of_the_dock();
    let Some(tools) = tools_folder() else {
        eprintln!("prw-dev run: no tools folder (set PR_WATCH_TOOLS)");
        return 1;
    };
    trace_to(&tools);
    let board = std::env::var("PRW_BY").is_ok_and(|v| v == "board");
    crate::pictures::chrome::Chrome::export();
    match name.as_str() {
        n if control::NAMES.contains(&n) => {
            return control::World::main(&tools, args, files::Who::of(board)).print()
        }
        "sonar-up" | "sonar-rescan" => return sonar::main(&tools, args),
        "dev-edition" => return devedition::DevEdition::main(&tools, &args[1..]),
        "linux-test" => return linuxtest::main(&tools, &args[1..]),
        "windows-test" => return windowstest::main(&tools, &args[1..]),
        "systems-day" => return systemsday::main(&tools),
        "refactor-find" => return refactorfind::main(&tools),
        "optimizer" => return optimizer::main(&tools, &args[1..]),
        "tests" => return crate::testsjob::TestsJob::main(&tools),
        "watch" => return crate::watchdog::watch::Watch::main(&tools),
        "errors" => return crate::errors::ErrorsLoop::main(&tools),
        "errorwatch" => return crate::errors::watch::ErrorWatch::main(&tools, &args[1..]),
        "setup" => return Setup::main(&tools, &args[1..]),
        "live-after" => return crate::githooks::GitHooks::live_after(&tools, &args[1..]),
        "session-size-reminder" => return SizeReminder::main(&tools),
        "compact-hold" => return SizeReminder::compact_hold(&tools),
        "reply-check" => return ReplyCheck::main(),
        "agent-span" => return agentspan::AgentSpan::main(),
        "usage" if args[1..] == ["--gate".to_string()] => {
            return finish(
                name,
                Some(usage::gatehook::GateHook::run(&tools, &args[1..])),
            )
        }
        "chat-room" => return usage::chatroom::ChatRoom::main(&tools),
        "buildcost" => return BuildCost::main(&tools, &args[1..]),
        "limit-alert" => return LimitAlert::main(&tools),
        "progress" => {
            return crate::progress::Progress::main(
                &[&[tools.display().to_string()], &args[1..]].concat(),
            )
        }
        "health-check" => return healthcheck::main(&tools, &args[1..]),
        "health-loop" => return control::healthloop::main(&tools),
        "origin-lock" => return control::originlock::main(&tools, &args[1..]),
        "attach" => return sessionmux::SessionMux::attach(&tools, &args[1..]),
        "screen" => return sessionmux::SessionMux::screen(&tools, &args[1..]),
        "restart-session" => return sessionmux::SessionMux::restart_session(&tools, &args[1..]),
        "tools-flight" => return toolsflight::main(&tools, &args[1..]),
        "live" => return livestream::main(&tools, &args[1..]),
        "say" => return Say::main(&tools, &args[1..]),
        "plan" => return crate::loops::handplan::main(&tools, &args[1..]),
        "changelog-merge" => return MergeDriver::main(name, &args[1..]),
        "egui-version" => return EguiVersion::main(&tools, &args[1..]),
        "queuedir" => return queuedir::main(&tools, &args[1..]),
        "queue-add" => return queueadd::main(&tools, &args[1..]),
        "dig-add" => return digadd::DigAdd::main(&tools, &args[1..]),
        "dig-wait" => return digwait::DigWait::main(&tools, &args[1..]),
        "dig" => return digs::main(&tools, &args[1..]),
        "unpark" => return Unpark::main(&tools, &args[1..]),
        "priority" => {
            return Priorities::of(&Queue::at(&tools))
                .set(&args[1..], &Setter::of_env())
                .print()
        }
        "priority-move" => {
            return Priorities::of(&Queue::at(&tools))
                .move_row(&args[1..], &Setter::of_env())
                .print()
        }
        "part-built" => return PartBuilt::main(&tools, &args[1..]),
        "park" => return crate::ship::park::Park::main(&tools, &args[1..]),
        "release" => return crate::ship::release::ReleaseCut::main(&tools, &args[1..]),
        "docs-pictures" => return crate::ship::pictures::DocsPictures::main(&tools, &args[1..]),
        "push" => return crate::ship::push::Push::main(&tools, &args[1..]),
        "hand-push" => return crate::ship::handpush::HandPush::main(&tools, &args[1..]),
        "ship" => return crate::ship::shipping::Shipping::main(&tools, &args[1..]),
        "ship-docs" => return ShipDocs::main(&tools, &args[1..]),
        "session" => return crate::session::cmd::SessionCmd::main(&tools, &args[1..]),
        "settings" => return crate::session::settingsline::SettingsLine::main(&tools, &args[1..]),
        "loop" => return crate::loops::cmd::LoopCmd::loop_main(&tools),
        "gate-ask" => return crate::loops::gate::GateAsk::main(&tools),
        "tools-land" => return crate::toolsland::ToolsLand::main(&tools, &args[1..]),
        "queue-propose" => return queuepropose::main(&tools, &args[1..]),
        "groom" => return groom::main(&tools, &args[1..]),
        "docsweep" => return docsweep::main(&tools, &args[1..]),
        "check" => return Check::main(&tools, &args[1..]),
        "lints" => return Lints::main(&args[1..]),
        "strings" => return Strings::main(&tools, &args[1..]),
        _ => {}
    }
    finish(name, run(&tools, args, board))
}

fn finish(name: &str, done: Option<Result<String, Error>>) -> i32 {
    match done {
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
