use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn world(name: &str, worktree: bool) -> (PathBuf, PathBuf) {
    let top = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("devhome-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&top);
    fs::create_dir_all(top.join("dev/state")).unwrap();
    fs::create_dir_all(top.join("home/state")).unwrap();
    if !name.ends_with("world") {
        fs::create_dir_all(top.join("dev/board-window")).unwrap();
        fs::write(top.join("dev/board-window/Cargo.toml"), "").unwrap();
    }
    if worktree {
        fs::create_dir_all(top.join("dev/board-window/target/dev-home/state")).unwrap();
        fs::write(top.join(".git"), "gitdir: elsewhere\n").unwrap();
    } else {
        fs::create_dir_all(top.join(".git")).unwrap();
    }
    (top.join("dev"), top.join("home"))
}

fn gate_set(tools: &Path, home: &Path) {
    let out = Command::new(env!("CARGO_BIN_EXE_prw-dev"))
        .args(["run", "gate-set", r#"{"mode":"calendar"}"#])
        .env("PR_WATCH_TOOLS", tools)
        .env("PR_WATCH_DEV_HOME", home)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn the_home_named_by_the_environment_holds_the_state() {
    let (tools, home) = world("named", false);
    gate_set(&tools, &home);
    assert!(home.join("state/gate.json").is_file());
    assert!(!tools.join("state/gate.json").exists());
}

#[test]
fn a_worktree_never_writes_the_named_home() {
    let (tools, home) = world("worktree", true);
    gate_set(&tools, &home);
    assert!(tools
        .join("board-window/target/dev-home/state/gate.json")
        .is_file());
    assert!(!home.join("state/gate.json").exists());
}

#[test]
fn no_file_joins_a_local_folder_to_the_tools_folder() {
    let joined = regex::Regex::new(r#"(tools(\(\)|_dir\(\))?|\bs\.t|\bt)\.join\("(state|sessions|usage|topics|mockups|shots|queue)["/]"#).unwrap();
    let mut found = Vec::new();
    let mut todo = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
    while let Some(dir) = todo.pop() {
        for entry in fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            let name = path.to_string_lossy().into_owned();
            if path.is_dir() {
                todo.push(path);
            } else if path.extension().is_some_and(|e| e == "rs")
                && !name.ends_with("cmds/devhome.rs")
                && !name.ends_with("cmds/devmove.rs")
                && !name.contains("/tests/")
            {
                for (n, line) in fs::read_to_string(&path)
                    .unwrap()
                    .lines()
                    .enumerate()
                    .filter(|(_, l)| joined.is_match(l))
                {
                    found.push(format!("{name}:{}: {}", n + 1, line.trim()));
                }
            }
        }
    }
    assert!(found.is_empty(), "joined by hand:\n{}", found.join("\n"));
}

#[test]
fn a_test_world_without_a_clone_never_writes_the_named_home() {
    let (tools, home) = world("world", false);
    fs::remove_dir_all(tools.join("../.git")).unwrap();
    gate_set(&tools, &home);
    assert!(tools.join("state/gate.json").is_file());
    assert!(!home.join("state/gate.json").exists());
}

#[test]
fn a_clone_takes_the_home_only_once_its_state_is_there() {
    let (tools, home) = world("once", false);
    fs::remove_dir_all(&home).unwrap();
    gate_set(&tools, &home);
    assert!(
        tools.join("state/gate.json").is_file(),
        "the clone keeps its own until the move"
    );
    fs::create_dir_all(home.join("state")).unwrap();
    gate_set(&tools, &home);
    assert!(home.join("state/gate.json").is_file());
}
