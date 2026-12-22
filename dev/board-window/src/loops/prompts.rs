use super::plan::PlanBuild;
use crate::program::PROGRAM;
use crate::ship::cargo::Cargo;
use crate::ship::cloudcheck::CloudCheck;

pub const CARGO_NOTE: &str = " Use cargo by its path, `$HOME/.cargo/bin/cargo`, never through PATH. Before READY, at the build folder root: `cargo fmt --check`, `{TOOLS}/board-window/target/release/prw-dev run lints <folder>` (each workspace folder you changed: `.`, `dev/board-window`, `dev/ticketboard/crates/ticketboard`) and `cargo nextest run <each test you wrote, by name>` must pass, never the whole suite (the runner's check runs it, one at a time on this Mac); the runner checks the same before it ships. Also before READY, the fast guard tests your change touches, each alone by its own filter, never the whole suite: after a change under `dev/board-window/src`, `cargo nextest run --manifest-path dev/board-window/Cargo.toml -E '<filter>'` with `test(/^partsheet::/)`, `test(/^string_errors::/)` and `test(/^world_roles::/)`; after a change to a Rust file under `crates/` or `dev/`, `cargo nextest run -p codeguard -E '<filter>'` with `test(/^code::code_shape::/)` and `test(/^code::code_comments::/)`. Windows and Linux run after each release, on main's head (board-window/src/cmds/systemsday.rs), never before a ship; if you must test on Linux, only through `prw-dev run linux-test <your build folder>` (the landing check's steps on the folder's committed HEAD, on GitHub's Linux; a nextest filter after the folder runs only those tests), never your own `docker run`. For an item that touches Windows code, `prw-dev run windows-test <your build folder> '<nextest filter>'` runs the chosen tests of the folder's committed HEAD on GitHub's Windows (rebase onto main first; it prints each failed and hung test with its message). Your push is released at once (the maintainer, 2026-11-06): when it changes what the app ships, put its lines under `## Unreleased` in CHANGELOG.md; no version bump of your own.";

const REFACTOR_OWN: &str = " You are the REFACTOR runner: your build folder is ../pr-watch-work/refactor wherever the steps say dev/ or ../pr-watch-work/dev, and your fix folder is ../pr-watch-work/refactor-fix. Your item makes the code faster, simpler or closer to Rust's own idiom and changes no behaviour: its tests pass unchanged, and you change no test to make it so (add one only where the item asks). It names its gain as a number (ms saved, lines deleted, lints cleared): say the number in the commit. If the work needs a behaviour change, or the item has no number, end with FAILED and say so. If the item asks for a crate cycle, build nothing and end with FAILED <title> · crate cycle <a> -> <b> · who must answer: <who, in a few words>. Your review asks: does the type live in the crate that owns the job; does the diff add a crate edge; does it add text for a closed set; does it use its siblings' name and shape; does it read top-down.";

const BUG_NOTE: &str = " You are the BUG runner: your build folder is ../pr-watch-work/bugs wherever the steps say ../pr-watch-work/dev (never touch ../pr-watch-work/dev: the feature runner builds there), and your item is the first of the Bugs queue ({DEV_HOME}/queue/bugs/), not the app queue ({DEV_HOME}/queue/app/).";

pub const TESTS_RUNNER_NOTE: &str = " You are the TESTS runner: your build folder is ../pr-watch-work/testfix wherever the steps say ../pr-watch-work/dev (never touch ../pr-watch-work/dev or /bugs: other runners build there), and your item is the first of the tests queue ({DEV_HOME}/queue/tests/), not the app queue: the runner moves it to {DEV_HOME}/queue/done/tests/ when it ships, so use no `--changelog` in `prw-dev run ship-docs`, and write no CHANGELOG section: a test fix goes out with the next bugs or features release. A test of the app is yours to fix; dev/ is otherwise not.";

pub const TESTS_NOTE: &str = "\n\nRUN ONE FILE, overrides steps 3 and 5 on running tests (the maintainer, 2026-10-21: the tests runner runs only the failing test's file to confirm a fix, never the full suite): find why the test fails (its `cargo nextest run -E '...'` from the item, by `$HOME/.cargo/bin/cargo`, alone), fix the code or the test so it passes for the right reason, then run its crate once: `cargo nextest run -p <crate>`. Never the whole workspace and never another crate; the tests job tests the release. Write no page test of your own (a test that draws the dashboard or panel in a browser). A page test that is your item you fix like any test, alone. To load the Mac for a test, bound each loop by time (`perl -e 'alarm 120; 1 while 1'` or a loop that checks the clock), never a bare endless loop (2026-11-09: 40 of them spun for 6 hours). A flaky item whose test passes every time, alone and in its crate, has nothing to fix: end with `FAILED <title> · no flake: <proof in one line>` (not PARKED): the runner moves it and the other items of its run to Later, and counts no park.";

pub const TESTS_PLAN_NOTE: &str = "You are the TESTS runner: your folder is ../pr-watch-work/testfix wherever the steps say ../pr-watch-work/dev, and your item is the first of the tests queue ({DEV_HOME}/queue/tests/): a failing test, to be run alone (its `cargo nextest run -E '...'`, then its crate: `cargo nextest run -p <crate>`), never the workspace. A page test that is your item is planned and fixed like any test. ";

const BUG_PLAN_NOTE: &str =
    "You are the BUG runner: your folder is ../pr-watch-work/bugs wherever the steps say ../pr-watch-work/dev, and your item is the first of the Bugs queue ({DEV_HOME}/queue/bugs/). ";

pub const TESTS_HEAD: &str = "\n\nTESTS, BUILDING.md's Rules for building, word for word:\n";

pub struct On<'a> {
    pub base: &'a str,
    pub dev: &'a str,
    pub lane: &'a str,
}

impl On<'_> {
    pub fn name_of(dir: &str) -> &str {
        let dir = dir.trim_end_matches('/');
        dir.rsplit('/').next().unwrap_or(dir)
    }

    pub fn shown(dir: &str) -> String {
        format!("../pr-watch-work/{}", Self::name_of(dir))
    }

    fn worker_note(dev: &str) -> String {
        let own = Self::name_of(dev);
        let Some(n) = own
            .rsplit_once('-')
            .map(|(_, n)| n)
            .filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        else {
            return String::new();
        };
        format!(" You are worker {n} of this lane: wherever the steps or the note name the lane's build or fix folder, use ../pr-watch-work/{own} and ../pr-watch-work/{own}-fix; never touch the others, other workers work there.")
    }

    fn lane_note(lane: &str) -> String {
        match lane {
            "" => CARGO_NOTE.to_string(),
            "bugs" => format!("{BUG_NOTE}{CARGO_NOTE}"),
            "testfix" => format!("{TESTS_RUNNER_NOTE}{CARGO_NOTE}"),
            "refactor" => format!("{REFACTOR_OWN}{CARGO_NOTE}"),
            _ => String::new(),
        }
    }

    pub fn idle_words(lane: &str) -> &'static str {
        match lane {
            "bugs" => "no bugs queued: waiting for one",
            "testfix" => "no tests queued: waiting for one",
            "refactor" => "no Refactor items queued: waiting for one",
            _ => "no features queued: waiting for one",
        }
    }

    fn touches_tests(item: &str) -> bool {
        let cleaned = item
            .to_ascii_lowercase()
            .replace("tests: none", "")
            .replace("test: none", "")
            .replace("no tests", "")
            .replace("no test", "");
        cleaned.contains("test")
    }

    fn test_note(lane: &str, tests: &str, item: &str) -> String {
        match (lane, tests) {
            ("testfix", _) => TESTS_NOTE.to_string(),
            ("refactor", _) | (_, "") => String::new(),
            _ if !Self::touches_tests(item) => String::new(),
            _ => format!("{TESTS_HEAD}{tests}"),
        }
    }

    fn part_note(part: &str) -> String {
        format!(" Its file in {{DEV_HOME}}/queue/<lane>/ is read only. Your item's words above are the newest: its file may be one part behind, with that part still in its checks. An item built in parts: build ALL its parts not yet built (the first with no \"Part N built\" line, then each next one), in order, in this one session: one commit per part, each with its tests, its subject \"<title before its colon>, part N: <what>\". Use the LSP tool (rust-analyzer is on) to look up names, types and signatures while you write, instead of compiling to find out. Write every part first. Then compile and test ONCE, fix what fails, and check again; the docs run once too, for the last commit. Then write the item's whole new text (title, tag, body, its \"Built in <N> parts\" and a \"Part N built <date>: <what>\" line for each part built, Pinned and Queued lines) to {part}; the runner puts it in the item's file when your last commit ships. With every part built the item leaves the queue then; if you must stop early (context or time) after some parts, write the file for those parts only and end READY with the last commit: the item stays queued and the next build goes on at the first unbuilt part. The runner reviews all your commits once.")
    }

    pub fn fold_note(parts: usize) -> String {
        if parts < 2 {
            return String::new();
        }
        format!("\n\nYour item is a fold of {parts} parts, listed in its \"Built in <N> parts\" line. Build every part not yet built (the first with no \"Part N built\" line, then each next one), in order, one commit per part, as any item built in parts. After each part's commit, run `{{TOOLS}}/{PROGRAM} run part-built <N> <what it did, a few words>`.")
    }

    pub fn parts_note(total: u32) -> String {
        if total < 2 {
            return String::new();
        }
        format!("\n\nYour item is built in {total} parts: plan all of them in this one file. Start with the notes every part shares. Then write one section per part, headed `## Part <N> (<size>): <title>`, in the item's part order. <size> is S, M, L or XL, the size of that part alone: the devboard's Parts list shows it, and it picks no model. One build session gets this whole plan and builds every part not yet built. Name each file by its path from the repo root. About 40 lines a part.")
    }

    pub fn replan_note(file: &str, n: u32, why: &str) -> String {
        format!("\n\nRE-PLAN: {file} holds your item's plan from an earlier part, and it does not fit part {n}: {why}. Edit that file, do not start over. Keep the sections that still hold, rewrite the ones that do not, and add the section part {n} needs.")
    }

    pub fn build_prompt(&self, prompt: &str, tests: &str, item: &str, part: &str) -> String {
        let On { base, dev, lane } = self;
        let (folder, part) = (
            Self::shown(dev),
            if part.is_empty() {
                String::new()
            } else {
                Self::part_note(part)
            },
        );
        format!(
            "{}\n\nRUNNER NOTE, overrides step 1's base: build on commit {base}, not origin/main: `git -C {folder} checkout -B <branch> {base}`.{}{} It holds the items before yours; one of them may still be tested and pushed meanwhile: do not wait for it and do not push. Read WORK.md and DECISIONS.md from ../pr-watch-work/dev after the checkout (this folder's may be one item behind).{}\n\nYour item: {item}{part}",
            prompt.trim_end(),
            Self::lane_note(lane),
            Self::worker_note(dev),
            Self::test_note(lane, tests, item)
        )
    }

    pub fn cloud_prompt(prompt: &str, item: &str, plan: &str, branch: &str, lane: &str) -> String {
        let plan = if plan.is_empty() {
            String::new()
        } else {
            PlanBuild::note(plan, "FAILED ")
        };
        let check = if matches!(lane, "" | "bugs" | "refactor" | "tools" | "testfix") {
            Self::full_check_note()
        } else {
            String::new()
        };
        format!(
            "{}\n\nYour item: {item}{plan}{check}\n\nYour branch: {branch}",
            prompt.trim_end()
        )
    }

    fn full_check_note() -> String {
        format!(
            "\n\nRUNNER NOTE, the full check: before READY, with your change committed, run each of these lines at the repo root:\n{}\nEach clippy line fails on any warning. All green: put `{CHECKED} <tree>` on the line before `READY`, where <tree> is what `git rev-parse HEAD^{{tree}}` prints for your change commit. Anything red or not run: leave that line out and still end READY. Never edit a test to make it pass on Linux.",
            Cargo::cloud_steps().join("\n"),
            CHECKED = CloudCheck::CHECKED
        )
    }

    pub fn plan_prompt(&self, prompt: &str, file: &str, wrong: &str, item: &str) -> String {
        let On { base, dev, lane } = self;
        let folder = Self::shown(dev);
        let own = match *lane {
            "bugs" => BUG_PLAN_NOTE,
            "testfix" => TESTS_PLAN_NOTE,
            _ => "",
        };
        let note = Self::worker_note(dev);
        let own = if note.is_empty() {
            own.to_string()
        } else {
            format!("{own}{} ", note.trim_start())
        };
        let corrected = if wrong.is_empty() {
            String::new()
        } else {
            format!(" The build found your last plan wrong: {wrong}. Correct the plan.")
        };
        format!(
            "{}\n\nRUNNER NOTE: read the code at commit {base}, not origin/main: `git -C {folder} checkout --detach {base}` (a checkout to read in; edit and commit nothing there). {own}Read WORK.md and DECISIONS.md from {folder} after the checkout. Write the plan to {file}.{corrected}\n\nYour item: {item}",
            prompt.trim_end()
        )
    }

    pub fn review_prompt(
        prompt: &str,
        folder: &str,
        (from, sha): (&str, &str),
        file: &str,
        item: &str,
        refactor: bool,
    ) -> String {
        let five = if refactor {
            " This is a Refactor item: ask the five questions too."
        } else {
            ""
        };
        format!("{}\n\nRUNNER NOTE: review `git -C {folder} log -p --reverse {from}..{sha}` (one commit, or one per part); edit and commit nothing; write the finds to {file}.{five}\n\nYour item: {item}", prompt.trim_end())
    }

    pub fn tests_rules(show: &mut dyn FnMut(&str) -> Option<String>) -> String {
        ["BUILDING.md", "WORK.md"]
            .iter()
            .find_map(|file| show(file))
            .map(|text| Self::tests_section(&text))
            .unwrap_or_default()
    }

    pub fn tests_section(rules: &str) -> String {
        let lines: Vec<&str> = rules.split('\n').collect();
        let Some(from) = lines.iter().position(|line| line.trim() == "### Tests") else {
            return String::new();
        };
        let heading =
            |line: &&str| line.trim_start_matches('#').starts_with(' ') && line.starts_with("##");
        let rest = &lines[from + 1..];
        let end = rest.iter().position(heading).unwrap_or(rest.len());
        lines[from..=from + end].join("\n").trim().to_string()
    }
}

#[cfg(test)]
#[path = "tests/prompts.rs"]
mod tests;
