use prw_dev::program::Program;
use prw_dev::ship::shipping::Shipping;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

struct RepoPair {
    main: PathBuf,
    main_tools: PathBuf,
    worktree_tools: PathBuf,
}

fn git(at: &Path, args: &[&str]) {
    let done = Command::new("git")
        .arg("-C")
        .arg(at)
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(["-c", "core.hooksPath=/dev/null"])
        .args(args)
        .output()
        .unwrap();
    assert!(done.status.success(), "git {args:?}: {done:?}");
}

fn repo_pair(name: &str) -> RepoPair {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("shiphandoff-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let main = dir.join("main");
    let worktree = dir.join("wt");
    fs::create_dir_all(main.join("dev")).unwrap();
    git(&main, &["init", "-q"]);
    git(&main, &["commit", "-q", "--allow-empty", "-m", "start"]);
    git(
        &main,
        &["worktree", "add", "-q", worktree.to_str().unwrap()],
    );
    fs::create_dir_all(worktree.join("dev")).unwrap();
    RepoPair {
        main_tools: main.join("dev"),
        worktree_tools: worktree.join("dev"),
        main,
    }
}

fn install_standin(main_tools: &Path, calls: &Path, exit_code: i32) -> PathBuf {
    let program = Program::of(main_tools);
    fs::create_dir_all(program.parent().unwrap()).unwrap();
    let script = format!(
        "#!/bin/sh\nprintf '%s|%s\\n' \"$PWD\" \"$*\" >> '{}'\nexit {exit_code}\n",
        calls.display()
    );
    fs::write(&program, script).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    program
}

#[test]
fn ship_from_worktree_hands_off_to_main_program_with_same_words_cwd_and_exit_code() {
    let pair = repo_pair("handoff");
    let calls = pair.main.parent().unwrap().join("calls.txt");
    std::env::remove_var("PR_WATCH_TOOLS");
    std::env::remove_var("PRW_DEV_TOOLS");
    install_standin(&pair.main_tools, &calls, 0);

    let args = vec![
        "abc1234".to_string(),
        "ans".to_string(),
        "Title".to_string(),
    ];
    let mut err = Vec::new();
    let code = Shipping::handoff(&pair.worktree_tools, &args, &mut err);

    assert_eq!(code, Some(0));
    let logged = fs::read_to_string(&calls).unwrap();
    let lines: Vec<&str> = logged.lines().collect();
    assert_eq!(lines.len(), 1);
    let cwd = fs::canonicalize(std::env::current_dir().unwrap()).unwrap();
    let expected_line = format!("{}|run ship abc1234 ans Title", cwd.display());
    assert_eq!(lines[0], expected_line);
    let stderr = String::from_utf8(err).unwrap();
    assert_eq!(stderr.lines().count(), 1);

    install_standin(&pair.main_tools, &calls, 1);
    let mut err_fail = Vec::new();
    let fail_code = Shipping::handoff(&pair.worktree_tools, &args, &mut err_fail);
    assert_eq!(fail_code, Some(1));
}

#[test]
fn ship_from_main_checkout_does_not_hand_off() {
    let pair = repo_pair("main");
    let calls = pair.main.parent().unwrap().join("calls.txt");
    std::env::remove_var("PR_WATCH_TOOLS");
    std::env::remove_var("PRW_DEV_TOOLS");
    install_standin(&pair.main_tools, &calls, 0);

    let args = vec!["abc1234".to_string()];
    let mut err = Vec::new();
    let code = Shipping::handoff(&pair.main_tools, &args, &mut err);

    assert_eq!(code, None);
    assert!(!calls.exists());
    assert_eq!(String::from_utf8(err).unwrap(), "");
}

#[test]
fn ship_with_pr_watch_tools_set_does_not_hand_off() {
    let pair = repo_pair("envset");
    let calls = pair.main.parent().unwrap().join("calls.txt");
    std::env::set_var("PR_WATCH_TOOLS", &pair.worktree_tools);
    std::env::remove_var("PRW_DEV_TOOLS");
    install_standin(&pair.main_tools, &calls, 0);

    let args = vec!["abc1234".to_string()];
    let mut err = Vec::new();
    let code = Shipping::handoff(&pair.worktree_tools, &args, &mut err);

    assert_eq!(code, None);
    assert!(!calls.exists());
    assert_eq!(String::from_utf8(err).unwrap(), "");
}

#[test]
fn ship_from_worktree_with_missing_main_program_exits_one_with_setup_command() {
    let pair = repo_pair("missing");
    std::env::remove_var("PR_WATCH_TOOLS");
    std::env::remove_var("PRW_DEV_TOOLS");

    let args = vec!["abc1234".to_string()];
    let mut err = Vec::new();
    let code = Shipping::handoff(&pair.worktree_tools, &args, &mut err);

    assert_eq!(code, Some(1));
    let stderr = String::from_utf8(err).unwrap();
    let expected_program = Program::of(&pair.main_tools);
    let expected_canonical = fs::canonicalize(pair.main)
        .unwrap()
        .join("dev")
        .join(prw_dev::program::PROGRAM);
    assert!(
        stderr.contains(&expected_program.display().to_string())
            || stderr.contains(&expected_canonical.display().to_string()),
        "stderr missing program path: {stderr}"
    );
    assert!(
        stderr.contains("prw-dev run setup board"),
        "stderr missing setup command: {stderr}"
    );
}

#[test]
fn main_checkout_resolves_from_worktree_and_main_checkout() {
    let pair = repo_pair("helper");
    let expected = fs::canonicalize(&pair.main).unwrap();

    let from_wt = Program::main_checkout(&pair.worktree_tools).unwrap();
    assert_eq!(fs::canonicalize(from_wt).unwrap(), expected);

    let from_main = Program::main_checkout(&pair.main_tools).unwrap();
    assert_eq!(fs::canonicalize(from_main).unwrap(), expected);
}
