use crate::world::{bash, hook, limits, refused, world, KINDS};
use serde_json::json;

#[test]
fn a_refused_mv_is_told_to_use_git_mv_by_the_kind_that_may() {
    let (s, folder) = world();
    let build = limits("build", &folder, &[]);
    let told = bash(&s, &build, &folder, "mv a.txt b.txt");
    assert!(refused(&told));
    assert!(told.err.contains("Use git mv."), "{}", told.err);
    assert!(
        told.err.contains("git reads and git add, rm, mv"),
        "{}",
        told.err
    );
    let review = limits("review", &folder, &[]);
    let told = bash(&s, &review, &folder, "mv a.txt b.txt");
    assert!(refused(&told));
    assert!(!told.err.contains("git mv"), "{}", told.err);
    assert!(!told.err.contains("git reads and"), "{}", told.err);
}

#[test]
fn a_refused_rm_or_mv_says_a_new_file_is_git_added_first() {
    let (s, folder) = world();
    let build = limits("build", &folder, &[]);
    for command in ["mv a.txt b.txt", "rm a.txt"] {
        let told = bash(&s, &build, &folder, command);
        assert!(refused(&told));
        assert!(
            told.err.contains("A new file is git added first."),
            "{}",
            told.err
        );
    }
}

#[test]
fn a_session_reads_line_ranges_with_sed_n_print_only() {
    let (s, folder) = world();
    let build = limits("build", &folder, &[]);
    let run = |command: &str| bash(&s, &build, &folder, command);
    for command in [
        "sed -n 195,300p a.txt".to_string(),
        "sed -n 5p a.txt".to_string(),
        "sed -n '/foo/p' a.txt".to_string(),
        "sed -n '2,$p' a.txt".to_string(),
        format!("sed -n 1,3p {folder}/a.txt"),
    ] {
        assert_eq!(run(&command).code, 0, "{command}");
    }
    for command in [
        "sed -i s/a/b/ a.txt",
        "sed --in-place 1p a.txt",
        "sed -n 1p -i a.txt",
        "sed -n '1w out' a.txt",
        "sed -n '1,2w out' a.txt",
        "sed -n 1e a.txt",
        "sed -n '1r x' a.txt",
        "sed -n 1p;1w_out a.txt",
        "sed -n '/a\\/,/w x/p' a.txt",
        "sed -n 1p",
        "sed -n 1p /etc/passwd",
        "sed s/a/b/ a.txt",
        "sed -e 1p a.txt",
    ] {
        assert!(refused(&run(command)), "{command}");
    }
}

#[test]
fn a_session_may_print_its_folder_with_a_bare_pwd() {
    let (s, folder) = world();
    for kind in KINDS {
        let limits = limits(kind, &folder, &[]);
        let run = bash(&s, &limits, &folder, "pwd");
        assert_eq!(run.code, 0, "{kind}: {}", run.err);
    }
    let plan = limits("plan", &folder, &[]);
    for command in ["pwd -P", "pwd x"] {
        assert!(refused(&bash(&s, &plan, &folder, command)), "{command}");
    }
}

#[test]
fn a_plan_session_prints_the_numbers_of_matching_lines_with_sed_n_equals() {
    let (s, folder) = world();
    let plan = limits("plan", &folder, &[]);
    let run = |command: &str| bash(&s, &plan, &folder, command);
    for command in [
        "sed -n \"/Test: GoldenSignals/=\" a.txt".to_string(),
        "sed -n 5= a.txt".to_string(),
        "sed -n '$=' a.txt".to_string(),
        format!("sed -n '/a/=' {folder}/a.txt"),
    ] {
        let found = run(&command);
        assert_eq!(found.code, 0, "{command}: {}", found.err);
    }
    for command in [
        "sed -i '/a/=' a.txt",
        "sed -n = a.txt",
        "sed -n '1,3=' a.txt",
        "sed -n '/a/=;1w out' a.txt",
        "sed -n '/a/w out' a.txt",
        "sed -n 1e a.txt",
        "sed -n '1r x' a.txt",
        "sed '/a/=' a.txt",
        "sed -n '/a/=' /etc/passwd",
    ] {
        assert!(refused(&run(command)), "{command}");
    }
}

#[test]
fn a_build_kind_may_wait_for_another_build_but_not_sleep() {
    let (s, folder) = world();
    for kind in KINDS {
        let limits = limits(kind, &folder, &[]);
        let run = bash(&s, &limits, &folder, "prw wait-build");
        let background = hook(
            &s,
            &limits,
            &json!({"tool_name": "Bash", "tool_input": {"command": "prw wait-build", "run_in_background": true}, "cwd": folder}),
        );
        if ["fix", "conflict", "check", "build"].contains(&kind) {
            assert_eq!(run.code, 0, "{kind}: {}", run.err);
            assert_eq!(background.code, 0, "{kind} background: {}", background.err);
        } else {
            assert!(refused(&run), "{kind}: {}", run.err);
        }
    }
    let sleep = hook(
        &s,
        &limits("build", &folder, &[]),
        &json!({"tool_name": "Bash", "tool_input": {"command": "sleep 180", "run_in_background": true}, "cwd": folder}),
    );
    assert!(refused(&sleep), "{}", sleep.err);
}
