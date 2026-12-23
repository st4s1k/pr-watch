use std::fs;
use std::path::Path;
use std::process::Command;

fn run(name: &str, args: &[&str]) -> (Option<i32>, String, usize) {
    let dir =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("help-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_prw-dev"))
        .args(args)
        .current_dir(&dir)
        .env_remove("PR_WATCH_TOOLS")
        .output()
        .unwrap();
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.code(), said, fs::read_dir(&dir).unwrap().count())
}

#[test]
fn help_prints_the_usage_and_makes_no_folder() {
    for (i, args) in [
        vec!["--help"],
        vec!["-h"],
        vec!["help"],
        vec!["progress", "--help"],
        vec!["progress", "-h"],
    ]
    .iter()
    .enumerate()
    {
        let (code, said, left) = run(&i.to_string(), args);
        assert_eq!(code, Some(0), "{args:?}");
        assert!(said.contains("usage:"), "{args:?}: {said}");
        assert!(
            args[0] == "progress" || said.contains("prw-dev run help"),
            "{args:?}: {said}"
        );
        assert_eq!(left, 0, "{args:?} made a folder");
    }
}

fn try_run(dir: &Path, args: &[&str]) -> (Option<i32>, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_prw-dev"))
        .args(args)
        .current_dir(dir)
        .env_remove("PR_WATCH_TOOLS")
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let start = std::time::Instant::now();
    while child.try_wait().unwrap().is_none() && start.elapsed() < std::time::Duration::from_secs(5)
    {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let _ = child.kill();
    let out = child.wait_with_output().unwrap();
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn an_unknown_command_opens_no_window_and_makes_no_folder() {
    let dir =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("help-unknown-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("plain")).unwrap();
    for args in [vec!["writing", "check", "README.md"], vec!["plain"]] {
        let (code, said) = try_run(&dir, &args);
        assert_eq!(code, Some(2), "{args:?}: {said}");
        assert!(
            said.contains(&format!("unknown command {}", args[0])) && said.contains("usage:"),
            "{args:?}: {said}"
        );
    }
    let mut left: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    left.sort();
    assert_eq!(left, ["plain"], "a folder was made");
    assert_eq!(
        fs::read_dir(dir.join("plain")).unwrap().count(),
        0,
        "plain/ was written into"
    );
}

#[test]
fn no_word_makes_a_state_folder() {
    let dir =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("help-nostate-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    for args in [
        vec!["guard"],
        vec!["help"],
        vec!["queue-add"],
        vec!["queuedir"],
        vec!["run"],
        vec!["usage"],
        vec!["writing"],
        vec!["progress", "writing"],
    ] {
        let (_, said) = try_run(&dir, &args);
        assert_eq!(
            fs::read_dir(&dir).unwrap().count(),
            0,
            "{args:?} made a folder: {said}"
        );
    }
}

#[test]
fn another_folder_with_a_runner_is_not_written() {
    let dir =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("help-other-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("other/runner")).unwrap();
    for args in [vec!["other"], vec!["progress", "other"]] {
        let (code, said) = try_run(&dir, &args);
        assert_eq!(code, Some(2), "{args:?}: {said}");
    }
    let left: Vec<_> = fs::read_dir(dir.join("other"))
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(left, ["runner"], "other/ was written into");
}

#[test]
fn worker_settle_topics_and_flags_make_no_state_folder_in_another_folder() {
    let dir =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("help-hooks-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("other")).unwrap();
    for args in [
        vec!["worker", "take", "other"],
        vec!["settle", "save", "other"],
        vec!["topics", "start", "other"],
        vec!["topics", "list", "stray"],
        vec!["progress", "--peek", "--json"],
    ] {
        let (code, said) = try_run(&dir, &args);
        assert_eq!(code, Some(2), "{args:?}: {said}");
    }
    assert_eq!(
        fs::read_dir(dir.join("other")).unwrap().count(),
        0,
        "other/ was written into"
    );
    let left: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(left, ["other"], "a folder was made");
}

#[test]
fn every_prw_dev_run_command_in_agents_is_listed_by_help() {
    let (code, said, _) = run("agents-help", &["run", "help"]);
    assert_eq!(code, Some(0), "{said}");
    let listed: std::collections::BTreeSet<&str> = said
        .lines()
        .filter_map(|line| line.strip_prefix("prw-dev run "))
        .filter_map(|rest| rest.split_whitespace().next())
        .collect();
    assert!(!listed.is_empty(), "help listed no commands:\n{said}");

    let agents_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("agents");
    let mut missing = Vec::new();
    for entry in fs::read_dir(&agents_dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("md") {
            continue;
        }
        let body = fs::read_to_string(&path).unwrap();
        let mut rest = body.as_str();
        while let Some(pos) = rest.find("prw-dev run ") {
            rest = &rest[pos + "prw-dev run ".len()..];
            let Some(raw) = rest.split_whitespace().next() else {
                break;
            };
            let cmd = raw.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '-');
            if !cmd.is_empty() && !raw.starts_with('<') && !listed.contains(cmd) {
                missing.push(format!(
                    "{}: {cmd}",
                    path.file_name().unwrap().to_string_lossy()
                ));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "dev/agents/ names commands not in `prw-dev run help`: {missing:?}"
    );
}

#[test]
fn queuedir_help_names_every_verb() {
    let (_, forms, long) = prw_dev::cmds::HELP
        .iter()
        .find(|(name, _, _)| *name == "queuedir")
        .expect("queuedir in HELP");
    let listed: Vec<&str> = forms
        .trim_start_matches('<')
        .split('>')
        .next()
        .unwrap_or_default()
        .split('|')
        .collect();
    for verb in prw_dev::cmds::queuedir::VERBS {
        assert!(
            listed.contains(&verb),
            "{verb} missing from queuedir forms: {forms}"
        );
        assert!(
            long.contains(verb),
            "{verb} missing from queuedir help: {long}"
        );
    }
}
