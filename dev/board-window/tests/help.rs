// `--help` and `-h` print the usage, exit 0, and make no folder (prw-dev and prw-dev progress).
use std::fs;
use std::path::Path;
use std::process::Command;

/// Runs the command in an empty temp folder: its exit code, what it printed, and what the folder holds after
fn run(name: &str, args: &[&str]) -> (Option<i32>, String, usize) {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("help-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_prw-dev")).args(args).current_dir(&dir).output().unwrap();
    let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    (out.status.code(), said, fs::read_dir(&dir).unwrap().count())
}

#[test]
fn help_prints_the_usage_and_makes_no_folder() {
    for (i, args) in [vec!["--help"], vec!["-h"], vec!["help"], vec!["progress", "--help"], vec!["progress", "-h"]].iter().enumerate() {
        let (code, said, left) = run(&i.to_string(), args);
        assert_eq!(code, Some(0), "{args:?}");
        assert!(said.contains("usage:"), "{args:?}: {said}");
        assert!(args[0] == "progress" || said.contains("prw-dev run help"), "{args:?}: {said}"); // the top usage names the commands
        assert_eq!(left, 0, "{args:?} made a folder");
    }
}

/// Starts the command with a window-opening chance and gives it 5 seconds: its exit code (None when it still ran, killed), what it printed
fn try_run(dir: &Path, args: &[&str]) -> (Option<i32>, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_prw-dev"))
        .args(args)
        .current_dir(dir)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let start = std::time::Instant::now();
    while child.try_wait().unwrap().is_none() && start.elapsed() < std::time::Duration::from_secs(5) {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let _ = child.kill();
    let out = child.wait_with_output().unwrap();
    (out.status.code(), String::from_utf8_lossy(&out.stderr).into_owned())
}

#[test]
fn an_unknown_command_opens_no_window_and_makes_no_folder() {
    // `prw-dev writing check README.md` (no `run`): `writing` is no tools folder; a folder without runner/ is none either
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("help-unknown-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("plain")).unwrap();
    for args in [vec!["writing", "check", "README.md"], vec!["plain"]] {
        let (code, said) = try_run(&dir, &args);
        assert_eq!(code, Some(2), "{args:?}: {said}");
        assert!(said.contains(&format!("unknown command {}", args[0])) && said.contains("usage:"), "{args:?}: {said}");
    }
    let mut left: Vec<_> = fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name()).collect();
    left.sort();
    assert_eq!(left, ["plain"], "a folder was made");
    assert_eq!(fs::read_dir(dir.join("plain")).unwrap().count(), 0, "plain/ was written into");
}
