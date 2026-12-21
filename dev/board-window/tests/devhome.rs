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

#[cfg(unix)]
#[test]
fn a_test_never_gets_the_real_dev_home_when_none_is_named() {
    let real = prw_dev::cmds::devhome::DevHome::real_user_home()
        .unwrap()
        .join(".pr-watch-dev");
    let first = prw_dev::cmds::devhome::DevHome::mac();
    assert_ne!(first.as_ref(), real.as_path());
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let second = prw_dev::cmds::devhome::DevHome::at(&home, None);
    assert_ne!(second.as_ref(), real.as_path());
}

#[cfg(unix)]
#[test]
fn the_guard_panics_naming_the_path_when_a_test_resolves_real_dev_home() {
    let real_home = prw_dev::cmds::devhome::DevHome::real_user_home().unwrap();
    let real = real_home.join(".pr-watch-dev");
    let hit = std::panic::catch_unwind(|| prw_dev::cmds::devhome::DevHome::at(&real_home, None));
    let Err(payload) = hit else {
        panic!("expected guard panic for {}", real.display());
    };
    let text = payload
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| payload.downcast_ref::<&str>().copied())
        .unwrap_or_default();
    assert!(
        text.contains(&real.display().to_string()),
        "guard panic must name {}: {text}",
        real.display()
    );
}

#[cfg(unix)]
#[test]
fn every_test_process_runs_on_a_temp_home_with_the_test_marker() {
    let real = prw_dev::cmds::devhome::DevHome::real_user_home().unwrap();
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    assert_ne!(home, real, "the tests run on the real HOME");
    let dev = std::env::var_os("PR_WATCH_DEV_HOME")
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
        .expect("PR_WATCH_DEV_HOME is set for every test");
    assert!(
        dev.starts_with(&home),
        "{} is not under {}",
        dev.display(),
        home.display()
    );
    assert!(
        std::env::var_os("PRW_DEV_UNDER_TEST").is_some_and(|v| !v.is_empty()),
        "PRW_DEV_UNDER_TEST is not set"
    );
}

#[cfg(unix)]
#[test]
fn a_program_a_test_starts_is_guarded_from_the_real_dev_home() {
    let real_home = prw_dev::cmds::devhome::DevHome::real_user_home().unwrap();
    let (tools, _) = world("child", false);
    assert!(
        std::env::var_os("PRW_DEV_UNDER_TEST").is_some_and(|v| !v.is_empty()),
        "PRW_DEV_UNDER_TEST is not set: prw-dev was not started on the real home"
    );
    let out = Command::new(env!("CARGO_BIN_EXE_prw-dev"))
        .args(["run", "health"])
        .env("PR_WATCH_TOOLS", &tools)
        .env("HOME", &real_home)
        .env_remove("PR_WATCH_DEV_HOME")
        .env_remove("NEXTEST_RUN_ID")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "the child ran on the real dev home");
    assert!(
        said.contains("test resolved real dev home"),
        "no guard in: {said}"
    );
}

#[test]
fn the_setup_script_hands_nextest_a_temp_home_and_the_test_marker() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("devhome-script-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let env_file = root.join("nextest.env");
    let out = Command::new(env!("CARGO_BIN_EXE_dev-day-fixture"))
        .arg(&root)
        .env("NEXTEST_ENV", &env_file)
        .env("GIT_CONFIG_COUNT", "1")
        .env_remove("GIT_CONFIG_KEY_0")
        .env_remove("GIT_CONFIG_VALUE_0")
        .env("GIT_CONFIG_GLOBAL", "/nowhere")
        .env("GIT_CONFIG_PARAMETERS", "'user.name'='Hostile'")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = fs::read_to_string(&env_file).unwrap();
    let value = |name: &str| {
        text.lines()
            .find_map(|line| line.strip_prefix(&format!("{name}=")))
            .map_or_else(|| panic!("no {name} in {text}"), PathBuf::from)
    };
    let home = value("HOME");
    assert!(home.starts_with(&root), "{text}");
    assert_eq!(value("PR_WATCH_DEV_HOME"), home.join(".pr-watch-dev"));
    assert!(
        text.lines().any(|line| line == "PRW_DEV_UNDER_TEST=1"),
        "{text}"
    );
    assert_eq!(value("GIT_CONFIG_GLOBAL"), home.join(".gitconfig"));
    for line in [
        "GIT_CONFIG_NOSYSTEM=1",
        "GIT_CONFIG_COUNT=0",
        "GIT_CONFIG_PARAMETERS=",
    ] {
        assert!(text.lines().any(|l| l == line), "no {line} in {text}");
    }
    let _ = fs::remove_dir_all(&root);
    let own = PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".gitconfig");
    let here = |name: &str| std::env::var_os(name).map(|v| v.to_string_lossy().into_owned());
    assert_eq!(here("GIT_CONFIG_GLOBAL"), Some(own.display().to_string()));
    assert_eq!(here("GIT_CONFIG_NOSYSTEM").as_deref(), Some("1"));
    assert_eq!(here("GIT_CONFIG_COUNT").as_deref(), Some("0"));
    assert_eq!(here("GIT_CONFIG_PARAMETERS").as_deref(), Some(""));
}

#[test]
fn the_suites_git_reads_only_its_own_settings() {
    let root =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("devhome-git-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let pairs = prw_dev::testhome::TestHome::pairs(&root).unwrap();
    let home = pairs
        .iter()
        .find(|(name, _)| *name == "HOME")
        .map(|(_, value)| PathBuf::from(value))
        .expect("the pairs name a HOME");
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .args(args)
            .current_dir(&home)
            .env("GIT_CEILING_DIRECTORIES", &root)
            .env("GIT_CONFIG_COUNT", "1")
            .env("GIT_CONFIG_KEY_0", "user.name")
            .env("GIT_CONFIG_VALUE_0", "Hostile")
            .env("GIT_CONFIG_GLOBAL", "/nowhere")
            .envs(pairs.iter().map(|(name, value)| (*name, value)))
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    assert_eq!(git(&["config", "--get", "user.name"]).trim(), "Test");
    let own = format!("file:{}", home.join(".gitconfig").display());
    let listed = git(&["config", "--list", "--show-origin"]);
    let others: Vec<&str> = listed
        .lines()
        .filter(|line| line.split('\t').next() != Some(own.as_str()))
        .collect();
    assert!(!listed.trim().is_empty(), "git listed no settings");
    assert!(
        others.is_empty(),
        "settings from elsewhere:\n{}",
        others.join("\n")
    );
    let _ = fs::remove_dir_all(&root);
}
