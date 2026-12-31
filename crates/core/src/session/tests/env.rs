#![cfg(unix)]

use super::{stand_in_from, trust};
use prw_types::fresh_dir;
use prw_types::paths::ENTRIES;
use prw_types::statedir::StateDir;
use serde_json::Value;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

fn scratch_home(name: &str) -> PathBuf {
    let home = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&home);
    fs::create_dir_all(&home).unwrap();
    std::env::set_var("HOME", &home);
    home
}

fn mode_of(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[test]
fn trust_keeps_private_mode_and_existing_keys() {
    let home = scratch_home("trust-private");
    let file = home.join(".claude.json");
    let folder = home.join("repo");
    fs::create_dir_all(&folder).unwrap();
    fs::write(&file, r#"{"keep": 1}"#).unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();

    trust(&folder).unwrap();

    assert_eq!(mode_of(&file), 0o600);
    let kept: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(kept["keep"], 1);
    assert_eq!(
        kept["projects"][folder.to_string_lossy().as_ref()]["hasTrustDialogAccepted"],
        true
    );
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn trust_tightens_group_readable_mode_to_private() {
    let home = scratch_home("trust-group");
    let file = home.join(".claude.json");
    let folder = home.join("repo");
    fs::create_dir_all(&folder).unwrap();
    fs::write(&file, "{}").unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o640)).unwrap();

    trust(&folder).unwrap();

    assert_eq!(mode_of(&file), 0o600);
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn trust_creates_missing_file_with_private_mode() {
    let home = scratch_home("trust-missing");
    let file = home.join(".claude.json");
    let folder = home.join("repo");
    fs::create_dir_all(&folder).unwrap();

    trust(&folder).unwrap();

    assert_eq!(mode_of(&file), 0o600);
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn trust_keeps_mode_across_two_calls() {
    let home = scratch_home("trust-twice");
    let file = home.join(".claude.json");
    let first = home.join("repo-one");
    let second = home.join("repo-two");
    fs::create_dir_all(&first).unwrap();
    fs::create_dir_all(&second).unwrap();
    fs::write(&file, "{}").unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();

    trust(&first).unwrap();
    trust(&second).unwrap();

    assert_eq!(mode_of(&file), 0o600);
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn endpoint_times_out_without_hanging() {
    let dir = fresh_dir("prw-env-timeout");
    let script = dir.join("docker");
    prw_types::program_file(&script, "#!/bin/sh\nsleep 3600\n");

    let out = super::endpoint_with(
        script.to_str().unwrap(),
        "orbstack",
        std::time::Duration::from_millis(100),
    );
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(out, None);
}

#[test]
fn trust_leaves_a_file_that_does_not_parse_as_it_was() {
    let home = scratch_home("trust-invalid");
    let file = home.join(".claude.json");
    let folder = home.join("repo");
    fs::create_dir_all(&folder).unwrap();
    fs::write(&file, r#"{"oauthAccount": {"half"#).unwrap();

    assert!(trust(&folder).is_err());

    assert_eq!(fs::read(&file).unwrap(), br#"{"oauthAccount": {"half"#);
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn trust_leaves_a_file_that_is_not_an_object_as_it_was() {
    let home = scratch_home("trust-array");
    let file = home.join(".claude.json");
    let folder = home.join("repo");
    fs::create_dir_all(&folder).unwrap();
    fs::write(&file, "[]").unwrap();

    assert!(trust(&folder).is_err());

    assert_eq!(fs::read(&file).unwrap(), b"[]");
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn trust_leaves_a_file_it_cannot_read_as_it_was() {
    let home = scratch_home("trust-unreadable");
    let file = home.join(".claude.json");
    let folder = home.join("repo");
    fs::create_dir_all(&folder).unwrap();
    fs::write(&file, r#"{"keep": 1}"#).unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o000)).unwrap();
    let refused = fs::read(&file).is_err();

    let result = trust(&folder);

    fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
    if refused {
        assert!(result.is_err());
        assert_eq!(fs::read(&file).unwrap(), br#"{"keep": 1}"#);
    } else {
        eprintln!("partly run: this user is not refused by a file mode");
    }
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn two_trusts_at_once_both_keep_their_mark() {
    let home = scratch_home("trust-parallel");
    let file = home.join(".claude.json");
    for round in 0..20 {
        let first = home.join(format!("one-{round}"));
        let second = home.join(format!("two-{round}"));
        fs::create_dir_all(&first).unwrap();
        fs::create_dir_all(&second).unwrap();
        fs::write(&file, r#"{"keep": 1}"#).unwrap();
        let (a, b) = (first.clone(), second.clone());
        let one = std::thread::spawn(move || trust(&a).unwrap());
        let two = std::thread::spawn(move || trust(&b).unwrap());
        one.join().unwrap();
        two.join().unwrap();
        let kept: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        for folder in [&first, &second] {
            assert_eq!(
                kept["projects"][folder.to_string_lossy().as_ref()]["hasTrustDialogAccepted"],
                true,
                "round {round}"
            );
        }
        assert_eq!(kept["keep"], 1);
    }
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn trust_waits_for_a_file_another_program_is_still_writing() {
    let home = scratch_home("trust-retry");
    let file = home.join(".claude.json");
    let folder = home.join("repo");
    fs::create_dir_all(&folder).unwrap();
    fs::write(&file, r#"{"keep": "#).unwrap();
    let late = file.clone();
    let writer = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(300));
        fs::write(&late, r#"{"keep": 1}"#).unwrap();
    });

    trust(&folder).unwrap();

    writer.join().unwrap();
    let kept: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(kept["keep"], 1);
    assert_eq!(
        kept["projects"][folder.to_string_lossy().as_ref()]["hasTrustDialogAccepted"],
        true
    );
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn trust_in_a_test_run_leaves_the_real_claude_json_and_its_lock_alone() {
    testkit::RealHome::refuse_as_home();
    let real = testkit::RealHome::path().unwrap();
    let file = real.join(".claude.json");
    let lock = real.join(".claude.json.prw.lock");
    let lock_before = lock.exists();
    let name = format!("prw-real-home-guard-{}", std::process::id());
    let folder = std::env::temp_dir().join(&name);
    fs::create_dir_all(&folder).unwrap();

    trust(&folder).unwrap();

    let after = fs::read_to_string(&file).unwrap_or_default();
    assert!(
        !after.contains(&name),
        "the real {} gained {name}",
        file.display()
    );
    assert_eq!(
        lock.exists(),
        lock_before,
        "the real lock {}",
        lock.display()
    );
    let _ = fs::remove_dir_all(&folder);
}

struct Logins {
    root: PathBuf,
    state: StateDir,
    yours: PathBuf,
    home: PathBuf,
}

impl Logins {
    fn new(name: &str) -> Self {
        let root = fresh_dir(&format!("prw-stand-in-{name}"));
        let state = StateDir::new(root.join("state"));
        let (yours, home) = (root.join("yours"), root.join("home/.docker"));
        for folder in [&*state, yours.as_path(), home.as_path()] {
            fs::create_dir_all(folder).unwrap();
        }
        Self {
            root,
            state,
            yours,
            home,
        }
    }

    fn helper(&self, name: &str) -> PathBuf {
        let at = self.root.join(name).join("docker-credential-osxkeychain");
        fs::create_dir_all(at.parent().unwrap()).unwrap();
        fs::write(&at, "#!/bin/sh\necho \"$1 $(cat)\"\nexit 3\n").unwrap();
        fs::set_permissions(&at, fs::Permissions::from_mode(0o755)).unwrap();
        at
    }

    fn stand_in(&self, helper: Option<&Path>) -> Option<PathBuf> {
        stand_in_from(
            &[self.yours.clone(), self.home.clone()],
            &self.state,
            helper,
        )
    }

    fn folder(&self) -> PathBuf {
        self.state.join("docker-bin")
    }

    fn link(&self) -> PathBuf {
        self.folder().join("docker-credential-desktop")
    }

    fn made(&self) -> Vec<String> {
        fs::read_dir(self.folder())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect()
    }
}

impl Drop for Logins {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn the_desktop_helper_of_a_session_answers_with_the_keychain_helper() {
    let logins = Logins::new("runs");
    fs::write(
        logins.yours.join("config.json"),
        r#"{"credsStore": "desktop"}"#,
    )
    .unwrap();
    let helper = logins.helper("bin");

    assert_eq!(logins.stand_in(Some(&helper)), Some(logins.folder()));

    assert_eq!(logins.made(), ["docker-credential-desktop"]);
    assert!(ENTRIES
        .iter()
        .any(|row| row.path == "docker-bin/docker-credential-desktop"));
    let mut ask = Command::new("/bin/sh");
    ask.args(["-c", r#"printf ghcr.io | "$0" get"#])
        .arg(logins.link());
    let answer = crate::process::run_raw(ask, "helper", Duration::from_secs(10)).unwrap();
    assert_eq!(String::from_utf8(answer.stdout).unwrap(), "get ghcr.io\n");
    assert_eq!(answer.code, 3);
}

#[test]
fn only_the_desktop_helper_among_the_hosts_gets_a_stand_in() {
    let logins = Logins::new("hosts");
    fs::write(
        logins.yours.join("config.json"),
        r#"{"credHelpers": {"a.example": "desktop", "b.example": "osxkeychain", "c.example": "ecr-login"}}"#,
    )
    .unwrap();

    let folder = logins.stand_in(Some(&logins.helper("bin")));

    assert_eq!(folder, Some(logins.folder()));
    assert_eq!(logins.made(), ["docker-credential-desktop"]);
}

#[test]
fn no_stand_in_is_made_when_no_config_names_the_desktop_helper() {
    let logins = Logins::new("not-named");
    let helper = logins.helper("bin");

    assert_eq!(logins.stand_in(Some(&helper)), None);
    fs::write(
        logins.yours.join("config.json"),
        r#"{"credsStore": "osxkeychain"}"#,
    )
    .unwrap();
    fs::write(
        logins.home.join("config.json"),
        r#"{"credHelpers": {"c.example": "ecr-login"}}"#,
    )
    .unwrap();
    assert_eq!(logins.stand_in(Some(&helper)), None);

    assert!(!logins.folder().exists());
}

#[test]
fn no_stand_in_is_made_without_a_keychain_helper() {
    let logins = Logins::new("no-helper");
    fs::write(
        logins.yours.join("config.json"),
        r#"{"credsStore": "desktop"}"#,
    )
    .unwrap();

    assert_eq!(logins.stand_in(None), None);

    assert!(!logins.folder().exists());
}

#[test]
fn the_config_in_the_home_folder_counts_beside_the_one_docker_config_names() {
    let logins = Logins::new("second-file");
    fs::write(
        logins.yours.join("config.json"),
        r#"{"credsStore": "osxkeychain"}"#,
    )
    .unwrap();
    let desktop = r#"{"credsStore": "desktop"}"#;
    fs::write(logins.home.join("config.json"), desktop).unwrap();

    let folder = logins.stand_in(Some(&logins.helper("bin")));

    assert_eq!(folder, Some(logins.folder()));
    assert_eq!(logins.made(), ["docker-credential-desktop"]);
    assert_eq!(
        fs::read_to_string(logins.home.join("config.json")).unwrap(),
        desktop
    );
}

#[test]
fn a_good_stand_in_stays_and_one_that_leads_elsewhere_is_replaced() {
    use std::os::unix::fs::MetadataExt;

    let logins = Logins::new("again");
    fs::write(
        logins.yours.join("config.json"),
        r#"{"credsStore": "desktop"}"#,
    )
    .unwrap();
    let gone = logins.helper("old");
    logins.stand_in(Some(&gone)).unwrap();
    let first = fs::symlink_metadata(logins.link()).unwrap().ino();

    logins.stand_in(Some(&gone)).unwrap();
    assert_eq!(
        fs::symlink_metadata(logins.link()).unwrap().ino(),
        first,
        "the good link was made again"
    );

    fs::remove_file(&gone).unwrap();
    let helper = logins.helper("new");
    assert_eq!(logins.stand_in(Some(&helper)), Some(logins.folder()));
    assert_eq!(fs::read_link(logins.link()).unwrap(), helper);

    fs::remove_file(logins.link()).unwrap();
    fs::write(logins.link(), "#!/bin/sh\nexit 0\n").unwrap();
    assert_eq!(logins.stand_in(Some(&helper)), Some(logins.folder()));
    assert_eq!(fs::read_link(logins.link()).unwrap(), helper);
    assert_eq!(logins.made(), ["docker-credential-desktop"]);
}

#[test]
fn a_stand_in_that_cannot_be_made_leaves_the_path_alone() {
    let logins = Logins::new("refused");
    fs::write(
        logins.yours.join("config.json"),
        r#"{"credsStore": "desktop"}"#,
    )
    .unwrap();
    fs::write(logins.folder(), "a file where the folder goes").unwrap();

    assert_eq!(logins.stand_in(Some(&logins.helper("bin"))), None);
}

#[test]
fn docker_env_creates_private_dir_and_config_file() {
    let root = fresh_dir("prw-docker-env-perms");
    let source = root.join("source-docker");
    fs::create_dir_all(&source).unwrap();
    fs::write(
        source.join("config.json"),
        r#"{"auths":{"ghcr.io":{"auth":"dXNlcjpwYXNz"}}}"#,
    )
    .unwrap();
    let state = StateDir::new(root.join("state"));
    fs::create_dir_all(&*state).unwrap();

    std::env::set_var("DOCKER_CONFIG", &source);
    std::env::set_var("DOCKER_HOST", "unix:///unused.sock");

    let vars = super::DockerEnv::new(&state).vars();
    let own = state.join("docker");
    let config = own.join("config.json");
    assert!(vars
        .iter()
        .any(|(k, v)| k == "DOCKER_CONFIG" && v == &own.display().to_string()));
    assert_eq!(mode_of(&own), 0o700);
    assert_eq!(mode_of(&config), 0o600);

    fs::set_permissions(&own, fs::Permissions::from_mode(0o755)).unwrap();
    fs::set_permissions(&config, fs::Permissions::from_mode(0o644)).unwrap();

    let vars_again = super::DockerEnv::new(&state).vars();
    assert!(vars_again
        .iter()
        .any(|(k, v)| k == "DOCKER_CONFIG" && v == &own.display().to_string()));
    assert_eq!(mode_of(&own), 0o700);
    assert_eq!(mode_of(&config), 0o600);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn in_agent_session_detects_session_and_cli_markers_but_ignores_tmux() {
    let clean = super::Processes::default();
    super::clear_agent_session_marks();
    std::env::set_var("TMUX", "/tmp/tmux-1000/default,123,0");
    assert!(!super::in_agent_session_in(40, &clean));

    for (key, value) in [
        ("PR_WATCH_BACKGROUND", "session-1"),
        ("PRW_SESSION_KIND", "chat"),
        ("CLAUDECODE", "1"),
        ("CLAUDE_CODE_ENTRYPOINT", "cli"),
        ("ANTIGRAVITY_CLI_ALIAS", "agy"),
        ("ANTIGRAVITY_AGENT", "1"),
    ] {
        super::clear_agent_session_marks();
        std::env::set_var(key, "   ");
        assert!(
            !super::in_agent_session_in(40, &clean),
            "blank {key} must not match"
        );
        std::env::set_var(key, value);
        assert!(
            super::in_agent_session_in(40, &clean),
            "{key}={value} must match"
        );
    }
    super::clear_agent_session_marks();
    std::env::remove_var("TMUX");
}

#[test]
fn in_agent_session_detects_agent_and_session_ancestors_without_env_marks() {
    super::clear_agent_session_marks();
    for ancestor in [
        "/Users/x/bin/pr-watch-session chat-1 --state-dir /Users/x/.pr-watch --job chat -- claude",
        "/Applications/PR Watch.app/Contents/Resources/bin/pr-watch-session fix-1 --state-dir /s -- claude",
        "pr-watch-session fix-1 --state-dir /s -- agy",
        "claude --permission-mode bypassPermissions",
        "/Users/x/.local/bin/claude",
        "/Users/claude/bin/claude --flag",
        "\"C:\\Program Files\\Claude\\claude.exe\" --flag",
        "agy -p task --dangerously-skip-permissions",
        "/Users/x/.local/bin/agy --mode auto",
        "C:\\Users\\x\\AGY.EXE",
        "/opt/homebrew/bin/node /opt/homebrew/lib/node_modules/@anthropic-ai/claude-code/cli.js",
        "node /usr/local/bin/claude --flag",
        "~/.local/share/claude/versions/2.1.358",
        "/Users/x/.local/share/claude/versions/2.1.358 --permission-mode bypassPermissions",
        "'/Users/John - Work/.local/bin/claude' --flag",
        "/Users/John - Work/.local/bin/claude --flag",
        r#"node "C:\Program Files\nodejs\node_modules\@anthropic-ai\claude-code\cli.js""#,
        "node -r ./preload.js /opt/claude-code/cli.js",
        "nodejs /usr/lib/node_modules/@google/antigravity-cli/index.js",
        r#""C:\Program Files\PR Watch\pr-watch-session.exe" chat-1 --state-dir C:\s -- claude"#,
    ] {
        let processes = super::Processes(vec![
            super::Process {
                pid: 10,
                ppid: 1,
                command: ancestor.into(),
            },
            super::Process {
                pid: 20,
                ppid: 10,
                command: "/bin/zsh -c env -i ticket-workflow jira credential".into(),
            },
            super::Process {
                pid: 30,
                ppid: 20,
                command: "ticket-workflow jira credential".into(),
            },
        ]);
        assert!(
            super::in_agent_session_in(30, &processes),
            "ancestor must be detected: {ancestor}"
        );
    }

    for benign in [
        "/sbin/launchd",
        "/bin/zsh",
        "grep claude notes.txt",
        "grep ~/.local/share/claude/versions/2.1.358 notes.txt",
        "git show foo/agy",
        "/Users/claude/bin/zsh",
        "/bin/zsh -c /x/pr-watch-session fix-1 --state-dir /s -- claude",
        "'/bin/zsh' -c /x/pr-watch-session fix-1 --state-dir /s -- claude",
        "node /Users/x/app/server.js --flag",
        "node --version",
        "legacy --flag",
        "/usr/bin/git credential fill",
    ] {
        let processes = super::Processes(vec![
            super::Process {
                pid: 10,
                ppid: 1,
                command: benign.into(),
            },
            super::Process {
                pid: 20,
                ppid: 10,
                command: "ticket-workflow jira credential".into(),
            },
        ]);
        assert!(
            !super::in_agent_session_in(20, &processes),
            "benign ancestor must not match: {benign}"
        );
    }

    let direct = super::Processes(vec![super::Process {
        pid: 10,
        ppid: 1,
        command: "/Users/x/.local/bin/claude".into(),
    }]);
    assert!(super::AgentAncestor::has_for(&[10], &[], 99, &direct));
    assert!(!super::AgentAncestor::has_for(&[11], &[], 99, &direct));

    std::env::set_var("PRW_TEST_IGNORE_AGENT_ANCESTORS", "1");
    assert!(!super::ignore_agent_ancestors_when(false));
    assert!(super::ignore_agent_ancestors_when(true));
    std::env::remove_var("PRW_TEST_IGNORE_AGENT_ANCESTORS");
}

#[test]
fn ancestor_check_fails_closed_when_process_list_or_fallback_cannot_clear_ancestors() {
    assert!(super::AgentAncestor::check_with(
        42,
        &[],
        &[],
        |_| Vec::new(),
        Some(super::Processes::default()),
        |_| super::KernelRead::Benign,
    ));

    assert!(super::AgentAncestor::check_with(
        42,
        &[10, 1],
        &[],
        |_| Vec::new(),
        None,
        |pid| {
            if pid == 10 {
                super::KernelRead::Unreadable
            } else {
                super::KernelRead::Benign
            }
        },
    ));

    assert!(super::AgentAncestor::check_with(
        42,
        &[10, 1],
        &[],
        |_| Vec::new(),
        None,
        |pid| {
            if pid == 10 {
                super::KernelRead::Missing
            } else {
                super::KernelRead::Benign
            }
        },
    ));

    assert!(super::AgentAncestor::check_with(
        42,
        &[10, 1],
        &[10, 99],
        |_| Vec::new(),
        None,
        |pid| match pid {
            10 | 1 => super::KernelRead::Benign,
            99 => super::KernelRead::Missing,
            _ => super::KernelRead::Unreadable,
        },
    ));

    assert!(super::AgentAncestor::check_with(
        42,
        &[10, 1],
        &[20],
        |_| Vec::new(),
        None,
        |pid| match pid {
            10 | 1 => super::KernelRead::Benign,
            20 => super::KernelRead::Agent,
            _ => super::KernelRead::Unreadable,
        },
    ));
}

#[test]
fn orphaned_child_with_dead_session_leader_missing_ps_ancestor_or_detached_setsid_fails_closed() {
    let benign_except = |bad: u32, read: super::KernelRead| {
        move |pid: u32| {
            if pid == bad {
                read
            } else {
                super::KernelRead::Benign
            }
        }
    };
    let listed = |pids: &[u32]| {
        super::Processes(
            pids.iter()
                .map(|&pid| super::Process {
                    pid,
                    ppid: 1,
                    command: "/bin/sh".into(),
                })
                .collect(),
        )
    };

    assert!(super::AgentAncestor::check_with(
        42,
        &[10, 1],
        &[],
        |_| Vec::new(),
        Some(super::Processes::default()),
        benign_except(10, super::KernelRead::Missing),
    ));
    assert!(!super::AgentAncestor::check_with(
        42,
        &[10, 1],
        &[],
        |_| Vec::new(),
        Some(super::Processes::default()),
        |_| super::KernelRead::Benign,
    ));
    assert!(super::AgentAncestor::check_with(
        42,
        &[10, 1],
        &[20],
        |_| Vec::new(),
        Some(listed(&[10, 1])),
        benign_except(20, super::KernelRead::Missing),
    ));
    assert!(!super::AgentAncestor::check_with(
        42,
        &[10, 1],
        &[20],
        |_| Vec::new(),
        Some(listed(&[10, 1, 20])),
        |_| super::KernelRead::Benign,
    ));
    assert!(super::AgentAncestor::check_with(
        42,
        &[10, 1],
        &[20],
        |_| Vec::new(),
        None,
        benign_except(20, super::KernelRead::Missing),
    ));
}

#[test]
fn macos_kernel_fallback_parses_procargs2_and_classifies_process_paths() {
    let parsed = super::AgentAncestor::format_macos_cmdline(&[
        std::ffi::OsString::from("/opt/homebrew/bin/node"),
        std::ffi::OsString::from("/Users/John Doe/node_modules/@anthropic-ai/claude-code/cli.js"),
    ])
    .unwrap();
    assert!(super::AgentAncestor::is_agent_process(&parsed), "{parsed}");

    assert_eq!(
        super::AgentAncestor::classify_macos_process(
            super::PathRead::Found("/sbin/launchd".into()),
            None,
        ),
        super::KernelRead::Benign
    );
    assert_eq!(
        super::AgentAncestor::classify_macos_process(
            super::PathRead::Found("/Users/x/.local/share/claude/versions/2.1.358".into()),
            None,
        ),
        super::KernelRead::Agent
    );
    assert_eq!(
        super::AgentAncestor::classify_macos_process(
            super::PathRead::Found("/opt/homebrew/bin/node".into()),
            None,
        ),
        super::KernelRead::Unreadable
    );
    assert_eq!(
        super::AgentAncestor::classify_macos_process(
            super::PathRead::Found("/opt/homebrew/bin/node".into()),
            Some("/opt/homebrew/bin/node /Users/x/server.js"),
        ),
        super::KernelRead::Benign
    );
    assert_eq!(
        super::AgentAncestor::classify_macos_process(
            super::PathRead::Found("/opt/homebrew/bin/node".into()),
            Some(&parsed),
        ),
        super::KernelRead::Agent
    );
    assert_eq!(
        super::AgentAncestor::classify_macos_process(super::PathRead::Missing, None),
        super::KernelRead::Missing
    );
    assert_eq!(
        super::AgentAncestor::classify_macos_process(super::PathRead::Unreadable, None),
        super::KernelRead::Unreadable
    );

    #[cfg(target_os = "macos")]
    {
        assert!(matches!(
            super::AgentAncestor::macos_proc_pidpath(1),
            super::PathRead::Found(path) if path.contains("launchd")
        ));
        assert!(super::AgentAncestor::macos_kern_procargs2(std::process::id()).is_some());
    }
}

#[test]
fn double_forked_child_is_detected_through_session_group_or_console_peers() {
    super::clear_agent_session_marks();
    for leader_cmd in [
        "/Users/x/.local/bin/claude --permission-mode bypassPermissions",
        "/Users/x/.local/bin/agy -p task",
        "/Users/x/bin/pr-watch-session chat-1 --state-dir /Users/x/.pr-watch --job chat -- claude",
    ] {
        let unix_orphan = super::Processes(vec![
            super::Process {
                pid: 1,
                ppid: 0,
                command: "/sbin/launchd".into(),
            },
            super::Process {
                pid: 20,
                ppid: 1,
                command: leader_cmd.into(),
            },
            super::Process {
                pid: 40,
                ppid: 1,
                command: "ticket-workflow jira credential".into(),
            },
        ]);
        assert!(
            super::in_agent_session_for(40, &[20], &unix_orphan),
            "unix orphan must be detected via peer leader: {leader_cmd}"
        );

        let windows_orphan = super::Processes(vec![
            super::Process {
                pid: 10,
                ppid: 1,
                command: leader_cmd.into(),
            },
            super::Process {
                pid: 25,
                ppid: 10,
                command: "cmd /c wrapper".into(),
            },
            super::Process {
                pid: 40,
                ppid: 35,
                command: "ticket-workflow jira credential".into(),
            },
        ]);
        assert!(
            super::in_agent_session_for(40, &[25], &windows_orphan),
            "windows orphan must be detected via console peer ancestor: {leader_cmd}"
        );
    }

    let benign_orphan = super::Processes(vec![
        super::Process {
            pid: 1,
            ppid: 0,
            command: "/sbin/launchd".into(),
        },
        super::Process {
            pid: 20,
            ppid: 1,
            command: "/bin/zsh".into(),
        },
        super::Process {
            pid: 40,
            ppid: 1,
            command: "ticket-workflow jira credential".into(),
        },
    ]);
    assert!(!super::in_agent_session_for(40, &[20], &benign_orphan));
}
