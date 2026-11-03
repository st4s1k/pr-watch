// `--help` and `-h` print the usage, exit 0, and make no folder (board-window and board-window progress).
use std::fs;
use std::path::Path;
use std::process::Command;

/// Runs the command in an empty temp folder: its exit code, what it printed, and what the folder holds after
fn run(name: &str, args: &[&str]) -> (Option<i32>, String, usize) {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("help-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_board-window")).args(args).current_dir(&dir).output().unwrap();
    let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    (out.status.code(), said, fs::read_dir(&dir).unwrap().count())
}

#[test]
fn help_prints_the_usage_and_makes_no_folder() {
    for (i, args) in [vec!["--help"], vec!["-h"], vec!["progress", "--help"], vec!["progress", "-h"]].iter().enumerate() {
        let (code, said, left) = run(&i.to_string(), args);
        assert_eq!(code, Some(0), "{args:?}");
        assert!(said.contains("usage:"), "{args:?}: {said}");
        assert_eq!(left, 0, "{args:?} made a folder");
    }
}
