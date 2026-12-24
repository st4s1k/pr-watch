use prw_dev::loops::prompts::{On, CARGO_NOTE, REFACTOR_OWN, TESTS_HEAD, TESTS_NOTE};

const DEV: &str = "/w/pr-watch-work/dev";

fn built(dev: &str, lane: &str, tests: &str) -> String {
    On {
        base: "b",
        dev,
        lane,
    }
    .build_prompt("P", tests, "X.", "")
}

#[test]
fn the_tests_section_ends_at_the_next_heading() {
    let md = "## Rules\n\n### How to build\n\n- a\n\n### Tests\n\n- first\n- second\n\n### Commit and push\n\n- c\n";
    assert_eq!(On::tests_section(md), "### Tests\n\n- first\n- second");
    assert_eq!(
        On::tests_section("## Rules\n\n### How to build\n\n- a\n"),
        ""
    );
    assert_eq!(
        On::tests_section("### Tests\n- last\n"),
        "### Tests\n- last"
    );
}

#[test]
fn the_build_prompt_is_the_prompt_then_the_runner_note() {
    let plain = On {
        base: "base1",
        dev: DEV,
        lane: "tools",
    }
    .build_prompt("PROMPT\n\n", "", "An item.", "");
    assert_eq!(plain, "PROMPT\n\nRUNNER NOTE, overrides step 1's base: build on commit base1, not origin/main: `git -C ../pr-watch-work/dev checkout -B <branch> base1`. It holds the items before yours; one of them may still be tested and pushed meanwhile: do not wait for it and do not push. Read BUILDING.md and DECISIONS.md from ../pr-watch-work/dev after the checkout (this folder's may be one item behind).\n\nYour item: An item.");
    assert!(!plain.contains("WORK.md"), "{plain}");
    let both = On {
        base: "b",
        dev: "/w/pr-watch-work/bugs",
        lane: "bugs",
    }
    .build_prompt("P", "RULES", "Fix X.\nTest: unit test.", "");
    assert!(
        both.contains(
            "`git -C ../pr-watch-work/bugs checkout -B <branch> b`. You are the BUG runner: "
        ),
        "{both}"
    );
    assert!(both.ends_with("one item behind).\n\nTESTS, BUILDING.md's Rules for building, word for word:\nRULES\n\nYour item: Fix X.\nTest: unit test."), "{both}");
}

#[test]
fn each_lane_has_its_words_on_tests() {
    for lane in ["", "bugs"] {
        let prompt = On {
            base: "b",
            dev: DEV,
            lane,
        }
        .build_prompt("P", "SECTION X", "Fix X.\nTest: add test.", "");
        assert!(
            prompt.contains(&format!(
                "{TESTS_HEAD}SECTION X\n\nYour item: Fix X.\nTest: add test."
            )),
            "{lane}"
        );
    }
    let fix = built(DEV, "testfix", "SECTION X");
    assert!(fix.contains(TESTS_NOTE) && !fix.contains("SECTION X"));
    assert!(!built(DEV, "", "").contains("word for word"));
}

#[test]
fn the_tests_runner_runs_one_file_never_the_suite() {
    let p = On {
        base: "base1",
        dev: "/w/pr-watch-work/testfix",
        lane: "testfix",
    }
    .build_prompt("PROMPT\n", "RULES", "x.a.A.test_b fails on v1.", "");
    assert!(p.contains("`git -C ../pr-watch-work/testfix checkout -B <branch> base1`. You are the TESTS runner: "), "{p}");
    assert!(
        p.contains("first of the tests queue ({DEV_HOME}/queue/tests/)")
            && p.contains("no `--changelog` in `prw-dev run ship-docs`")
    );
    assert!(
        p.contains("its `cargo nextest run -E '...'` from the item")
            && p.contains("`cargo nextest run -p <crate>`")
    );
    assert!(
        p.contains("Never the whole workspace and never another crate")
            && p.ends_with("\n\nYour item: x.a.A.test_b fails on v1.")
    );
    let plan = On {
        base: "b",
        dev: "/w/pr-watch-work/testfix",
        lane: "testfix",
    }
    .plan_prompt("P", "/t/p.md", "", "X.");
    assert!(
        plan.contains("You are the TESTS runner: your folder is ../pr-watch-work/testfix ")
            && plan.contains("like any test. Read BUILDING.md"),
        "{plan}"
    );
    assert!(!plan.contains("WORK.md"), "{plan}");
}

#[test]
fn a_fold_is_told_to_say_each_part() {
    assert!(
        On::fold_note(3)
            .contains("`{TOOLS}/board-window/target/release/prw-dev run part-built <N>")
            && On::fold_note(3).contains("fold of 3 parts")
    );
    assert_eq!(On::fold_note(1), "");
}

#[test]
fn a_fold_builds_every_part_not_yet_built_one_commit_per_part() {
    let note = On::fold_note(3);
    assert!(
        note.contains("every part not yet built") && note.contains("one commit per part"),
        "{note}"
    );
    assert!(
        !note.contains("next unbuilt part only") && !note.contains("ONE commit"),
        "{note}"
    );
}

#[test]
fn an_item_built_in_parts_is_told_to_write_all_parts_then_check_once() {
    let task = On {
        base: "b",
        dev: DEV,
        lane: "",
    }
    .build_prompt("P", "", "X.", "/t/state/items/x.part-1.item");
    for said in [
        "build ALL its parts not yet built",
        "one commit per part",
        "\"<title before its colon>, part N: <what>\"",
        "LSP tool (rust-analyzer is on)",
        "Write every part first. Then compile and test ONCE, fix what fails, and check again",
        "write the file for those parts only and end READY with the last commit",
        "the next build goes on at the first unbuilt part",
        "The runner reviews all your commits once",
    ] {
        assert!(task.contains(said), "{said}: {task}");
    }
    assert!(!task.contains("The last part writes no file"), "{task}");
}

#[test]
fn a_worker_from_two_up_is_told_its_own_folders() {
    let first = built("/w/pr-watch-work/refactor", "refactor", "");
    assert!(
        first.contains("build folder is ../pr-watch-work/refactor wherever")
            && !first.contains("You are worker")
    );
    let second = built("/w/pr-watch-work/refactor-2", "refactor", "");
    assert!(
        second.contains("You are worker 2 of this lane")
            && second.contains(
                "use ../pr-watch-work/refactor-2 and ../pr-watch-work/refactor-2-fix; never touch"
            )
    );
    let bugs = built("/w/pr-watch-work/bugs-3", "bugs", "");
    assert!(
        bugs.contains("You are worker 3 of this lane")
            && bugs.contains("../pr-watch-work/bugs-3-fix")
    );
    let plan = On {
        base: "b",
        dev: "/w/pr-watch-work/dev-2",
        lane: "",
    }
    .plan_prompt("PLAN\n", "/f", "", "X.");
    assert!(plan.contains("You are worker 2 of this lane") && plan.contains("../pr-watch-work/dev-2-fix; never touch the others, other workers work there. Read BUILDING.md"), "{plan}");
}

#[test]
fn the_lanes_that_build_rust_have_the_cargo_words() {
    for lane in ["", "bugs", "refactor", "testfix"] {
        assert!(built(DEV, lane, "").contains(CARGO_NOTE), "lane '{lane}'");
    }
    assert!(CARGO_NOTE.contains("by name") && !CARGO_NOTE.contains("`cargo test` must pass"));
    assert!(
        CARGO_NOTE.contains("released at once")
            && CARGO_NOTE.contains("## Unreleased")
            && CARGO_NOTE.contains("linux-test")
            && CARGO_NOTE.contains("windows-test")
    );
    assert!(
        REFACTOR_OWN.contains("names its gain as a number")
            && REFACTOR_OWN.contains("changes no behaviour")
    );
}

#[test]
fn the_tests_and_tools_builders_run_the_runners_fast_checks() {
    let tests = built("/w/pr-watch-work/testfix", "testfix", "");
    let tools = include_str!("../../../runner/prompt-tools.md");
    for said in [tests.as_str(), tools] {
        for check in [
            "cargo fmt --check",
            "run lints",
            "test(/^partsheet::/)",
            "test(/^string_errors::/)",
            "test(/^world_roles::/)",
            "-p codeguard`",
        ] {
            assert!(said.contains(check), "no '{check}' in:\n{said}");
        }
    }
}

#[test]
fn a_review_names_its_commit_its_file_and_for_a_refactor_the_five_questions() {
    let plain = On::review_prompt(
        "REVIEW\n",
        "/w/pr-watch-work/dev",
        ("base12", "abc1234"),
        "/t/state/plans/x-review.md",
        "An item.",
        false,
    );
    assert_eq!(plain, "REVIEW\n\nRUNNER NOTE: review `git -C /w/pr-watch-work/dev log -p --reverse base12..abc1234` (one commit, or one per part); edit and commit nothing; write the finds to /t/state/plans/x-review.md.\n\nYour item: An item.");
    assert!(On::review_prompt("R", "/f", ("b", "s"), "/x", "I.", true)
        .contains("/x. This is a Refactor item: ask the five questions too.\n\nYour item: I."));
}

#[test]
fn a_plan_names_its_base_its_file_and_what_was_wrong() {
    let plan = On {
        base: "main0",
        dev: DEV,
        lane: "bugs",
    }
    .plan_prompt(
        "PLAN\n",
        "/t/state/plans/bugs-first.md",
        "no such file",
        "First.",
    );
    assert!(plan.starts_with("PLAN\n\nRUNNER NOTE: read the code at commit main0, not origin/main: `git -C ../pr-watch-work/dev checkout --detach main0` (a checkout"), "{plan}");
    assert!(
        plan.contains("there). You are the BUG runner: your folder is ../pr-watch-work/bugs"),
        "{plan}"
    );
    assert!(plan.ends_with("Write the plan to /t/state/plans/bugs-first.md. The build found your last plan wrong: no such file. Correct the plan.\n\nYour item: First."), "{plan}");
}

#[test]
fn the_tests_rules_come_from_building_md() {
    fn at(files: &[(&str, &str)]) -> String {
        On::tests_rules(&mut |name| {
            files
                .iter()
                .find(|(file, _)| *file == name)
                .map(|(_, text)| text.to_string())
        })
    }
    let building = "### Tests\n\n- building's rule\n\n### Release\n";
    let work = "### Tests\n\n- work's rule\n\n### Release\n";
    let both = [("BUILDING.md", building), ("WORK.md", work)];
    assert_eq!(at(&both), "### Tests\n\n- building's rule");
    assert_eq!(at(&[("WORK.md", work)][..]), "");
    assert_eq!(at(&[][..]), "");
}

#[test]
fn the_replan_note_says_edit_the_file_and_names_why() {
    let note = On::replan_note(
        "/t/plans/x-parts.md",
        2,
        "the item's part list changed since the plan",
    );
    assert!(note.contains("RE-PLAN: /t/plans/x-parts.md holds your item's plan from an earlier part, and it does not fit part 2: the item's part list changed since the plan."), "{note}");
    assert!(
        note.contains("Edit that file, do not start over."),
        "{note}"
    );
}

#[test]
fn the_parts_note_asks_one_section_per_part_and_is_empty_for_one_part() {
    let note = On::parts_note(3);
    assert!(
        note.contains("Your item is built in 3 parts: plan all of them in this one file."),
        "{note}"
    );
    assert!(
        note.contains("one section per part, headed `## Part <N> (<size>): <title>`"),
        "{note}"
    );
    assert!(
        note.contains("<size> is S, M, L or XL, the size of that part alone: the devboard's Parts list shows it, and it picks no model."),
        "{note}"
    );
    assert!(
        note.contains(
            "One build session gets this whole plan and builds every part not yet built."
        ),
        "{note}"
    );
    assert_eq!(On::parts_note(1), "");
}

#[test]
fn cloud_prompt_has_branch_end_rule_plan_and_no_mac_paths() {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../runner/prompt-cloud.md");
    let own = std::fs::read_to_string(file).expect("the cloud prompt file");
    let task = On::cloud_prompt(
        &own,
        "Fix X.",
        "THE PLAN",
        "cloud/testfix/fix-x-2",
        "testfix",
    );
    assert!(task.contains("cloud/testfix/fix-x-2"), "{task}");
    assert!(task.contains("Fix X."), "{task}");
    assert!(task.contains("THE PLAN"), "{task}");
    assert!(task.contains("last line is `READY`"), "{task}");
    assert!(task.contains("last line is `FAILED <why>`"), "{task}");
    assert!(task.contains("Ask no questions"), "{task}");
    let nextest = format!("get.nexte.st/{}/linux", prw_dev::cmds::devsetup::NEXTEST);
    assert!(task.contains(&nextest), "{nextest}: {task}");
    for mac in [
        "$HOME/.cargo/bin",
        "linux-test",
        "wait-build",
        "prw-dev",
        "{DEV_HOME}",
        "{TOOLS}",
        "CARGO_INCREMENTAL",
        "pr-watch-work",
    ] {
        assert!(!task.contains(mac), "{mac} in {task}");
    }
    assert!(!On::cloud_prompt(&own, "Fix X.", "", "b", "").contains("PLAN NOTE"));
}

#[test]
fn a_cloud_prompt_asks_all_lanes_for_the_full_check() {
    let dev_test = format!(
        "cargo nextest run --no-fail-fast -p prw-app -p prw-window --features dev -E '{}'",
        prw_dev::ship::packages::DEV_FILTER
    );
    for lane in ["", "bugs", "refactor", "tools", "testfix"] {
        let task = On::cloud_prompt("OWN", "Fix X.", "", "b", lane);
        assert!(task.contains("CHECKED"), "{lane}: {task}");
        assert!(task.contains(&dev_test), "{lane}: {task}");
        assert!(
            task.contains(
                "cargo nextest run --no-fail-fast --manifest-path dev/board-window/Cargo.toml"
            ),
            "{lane}: {task}"
        );
        assert!(
            task.contains("cargo clippy --all-targets -- -D warnings"),
            "{lane}: {task}"
        );
        assert!(
            task.contains("cargo nextest run --no-fail-fast -p codeguard\n"),
            "{lane}: {task}"
        );
        assert!(!task.contains("--message-format"), "{lane}: {task}");
    }
    let other = On::cloud_prompt("OWN", "Fix X.", "", "b", "other");
    assert!(!other.contains("CHECKED"), "{other}");
    assert!(!other.contains(&dev_test), "{other}");
}

#[test]
fn tests_head_is_omitted_for_refactor_and_items_without_tests() {
    let refactor = On {
        base: "b",
        dev: DEV,
        lane: "refactor",
    }
    .build_prompt("P", "RULES", "Refactor foo.\nTest: keep tests green.", "");
    assert!(!refactor.contains(TESTS_HEAD), "{refactor}");

    let no_test = On {
        base: "b",
        dev: DEV,
        lane: "",
    }
    .build_prompt("P", "RULES", "Update README wording.", "");
    assert!(!no_test.contains(TESTS_HEAD), "{no_test}");

    let test_none = On {
        base: "b",
        dev: DEV,
        lane: "bugs",
    }
    .build_prompt("P", "RULES", "Docs tweak.\nTest: none", "");
    assert!(!test_none.contains(TESTS_HEAD), "{test_none}");

    let no_tests_phrase = On {
        base: "b",
        dev: DEV,
        lane: "",
    }
    .build_prompt("P", "RULES", "Docs tweak. No tests needed.", "");
    assert!(!no_tests_phrase.contains(TESTS_HEAD), "{no_tests_phrase}");

    let with_tests = On {
        base: "b",
        dev: DEV,
        lane: "",
    }
    .build_prompt("P", "RULES", "Fix parser.\nTest: unit test for parser.", "");
    assert!(
        with_tests.contains(&format!("{TESTS_HEAD}RULES")),
        "{with_tests}"
    );
}

#[test]
fn builder_prompts_and_building_md_require_full_edited_crate_tests_before_ready() {
    let files = [
        ("prompt.md", include_str!("../../../runner/prompt.md")),
        (
            "prompt-agy.md",
            include_str!("../../../runner/prompt-agy.md"),
        ),
        (
            "prompt-tools.md",
            include_str!("../../../runner/prompt-tools.md"),
        ),
        (
            "prompt-cloud.md",
            include_str!("../../../runner/prompt-cloud.md"),
        ),
        ("BUILDING.md", include_str!("../../../../BUILDING.md")),
    ];
    for (name, text) in files {
        assert!(
            text.contains("cargo nextest run -p <edited-crate>")
                || text.contains("cargo nextest run --manifest-path dev/board-window/Cargo.toml")
                || text.contains("cargo nextest run --manifest-path board-window/Cargo.toml"),
            "{name} must require running the full test suite of every edited crate before READY"
        );
        assert!(
            text.contains("READY"),
            "{name} must tie the full edited-crate test run to READY"
        );
    }
}
