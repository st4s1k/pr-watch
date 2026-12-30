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
    super::clear_agent_session_marks();
    std::env::set_var("TMUX", "/tmp/tmux-1000/default,123,0");
    assert!(!super::in_agent_session());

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
        assert!(!super::in_agent_session(), "blank {key} must not match");
        std::env::set_var(key, value);
        assert!(super::in_agent_session(), "{key}={value} must match");
    }
    super::clear_agent_session_marks();
    std::env::remove_var("TMUX");
}
