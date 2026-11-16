// What the build loop tells its sessions (it was runner/ts/buildloop.ts's prompts, with cargo.ts's, testbatch.ts's and
// testrules.ts's notes): runner/prompt.md or prompt-plan.md, then the runner's note: the base to build on, what is different
// for that lane, the test rule, the item. Word for word as node said them. The test rule is written once: WORK.md's
// "### Tests" section, read from the base commit (the maintainer, 2026-10-27: "no, drop the old switch, queue it").

use crate::program::PROGRAM;

/// What a build prompt says about cargo, for every lane that builds Rust: the feature, bug and Refactor runners
pub const CARGO_NOTE: &str = " Use cargo by its path, `$HOME/.cargo/bin/cargo`, never through PATH. Before READY, at the build folder root: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo nextest run <each test you wrote, by name>` must pass, never the whole suite (the runner's check runs it, one at a time on this Mac); the runner checks the same before it ships. Windows and Linux run once a day on main's head (board-window/src/cmds/systemsday.rs), never before a ship; if you must test on Linux, only through `prw-dev run linux-test <your build folder>` (one named container, always removed), never your own `docker run`. Your push is released at once (the maintainer, 2026-11-06): when it changes what the app ships, put its lines under `## Unreleased` in CHANGELOG.md; no version bump of your own.";

/// The Refactor runner's note, before the cargo words: an item that makes the code better and keeps what the app does
/// (DECISIONS "The Refactor lane makes the code better and changes no behaviour", 2026-11-08)
const REFACTOR_OWN: &str = " You are the REFACTOR runner: your build folder is ../pr-watch-work/refactor wherever the steps say dev/ or ../pr-watch-work/dev, and your fix folder is ../pr-watch-work/refactor-fix. Your item makes the code faster, simpler or closer to Rust's own idiom and changes no behaviour: its tests pass unchanged, and you change no test to make it so (add one only where the item asks). It names its gain as a number (ms saved, lines deleted, lints cleared): say the number in the commit. If the work needs a behaviour change, or the item has no number, end with FAILED and say so. If the item asks for a crate cycle, build nothing and end with FAILED <title> · crate cycle <a> -> <b> · who must answer: <who, in a few words>. Your review asks: does the type live in the crate that owns the job; does the diff add a crate edge; does it add text for a closed set; does it use its siblings' name and shape; does it read top-down.";

const BUG_NOTE: &str = " You are the BUG runner: your build folder is ../pr-watch-work/bugs wherever the steps say ../pr-watch-work/dev (never touch ../pr-watch-work/dev: the feature runner builds there), and your item is the first of the Bugs queue (dev/queue/bugs/), not the app queue (dev/queue/app/).";

pub const TESTS_RUNNER_NOTE: &str = " You are the TESTS runner: your build folder is ../pr-watch-work/testfix wherever the steps say ../pr-watch-work/dev (never touch ../pr-watch-work/dev or /bugs: other runners build there), and your item is the first of the tests queue (dev/queue/tests/), not the app queue: the runner moves it to dev/queue/done/tests/ when it ships, so use no `--changelog` in `prw-dev run ship-docs`, and write no CHANGELOG section: a test fix goes out with the next bugs or features release. A test of the app is yours to fix; dev/ is otherwise not.";

/// What the tests runner does in place of WORK.md's Tests section: its item is one failing test, so it runs that test and its
/// crate and never more (the maintainer, 2026-10-21: "it runs only the failing test's file to confirm a fix, never the full
/// suite"; the full suite is the tests job's)
pub const TESTS_NOTE: &str = "\n\nRUN ONE FILE, overrides steps 3 and 5 on running tests (the maintainer, 2026-10-21, on the tests runner: \"it runs only the failing test's file to confirm a fix, never the full suite\"): find why the test fails (its `cargo nextest run -E '...'` from the item, by `$HOME/.cargo/bin/cargo`, alone), fix the code or the test so it passes for the right reason, then run its crate once: `cargo nextest run -p <crate>`. Never the whole workspace and never another crate; the tests job tests the release. Write no page test of your own (a test that draws the dashboard or panel in a browser). A page test that is your item you fix like any test, alone. To load the Mac for a test, bound each loop by time (`perl -e 'alarm 120; 1 while 1'` or a loop that checks the clock), never a bare endless loop (2026-11-09: 40 of them spun for 6 hours).";

pub const TESTS_PLAN_NOTE: &str = "You are the TESTS runner: your folder is ../pr-watch-work/testfix wherever the steps say ../pr-watch-work/dev, and your item is the first of the tests queue (dev/queue/tests/): a failing test, to be run alone (its `cargo nextest run -E '...'`, then its crate: `cargo nextest run -p <crate>`), never the workspace. A page test that is your item is planned and fixed like any test. ";

const BUG_PLAN_NOTE: &str = "You are the BUG runner: your folder is ../pr-watch-work/bugs wherever the steps say ../pr-watch-work/dev, and your item is the first of the Bugs queue (dev/queue/bugs/). ";

pub const TESTS_HEAD: &str = "\n\nTESTS, WORK.md's Rules for building, word for word:\n";

/// A folder's name, as the prompts name it: what follows its last /
pub fn name_of(dir: &str) -> &str {
    let dir = dir.trim_end_matches('/');
    dir.rsplit('/').next().unwrap_or(dir)
}

/// A work folder as a session in the clone names it: ../pr-watch-work/<name> (the session's start puts the full path when
/// PR_WATCH_WORK names another place)
pub fn shown(dir: &str) -> String {
    format!("../pr-watch-work/{}", name_of(dir))
}

/// A builder from 2 up is told its own folders (" You are builder <n> …"; "" for builder 1, whose folders the lane's words name)
fn builder_note(dev: &str) -> String {
    let own = name_of(dev);
    let Some(n) = own.rsplit_once('-').map(|(_, n)| n).filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) else { return String::new() };
    format!(" You are builder {n} of this lane: wherever the steps or the note name the lane's build or fix folder, use ../pr-watch-work/{own} and ../pr-watch-work/{own}-fix; never touch the others, other builders work there.")
}

/// The lane's note in the build prompt, after the base: what is different for that runner (`lane`: LANE; the feature runner's
/// is the cargo words alone)
fn lane_note(lane: &str) -> String {
    match lane {
        "" => CARGO_NOTE.to_string(),
        "bugs" => format!("{BUG_NOTE}{CARGO_NOTE}"),
        "testfix" => TESTS_RUNNER_NOTE.to_string(),
        "refactor" => format!("{REFACTOR_OWN}{CARGO_NOTE}"),
        _ => String::new(),
    }
}

/// What an empty queue says while its runner waits for an item
pub fn idle_words(lane: &str) -> &'static str {
    match lane {
        "bugs" => "no bugs queued: waiting for one",
        "testfix" => "no tests queued: waiting for one",
        "refactor" => "no Refactor items queued: waiting for one",
        _ => "no features queued: waiting for one",
    }
}

/// The lane's words on tests: the tests runner's own, else WORK.md's Tests section, pasted word for word
fn test_note(lane: &str, tests: &str) -> String {
    match (lane, tests) {
        ("testfix", _) => TESTS_NOTE.to_string(),
        (_, "") => String::new(),
        _ => format!("{TESTS_HEAD}{tests}"),
    }
}

/// Where a build writes its item's new text: its file in the lane's queue folder is read only (a part built)
fn part_note(part: &str) -> String {
    format!(" Its file in dev/queue/<lane>/ is read only. A part built: write the item's whole new text (title, tag, body, its \"Built in <N> parts\" and each \"Part N built <date>: <what>\" line, Pinned and Queued lines) to {part}; the runner puts it in the item's file when your commit ships, and the item stays queued. The last part writes no file: the item leaves the queue when it ships.")
}

/// A fold's note: one item shipped in parts, the next unbuilt part built per session as its own commit, said by part-built (cmds/partbuilt.rs)
pub fn fold_note(parts: usize) -> String {
    if parts < 2 {
        return String::new();
    }
    format!("\n\nYour item is a fold of {parts} parts, listed in its \"Built in <N> parts\" line. Build the next unbuilt part only (the first with no \"Part N built\" line), one commit per part, as any item built in parts; the item stays queued for the next part. When the part is done, run `{{TOOLS}}/{PROGRAM} run part-built <N> <what it did, a few words>`.")
}

/// What a prompt is made for: the base commit, the build folder and the lane (LANE)
pub struct On<'a> {
    pub base: &'a str,
    pub dev: &'a str,
    pub lane: &'a str,
}

/// The build session's task: runner/prompt.md, then the runner's note. `tests`: WORK.md's Tests section at the base; `part`:
/// where the build writes its item's new text ("": nowhere)
pub fn build_prompt(prompt: &str, on: &On, tests: &str, item: &str, part: &str) -> String {
    let On { base, dev, lane } = on;
    let (folder, part) = (shown(dev), if part.is_empty() { String::new() } else { part_note(part) });
    format!(
        "{}\n\nRUNNER NOTE, overrides step 1's base: build on commit {base}, not origin/main: `git -C {folder} checkout -B <branch> {base}`.{} It holds the items before yours; one of them may still be tested and pushed meanwhile: do not wait for it and do not push. Read WORK.md and DECISIONS.md from ../pr-watch-work/dev after the checkout (this folder's may be one item behind).{}\n\nYour item: {item}{part}",
        prompt.trim_end(),
        format!("{}{}", lane_note(lane), builder_note(dev)),
        test_note(lane, tests)
    )
}

/// The plan session's task: runner/prompt-plan.md, then the runner's note (the base to read the code at, the plan's file, the
/// build's words when it found the last plan wrong)
pub fn plan_prompt(prompt: &str, on: &On, file: &str, wrong: &str, item: &str) -> String {
    let On { base, dev, lane } = on;
    let folder = shown(dev);
    let own = match *lane {
        "bugs" => BUG_PLAN_NOTE,
        "testfix" => TESTS_PLAN_NOTE,
        _ => "",
    };
    let note = builder_note(dev);
    let own = if note.is_empty() { own.to_string() } else { format!("{own}{} ", note.trim_start()) };
    let corrected = if wrong.is_empty() { String::new() } else { format!(" The build found your last plan wrong: {wrong}. Correct the plan.") };
    format!(
        "{}\n\nRUNNER NOTE: read the code at commit {base}, not origin/main: `git -C {folder} checkout --detach {base}` (a checkout to read in; edit and commit nothing there). {own}Read WORK.md and DECISIONS.md from {folder} after the checkout. Write the plan to {file}.{corrected}\n\nYour item: {item}",
        prompt.trim_end()
    )
}

/// The review session's task: runner/prompt-review.md, then the runner's note (the folder the commit is in, the commit, the file for the
/// finds; `refactor`: the Refactor lane's five questions too)
pub fn review_prompt(prompt: &str, folder: &str, sha: &str, file: &str, item: &str, refactor: bool) -> String {
    let five = if refactor { " This is a Refactor item: ask the five questions too." } else { "" };
    format!("{}\n\nRUNNER NOTE: review `git -C {folder} show {sha}`; edit and commit nothing; write the finds to {file}.{five}\n\nYour item: {item}", prompt.trim_end())
}

/// The "### Tests" heading and its lines up to the next "## " or "### " heading, trimmed; "" when there is none
pub fn tests_section(workmd: &str) -> String {
    let lines: Vec<&str> = workmd.split('\n').collect();
    let Some(from) = lines.iter().position(|line| line.trim() == "### Tests") else { return String::new() };
    let heading = |line: &&str| line.trim_start_matches('#').starts_with(' ') && line.starts_with("##");
    let rest = &lines[from + 1..];
    let end = rest.iter().position(heading).unwrap_or(rest.len());
    lines[from..=from + end].join("\n").trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEV: &str = "/w/pr-watch-work/dev";

    fn built(dev: &str, lane: &str, tests: &str) -> String {
        build_prompt("P", &On { base: "b", dev, lane }, tests, "X.", "")
    }

    #[test]
    fn the_tests_section_ends_at_the_next_heading() {
        let md = "## Rules\n\n### How to build\n\n- a\n\n### Tests\n\n- first\n- second\n\n### Commit and push\n\n- c\n";
        assert_eq!(tests_section(md), "### Tests\n\n- first\n- second");
        assert_eq!(tests_section("## Rules\n\n### How to build\n\n- a\n"), "");
        assert_eq!(tests_section("### Tests\n- last\n"), "### Tests\n- last");
    }

    #[test]
    fn the_build_prompt_is_the_prompt_then_the_runner_note() {
        let plain = build_prompt("PROMPT\n\n", &On { base: "base1", dev: DEV, lane: "tools" }, "", "An item.", "");
        assert_eq!(plain, "PROMPT\n\nRUNNER NOTE, overrides step 1's base: build on commit base1, not origin/main: `git -C ../pr-watch-work/dev checkout -B <branch> base1`. It holds the items before yours; one of them may still be tested and pushed meanwhile: do not wait for it and do not push. Read WORK.md and DECISIONS.md from ../pr-watch-work/dev after the checkout (this folder's may be one item behind).\n\nYour item: An item.");
        let both = built("/w/pr-watch-work/bugs", "bugs", "RULES");
        assert!(both.contains("`git -C ../pr-watch-work/bugs checkout -B <branch> b`. You are the BUG runner: "), "{both}");
        assert!(both.ends_with("one item behind).\n\nTESTS, WORK.md's Rules for building, word for word:\nRULES\n\nYour item: X."), "{both}");
    }

    #[test]
    fn each_lane_has_its_words_on_tests() {
        for lane in ["", "bugs"] {
            assert!(built(DEV, lane, "SECTION X").contains(&format!("{TESTS_HEAD}SECTION X\n\nYour item: X.")), "{lane}");
        }
        let fix = built(DEV, "testfix", "SECTION X");
        assert!(fix.contains(TESTS_NOTE) && !fix.contains("SECTION X"));
        assert!(!built(DEV, "", "").contains("word for word")); // no section: no TESTS part
    }

    #[test]
    fn the_tests_runner_runs_one_file_never_the_suite() {
        let p = build_prompt("PROMPT\n", &On { base: "base1", dev: "/w/pr-watch-work/testfix", lane: "testfix" }, "RULES", "x.a.A.test_b fails on v1.", "");
        assert!(p.contains("`git -C ../pr-watch-work/testfix checkout -B <branch> base1`. You are the TESTS runner: "), "{p}");
        assert!(p.contains("first of the tests queue (dev/queue/tests/)") && p.contains("no `--changelog` in `prw-dev run ship-docs`"));
        assert!(p.contains("its `cargo nextest run -E '...'` from the item") && p.contains("`cargo nextest run -p <crate>`"));
        assert!(p.contains("Never the whole workspace and never another crate") && p.ends_with("\n\nYour item: x.a.A.test_b fails on v1."));
        let plan = plan_prompt("P", &On { base: "b", dev: "/w/pr-watch-work/testfix", lane: "testfix" }, "/t/p.md", "", "X.");
        assert!(plan.contains("You are the TESTS runner: your folder is ../pr-watch-work/testfix ") && plan.contains("like any test. Read WORK.md"), "{plan}");
    }

    #[test]
    fn a_fold_is_told_to_say_each_part() {
        assert!(fold_note(3).contains("`{TOOLS}/board-window/target/release/prw-dev run part-built <N>") && fold_note(3).contains("fold of 3 parts"));
        assert_eq!(fold_note(1), "");
    }

    #[test]
    fn a_fold_builds_its_next_unbuilt_part_only_one_commit_per_part() {
        let note = fold_note(3);
        assert!(note.contains("next unbuilt part only") && note.contains("one commit per part"), "{note}");
        assert!(!note.contains("ONE commit") && !note.contains("Build them in that order"), "{note}");
    }

    #[test]
    fn a_builder_from_two_up_is_told_its_own_folders() {
        let first = built("/w/pr-watch-work/refactor", "refactor", "");
        assert!(first.contains("build folder is ../pr-watch-work/refactor wherever") && !first.contains("You are builder"));
        let second = built("/w/pr-watch-work/refactor-2", "refactor", "");
        assert!(second.contains("You are builder 2 of this lane") && second.contains("use ../pr-watch-work/refactor-2 and ../pr-watch-work/refactor-2-fix; never touch"));
        let bugs = built("/w/pr-watch-work/bugs-3", "bugs", "");
        assert!(bugs.contains("You are builder 3 of this lane") && bugs.contains("../pr-watch-work/bugs-3-fix"));
        let plan = plan_prompt("PLAN\n", &On { base: "b", dev: "/w/pr-watch-work/dev-2", lane: "" }, "/f", "", "X.");
        assert!(plan.contains("You are builder 2 of this lane") && plan.contains("../pr-watch-work/dev-2-fix; never touch the others, other builders work there. Read WORK.md"), "{plan}");
    }

    #[test]
    fn the_lanes_that_build_rust_have_the_cargo_words() {
        for lane in ["", "bugs", "refactor"] {
            assert!(built(DEV, lane, "").contains(CARGO_NOTE), "lane '{lane}'");
        }
        assert!(!built("/w/pr-watch-work/testfix", "testfix", "").contains(CARGO_NOTE));
        assert!(CARGO_NOTE.contains("by name") && !CARGO_NOTE.contains("`cargo test` must pass")); // only the tests it wrote
        assert!(CARGO_NOTE.contains("released at once") && CARGO_NOTE.contains("## Unreleased") && CARGO_NOTE.contains("linux-test"));
        assert!(REFACTOR_OWN.contains("names its gain as a number") && REFACTOR_OWN.contains("changes no behaviour"));
    }

    #[test]
    fn a_review_names_its_commit_its_file_and_for_a_refactor_the_five_questions() {
        let plain = review_prompt("REVIEW\n", "/w/pr-watch-work/dev", "abc1234", "/t/state/plans/x-review.md", "An item.", false);
        assert_eq!(plain, "REVIEW\n\nRUNNER NOTE: review `git -C /w/pr-watch-work/dev show abc1234`; edit and commit nothing; write the finds to /t/state/plans/x-review.md.\n\nYour item: An item.");
        assert!(review_prompt("R", "/f", "s", "/x", "I.", true).contains("/x. This is a Refactor item: ask the five questions too.\n\nYour item: I."));
    }

    #[test]
    fn a_plan_names_its_base_its_file_and_what_was_wrong() {
        let plan = plan_prompt("PLAN\n", &On { base: "main0", dev: DEV, lane: "bugs" }, "/t/state/plans/bugs-first.md", "no such file", "First.");
        assert!(plan.starts_with("PLAN\n\nRUNNER NOTE: read the code at commit main0, not origin/main: `git -C ../pr-watch-work/dev checkout --detach main0` (a checkout"), "{plan}");
        assert!(plan.contains("there). You are the BUG runner: your folder is ../pr-watch-work/bugs"), "{plan}");
        assert!(plan.ends_with("Write the plan to /t/state/plans/bugs-first.md. The build found your last plan wrong: no such file. Correct the plan.\n\nYour item: First."), "{plan}");
    }
}
