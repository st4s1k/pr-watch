use super::*;
use mockall::predicate::eq;
use prw_core::process::Failed;
use prw_core::session::ClientError;
use prw_core::sessions::MockSessions;
use prw_settings::permissions::Permissions;
use serde_json::json;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

fn home(name: &str) -> (PathBuf, StateDir) {
    let home = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../../target/{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&home);
    let state = StateDir::new(home.join("state"));
    fs::create_dir_all(home.join(".claude")).unwrap();
    fs::create_dir_all(&state).unwrap();
    std::env::set_var("HOME", &home);
    std::env::set_var("CLAUDE_CONFIG_DIR", home.join(".claude"));
    (home, state)
}

fn listing(ids: &[&str]) -> Vec<serde_json::Value> {
    ids.iter().map(|id| json!({"id": id})).collect()
}

struct Untouched(&'static [&'static str]);

const NO_SESSIONS: Untouched = Untouched(&[]);

impl Sessions for Untouched {
    fn start<'a>(
        &self,
        _id: &SessionId,
        _job: &'a prw_core::session::start::Job<'a>,
        _setup: &prw_core::session::start::Setup,
        _command: &[String],
    ) -> Result<(), prw_core::session::StartError> {
        unreachable!("uninstall never starts a session")
    }

    fn send(&self, _id: &SessionId, _text: &str) -> Result<(), ClientError> {
        unreachable!("uninstall never sends to a session")
    }

    fn press(&self, _id: &SessionId, _keys: &[u8]) -> Result<(), ClientError> {
        unreachable!("uninstall never presses a key")
    }

    fn screen(&self, _id: &SessionId) -> Result<serde_json::Value, ClientError> {
        unreachable!("uninstall never reads a screen")
    }

    fn screen_since(
        &self,
        _id: &SessionId,
        _since: &str,
    ) -> Result<serde_json::Value, ClientError> {
        unreachable!("uninstall never reads a screen")
    }

    fn paint_screen(
        &self,
        _ansi: &str,
        _size: prw_core::session::TermSize,
    ) -> Vec<Vec<prw_core::session::TermRun>> {
        unreachable!("uninstall never paints a screen")
    }

    fn info(&self, _id: &SessionId) -> Result<serde_json::Value, ClientError> {
        unreachable!("uninstall never reads session info")
    }

    fn end(&self, _id: &SessionId) -> Result<(), ClientError> {
        unreachable!("no session may end here")
    }

    fn list(&self) -> Vec<serde_json::Value> {
        listing(self.0)
    }

    fn resize(&self, _id: &SessionId, _cols: u16, _rows: u16) -> Result<(u16, u16), ClientError> {
        unreachable!("uninstall never resizes a session")
    }
}

#[derive(Default)]
struct FakeTokens {
    github_calls: Mutex<Vec<String>>,
    jira_calls: Mutex<usize>,
    legacy_slack_calls: Mutex<usize>,
    require_exists: Option<PathBuf>,
    fail_github: HashMap<String, String>,
    fail_jira: Option<String>,
    fail_legacy_slack: Option<String>,
}

impl FakeTokens {
    fn github_calls(&self) -> Vec<String> {
        self.github_calls.lock().unwrap().clone()
    }

    fn jira_calls(&self) -> usize {
        *self.jira_calls.lock().unwrap()
    }

    fn legacy_slack_calls(&self) -> usize {
        *self.legacy_slack_calls.lock().unwrap()
    }
}

impl Tokens for FakeTokens {
    fn forget_github(&self, host: &str) -> Result<(), Failed> {
        if let Some(path) = &self.require_exists {
            assert!(
                path.exists(),
                "config must still exist when forgetting hosts"
            );
        }
        self.github_calls.lock().unwrap().push(host.to_string());
        if let Some(why) = self.fail_github.get(host) {
            return Err(Failed::Said(why.clone()));
        }
        Ok(())
    }

    fn forget_jira(&self) -> Result<(), Failed> {
        if let Some(path) = &self.require_exists {
            assert!(
                path.exists(),
                "config must still exist when forgetting Jira"
            );
        }
        *self.jira_calls.lock().unwrap() += 1;
        if let Some(why) = &self.fail_jira {
            return Err(Failed::Said(why.clone()));
        }
        Ok(())
    }

    fn clean_legacy_slack(&self) -> Result<(), Failed> {
        if let Some(path) = &self.require_exists {
            assert!(
                path.exists(),
                "config must still exist when forgetting leftover Slack"
            );
        }
        *self.legacy_slack_calls.lock().unwrap() += 1;
        if let Some(why) = &self.fail_legacy_slack {
            return Err(Failed::Said(why.clone()));
        }
        Ok(())
    }
}

fn write_hosts_config(state: &StateDir) {
    fs::write(
        state.config(),
        json!({
            "repos": [
                {"repo": "acme/api", "host": "github.com"},
                {"repo": "corp/app", "host": "ghe.corp.example"}
            ]
        })
        .to_string(),
    )
    .unwrap();
}

#[test]
fn a_dry_run_names_each_live_session_and_ends_none() {
    let (home, state) = home("uninstall-dry");
    let mut sessions = MockSessions::new();
    sessions.expect_list().returning(|| listing(&["s1"]));
    sessions.expect_end().never();
    let tokens = FakeTokens::default();
    let ask = Ask {
        keep: true,
        dry: true,
        leave_app: false,
    };

    let done = Uninstall::new(&state, &sessions, &tokens, &ask)
        .run()
        .unwrap();

    assert_eq!(done.lines[0], "would end the session s1");
    assert_eq!(done.left, Vec::<String>::new());
    assert_eq!(tokens.github_calls(), Vec::<String>::new());
    assert_eq!(tokens.jira_calls(), 0);
    let _ = fs::remove_dir_all(home);
}

#[test]
fn each_live_session_is_ended_once_and_one_that_stays_is_left() {
    let (home, state) = home("uninstall-end");
    let mut sessions = MockSessions::new();
    let mut lists = vec![listing(&["s2"]), listing(&["s1", "s2"])];
    sessions
        .expect_list()
        .times(2)
        .returning(move || lists.pop().unwrap_or_default());
    let s1: SessionId = "s1".parse().unwrap();
    let s2: SessionId = "s2".parse().unwrap();
    sessions
        .expect_end()
        .with(eq(s1))
        .times(1)
        .returning(|_| Ok(()));
    sessions
        .expect_end()
        .with(eq(s2))
        .times(1)
        .returning(|id| Err(ClientError::NoAnswer(id.to_string())));
    let tokens = FakeTokens::default();
    let ask = Ask {
        keep: true,
        dry: false,
        leave_app: false,
    };

    let done = Uninstall::new(&state, &sessions, &tokens, &ask)
        .run()
        .unwrap();

    assert_eq!(done.lines[0], "ended the session s1");
    assert!(
        done.lines[1].starts_with("the session s2 did not end: "),
        "{:?}",
        done.lines
    );
    assert_eq!(done.left, ["session s2: it did not end"]);
    assert!(state.exists(), "keep leaves the state folder");
    assert_eq!(tokens.github_calls(), Vec::<String>::new());
    assert_eq!(tokens.jira_calls(), 0);
    let _ = fs::remove_dir_all(home);
}

#[test]
fn keep_off_forgets_each_host_and_jira_before_removing_config() {
    let (home, _) = home("uninstall-tokens-purge");
    let state = default_folder(&home);
    write_hosts_config(&state);
    let tokens = FakeTokens {
        require_exists: Some(state.config()),
        ..FakeTokens::default()
    };
    let ask = Ask {
        keep: false,
        dry: false,
        leave_app: false,
    };

    let done = Uninstall::new(&state, &NO_SESSIONS, &tokens, &ask)
        .run()
        .unwrap();

    assert_eq!(tokens.github_calls(), ["ghe.corp.example", "github.com"]);
    assert_eq!(tokens.jira_calls(), 1);
    assert_eq!(tokens.legacy_slack_calls(), 1);
    assert!(
        !done.lines.iter().any(|line| line.contains("Slack")),
        "{:?}",
        done.lines
    );
    assert!(
        done.lines
            .iter()
            .any(|line| line == "GitHub token for ghe.corp.example: removed"),
        "{:?}",
        done.lines
    );
    assert!(
        done.lines
            .iter()
            .any(|line| line == "GitHub token for github.com: removed"),
        "{:?}",
        done.lines
    );
    assert!(
        done.lines.iter().any(|line| line == "Jira login: removed"),
        "{:?}",
        done.lines
    );
    let closing = done.lines.last().unwrap();
    assert!(
        closing.contains("Tokens stay valid until you revoke them at GitHub and Atlassian."),
        "{closing}"
    );
    assert!(!state.exists());
    let _ = fs::remove_dir_all(home);
}

#[test]
fn keep_on_leaves_tokens_untouched_and_unmentioned() {
    let (home, state) = home("uninstall-tokens-keep");
    write_hosts_config(&state);
    let tokens = FakeTokens::default();
    let ask = Ask {
        keep: true,
        dry: false,
        leave_app: false,
    };

    let done = Uninstall::new(&state, &NO_SESSIONS, &tokens, &ask)
        .run()
        .unwrap();

    assert_eq!(tokens.github_calls(), Vec::<String>::new());
    assert_eq!(tokens.jira_calls(), 0);
    assert_eq!(tokens.legacy_slack_calls(), 0);
    assert!(
        !done.lines.iter().any(|line| {
            line.contains("GitHub token")
                || line.contains("Jira login")
                || line.contains("Slack")
                || line.contains("revoke")
        }),
        "{:?}",
        done.lines
    );
    assert!(state.exists());
    let _ = fs::remove_dir_all(home);
}

#[test]
fn dry_run_with_keep_off_lists_tokens_and_deletes_nothing() {
    let (home, _) = home("uninstall-tokens-dry");
    let state = default_folder(&home);
    write_hosts_config(&state);
    let tokens = FakeTokens::default();
    let ask = Ask {
        keep: false,
        dry: true,
        leave_app: false,
    };

    let done = Uninstall::new(&state, &NO_SESSIONS, &tokens, &ask)
        .run()
        .unwrap();

    assert_eq!(tokens.github_calls(), Vec::<String>::new());
    assert_eq!(tokens.jira_calls(), 0);
    assert_eq!(tokens.legacy_slack_calls(), 0);
    assert!(
        !done.lines.iter().any(|line| line.contains("Slack")),
        "{:?}",
        done.lines
    );
    assert!(
        done.lines
            .iter()
            .any(|line| line == "would remove GitHub token for ghe.corp.example"),
        "{:?}",
        done.lines
    );
    assert!(
        done.lines
            .iter()
            .any(|line| line == "would remove GitHub token for github.com"),
        "{:?}",
        done.lines
    );
    assert!(
        done.lines
            .iter()
            .any(|line| line == "would remove Jira login"),
        "{:?}",
        done.lines
    );
    assert!(state.config().exists());
    let _ = fs::remove_dir_all(home);
}

#[test]
fn a_failing_legacy_slack_delete_is_reported_without_blocking_uninstall() {
    let (home, _) = home("uninstall-tokens-slack-fail");
    let state = default_folder(&home);
    write_hosts_config(&state);
    let tokens = FakeTokens {
        fail_legacy_slack: Some("keychain locked".into()),
        ..FakeTokens::default()
    };
    let ask = Ask {
        keep: false,
        dry: false,
        leave_app: false,
    };

    let done = Uninstall::new(&state, &NO_SESSIONS, &tokens, &ask)
        .run()
        .unwrap();

    assert_eq!(tokens.legacy_slack_calls(), 1);
    assert!(
        done.lines
            .iter()
            .any(|line| line == "Slack token: not removed: keychain locked"),
        "{:?}",
        done.lines
    );
    assert!(!state.exists());
    let _ = fs::remove_dir_all(home);
}

#[test]
fn a_failing_token_delete_is_reported_and_the_rest_still_goes() {
    let (home, _) = home("uninstall-tokens-fail");
    let state = default_folder(&home);
    write_hosts_config(&state);
    let tokens = FakeTokens {
        fail_github: HashMap::from([("ghe.corp.example".into(), "keychain locked".into())]),
        fail_jira: Some("permission denied".into()),
        ..FakeTokens::default()
    };
    let ask = Ask {
        keep: false,
        dry: false,
        leave_app: false,
    };

    let done = Uninstall::new(&state, &NO_SESSIONS, &tokens, &ask)
        .run()
        .unwrap();

    assert_eq!(tokens.github_calls(), ["ghe.corp.example", "github.com"]);
    assert_eq!(tokens.jira_calls(), 1);
    assert_eq!(tokens.legacy_slack_calls(), 1);
    assert!(
        !done.lines.iter().any(|line| line.contains("Slack")),
        "{:?}",
        done.lines
    );
    assert!(
        done.lines
            .iter()
            .any(|line| line == "GitHub token for ghe.corp.example: not removed: keychain locked"),
        "{:?}",
        done.lines
    );
    assert!(
        done.lines
            .iter()
            .any(|line| line == "GitHub token for github.com: removed"),
        "{:?}",
        done.lines
    );
    assert!(
        done.lines
            .iter()
            .any(|line| line == "Jira login: not removed: permission denied"),
        "{:?}",
        done.lines
    );
    assert!(!state.exists(), "state folder still removed");
    let _ = fs::remove_dir_all(home);
}

const PURGE: Ask = Ask {
    keep: false,
    dry: false,
    leave_app: false,
};
const DRY: Ask = Ask { dry: true, ..PURGE };
const KEEP: Ask = Ask {
    keep: true,
    ..PURGE
};

fn default_folder(home: &Path) -> StateDir {
    let state = StateDir::new(home.join(".pr-watch"));
    fs::create_dir_all(state.logs()).unwrap();
    fs::write(state.config(), "{}\n").unwrap();
    fs::write(state.db(), "db").unwrap();
    fs::write(state.log("actions"), "a line\n").unwrap();
    state
}

fn allow_our_rules(home: &Path) -> PathBuf {
    let file = home.join(".claude").join("settings.json");
    fs::write(
        &file,
        json!({"permissions": {"allow": Permissions::rules()}}).to_string(),
    )
    .unwrap();
    file
}

fn rules_left(file: &Path) -> usize {
    let settings: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap();
    settings["permissions"]["allow"].as_array().unwrap().len()
}

fn documents(home: &Path) -> StateDir {
    let folder = StateDir::new(home.join("Documents"));
    fs::create_dir_all(folder.logs()).unwrap();
    fs::write(folder.config(), "{}\n").unwrap();
    fs::write(folder.db(), "db").unwrap();
    fs::write(folder.logs().join("mine.txt"), "my notes\n").unwrap();
    fs::write(folder.join("letter.txt"), "dear you\n").unwrap();
    folder
}

fn every_path(folder: &Path) -> Vec<PathBuf> {
    let mut all = Vec::new();
    let mut open = vec![folder.to_path_buf()];
    while let Some(at) = open.pop() {
        for entry in fs::read_dir(at).unwrap().flatten() {
            if entry.file_type().unwrap().is_dir() {
                open.push(entry.path());
            }
            all.push(entry.path());
        }
    }
    all.sort();
    all
}

fn refused_with_nothing_touched(home: &Path, state: &StateDir) -> Vec<String> {
    let before = every_path(home);
    [PURGE, DRY]
        .iter()
        .map(|ask| {
            let tokens = FakeTokens::default();
            let said = Uninstall::new(state, &Untouched(&["s1"]), &tokens, ask)
                .run()
                .map(|done| done.lines)
                .expect_err("a refusal")
                .to_string();
            assert_eq!(every_path(home), before);
            assert_eq!(tokens.github_calls(), Vec::<String>::new());
            assert_eq!(tokens.jira_calls(), 0);
            said
        })
        .collect()
}

struct Nested {
    scratch: PathBuf,
    above: PathBuf,
    home: PathBuf,
}

impl Nested {
    fn new(name: &str) -> Nested {
        let (scratch, _) = home(name);
        let above = scratch.join("above");
        let home = above.join("home");
        fs::create_dir_all(home.join("x")).unwrap();
        fs::write(home.join("config.json"), "{}\n").unwrap();
        std::env::set_var("HOME", &home);
        Nested {
            scratch,
            above,
            home,
        }
    }

    fn refuses(&self, way: &Path) {
        for line in refused_with_nothing_touched(&self.home, &StateDir::new(way)) {
            assert!(line.contains("nothing was removed"), "{line}");
            assert!(line.contains(&way.display().to_string()), "{line}");
        }
    }
}

impl Drop for Nested {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.scratch);
    }
}

#[test]
fn a_state_folder_that_is_or_holds_the_home_folder_is_refused_before_anything_goes() {
    let nested = Nested::new("uninstall-wide");

    nested.refuses(&nested.home.join("x").join(".."));
    nested.refuses(&nested.above);
}

#[cfg(unix)]
#[test]
fn a_link_to_the_home_folder_is_refused_before_anything_goes() {
    let nested = Nested::new("uninstall-wide-link");
    let link = nested.home.join("way-home");
    std::os::unix::fs::symlink(&nested.home, &link).unwrap();

    nested.refuses(&link);
}

#[cfg(unix)]
#[test]
fn a_state_folder_whose_real_place_is_unknown_is_refused() {
    let (home, _) = home("uninstall-loop");
    std::os::unix::fs::symlink(home.join("round"), home.join("round")).unwrap();

    refused_with_nothing_touched(&home, &StateDir::new(home.join("round")));

    let _ = fs::remove_dir_all(home);
}

#[test]
fn a_folder_shared_with_your_own_files_is_refused_and_they_are_named() {
    let (home, _) = home("uninstall-shared");
    let folder = documents(&home);

    let said = refused_with_nothing_touched(&home, &folder);

    let wanted = format!(
        "{} holds files that are not PR Watch's (letter.txt): nothing was removed. Remove PR Watch's files there by hand, or keep your settings (--keep in a terminal).",
        folder.display()
    );
    assert_eq!(said, [wanted.clone(), wanted]);
    let _ = fs::remove_dir_all(home);
}

#[test]
fn a_refusal_names_five_of_your_files_and_counts_the_rest() {
    let (home, _) = home("uninstall-shared-many");
    let folder = documents(&home);
    for name in ["a.txt", "b.txt", "c.txt", "d.txt", "e.txt"] {
        fs::write(folder.join(name), "mine\n").unwrap();
    }

    let said = refused_with_nothing_touched(&home, &folder);

    assert!(
        said[0].contains("(a.txt, b.txt, c.txt, d.txt, e.txt and 1 more)"),
        "{}",
        said[0]
    );
    let _ = fs::remove_dir_all(home);
}

#[test]
fn the_default_folder_keeps_your_file_and_says_so() {
    let (home, _) = home("uninstall-default-yours");
    let state = default_folder(&home);
    let yours = state.join("letter.txt");
    fs::write(&yours, "dear you\n").unwrap();
    let before = every_path(&home);
    let tokens = FakeTokens::default();

    let dry = Uninstall::new(&state, &NO_SESSIONS, &tokens, &DRY)
        .run()
        .unwrap();

    assert_eq!(every_path(&home), before);
    let would = |line: &str| dry.lines.iter().any(|said| said == line);
    let folder = state.display();
    assert!(
        would(&format!(
            "would remove from {folder}: config.json, logs, pr-watch.db"
        )),
        "{:?}",
        dry.lines
    );
    assert!(
        would(&format!(
            "would be left in {folder}: letter.txt: not written by PR Watch"
        )),
        "{:?}",
        dry.lines
    );

    let done = Uninstall::new(&state, &NO_SESSIONS, &tokens, &PURGE)
        .run()
        .unwrap();

    assert_eq!(every_path(&state), [yours]);
    assert!(
        done.lines.contains(&format!(
            "left in {folder}: letter.txt: not written by PR Watch"
        )),
        "{:?}",
        done.lines
    );
    for ask in [DRY, PURGE] {
        let again = Uninstall::new(&state, &NO_SESSIONS, &tokens, &ask)
            .run()
            .unwrap();
        assert!(
            again
                .lines
                .contains(&format!("nothing of PR Watch is in {folder}")),
            "{:?}",
            again.lines
        );
    }
    assert_eq!(every_path(&state), [state.join("letter.txt")]);
    assert!(
        !done.lines.iter().any(|line| line.contains("state folder")),
        "the folder stays, so no line may say it went: {:?}",
        done.lines
    );
    let _ = fs::remove_dir_all(home);
}

#[test]
fn the_default_folder_goes_when_only_the_systems_own_files_are_beside_pr_watchs() {
    let (home, _) = home("uninstall-default-clean");
    let state = default_folder(&home);
    for name in [".DS_Store", "Thumbs.db"] {
        fs::write(state.join(name), "a view").unwrap();
    }

    Uninstall::new(&state, &NO_SESSIONS, &FakeTokens::default(), &PURGE)
        .run()
        .unwrap();

    assert!(!state.exists());
    let _ = fs::remove_dir_all(home);
}

#[test]
fn a_second_uninstall_says_nothing_is_there() {
    let (home, _) = home("uninstall-twice");
    let state = default_folder(&home);
    let run = || {
        Uninstall::new(&state, &NO_SESSIONS, &FakeTokens::default(), &PURGE)
            .run()
            .unwrap()
            .lines
    };
    run();

    let second = run();

    assert!(
        second.contains(&format!("nothing of PR Watch is in {}", state.display())),
        "{second:?}"
    );
    assert!(!state.exists());
    let _ = fs::remove_dir_all(home);
}

#[cfg(unix)]
#[test]
fn an_entry_that_is_a_link_goes_and_what_it_points_to_stays() {
    let (home, _) = home("uninstall-link");
    let state = default_folder(&home);
    let outside = home.join("big-disk");
    fs::create_dir_all(&outside).unwrap();
    fs::write(outside.join("clone.txt"), "mine\n").unwrap();
    std::os::unix::fs::symlink(&outside, state.checkouts()).unwrap();

    Uninstall::new(&state, &NO_SESSIONS, &FakeTokens::default(), &PURGE)
        .run()
        .unwrap();

    assert!(!state.exists());
    assert_eq!(every_path(&outside), [outside.join("clone.txt")]);
    let _ = fs::remove_dir_all(home);
}

#[cfg(unix)]
#[test]
fn a_linked_state_folder_goes_with_its_link() {
    let (home, _) = home("uninstall-linked-folder");
    let state = default_folder(&home);
    let real = home.join("elsewhere");
    fs::rename(&state, &real).unwrap();
    std::os::unix::fs::symlink(&real, &state).unwrap();

    Uninstall::new(&state, &NO_SESSIONS, &FakeTokens::default(), &PURGE)
        .run()
        .unwrap();

    assert!(!real.exists());
    assert!(fs::symlink_metadata(&state).is_err());
    let _ = fs::remove_dir_all(home);
}

#[test]
fn keep_on_removes_no_file_wherever_the_state_folder_is() {
    let (home, _) = home("uninstall-keep-anywhere");
    let folders = [
        StateDir::new(home.join(".claude").join("..")),
        documents(&home),
        default_folder(&home),
    ];
    let before = every_path(&home);

    for folder in folders {
        let done = Uninstall::new(&folder, &NO_SESSIONS, &FakeTokens::default(), &KEEP)
            .run()
            .unwrap();

        assert_eq!(every_path(&home), before, "{:?}", done.lines);
    }
    let _ = fs::remove_dir_all(home);
}

#[test]
fn a_second_copys_folder_goes_and_the_sign_ins_it_shares_stay() {
    let (home, second) = home("uninstall-second-copy");
    write_hosts_config(&second);
    fs::create_dir_all(second.tokens()).unwrap();
    fs::write(second.tokens().join("github.com"), "its own").unwrap();
    let first = default_folder(&home);
    let before = every_path(&first);

    for ask in [DRY, PURGE] {
        let tokens = FakeTokens::default();
        let done = Uninstall::new(&second, &NO_SESSIONS, &tokens, &ask)
            .run()
            .unwrap();

        assert_eq!(tokens.github_calls(), Vec::<String>::new());
        assert_eq!(tokens.jira_calls(), 0);
        let about: Vec<&String> = done
            .lines
            .iter()
            .filter(|line| line.contains("oken") || line.contains("Jira"))
            .collect();
        assert_eq!(
            about,
            ["GitHub token and Jira login: kept, the PR Watch in ~/.pr-watch uses them too"]
        );
        assert_eq!(second.exists(), ask.dry);
    }
    assert_eq!(every_path(&first), before);
    let _ = fs::remove_dir_all(home);
}

#[test]
fn a_default_folder_that_is_already_gone_still_signs_out() {
    let (home, _) = home("uninstall-gone-signs-out");
    let state = StateDir::new(home.join(".pr-watch"));
    let tokens = FakeTokens::default();

    Uninstall::new(&state, &NO_SESSIONS, &tokens, &PURGE)
        .run()
        .unwrap();

    assert_eq!(tokens.github_calls(), ["github.com"]);
    assert_eq!(tokens.jira_calls(), 1);
    let _ = fs::remove_dir_all(home);
}

#[cfg(unix)]
#[test]
fn a_default_folder_reached_by_a_link_is_the_default_folder() {
    let (home, _) = home("uninstall-linked-default");
    let state = default_folder(&home);
    let real = home.join("elsewhere");
    fs::rename(&state, &real).unwrap();
    std::os::unix::fs::symlink(&real, &state).unwrap();
    let tokens = FakeTokens::default();

    Uninstall::new(&state, &NO_SESSIONS, &tokens, &PURGE)
        .run()
        .unwrap();

    assert!(!real.exists());
    assert_eq!(tokens.github_calls(), ["github.com"]);
    let _ = fs::remove_dir_all(home);
}

#[test]
fn a_second_copy_leaves_the_app_its_login_item_and_the_rule_to_the_first() {
    let (home, second) = home("uninstall-shared-app");
    write_hosts_config(&second);
    default_folder(&home);
    let settings = allow_our_rules(&home);
    let before = fs::read_to_string(&settings).unwrap();

    let stays = if cfg!(target_os = "macos") {
        "The app and its login item stay, the PR Watch in ~/.pr-watch uses them too."
    } else {
        "The app stays, the PR Watch in ~/.pr-watch uses it too."
    };
    for (ask, closing) in [
        (DRY, "Dry run: nothing was removed.".to_string()),
        (KEEP, format!("Removed the skill links. {stays} This copy quits.")),
        (
            PURGE,
            format!(
                "Removed the skill links, your settings, the state and the logs. {stays} This copy quits."
            ),
        ),
    ] {
        let tokens = FakeTokens::default();
        let done = Uninstall::new(&second, &NO_SESSIONS, &tokens, &ask)
            .run()
            .unwrap();

        assert_eq!(done.app, AppFate::Stays);
        assert_eq!(fs::read_to_string(&settings).unwrap(), before);
        assert!(
            done.lines.contains(
                &"permission rule: kept, the PR Watch in ~/.pr-watch uses it too".to_string()
            ),
            "{:?}",
            done.lines
        );
        assert_eq!(done.lines.last().unwrap(), &closing);
        assert_eq!(tokens.github_calls(), Vec::<String>::new());
        assert_eq!(tokens.jira_calls(), 0);
    }
    let _ = fs::remove_dir_all(home);
}

#[test]
fn the_only_copy_loses_the_app_the_rule_and_the_sign_ins_wherever_its_folder_is() {
    for first_folder in [false, true] {
        let (home, only) = home("uninstall-only-copy");
        write_hosts_config(&only);
        if first_folder {
            fs::create_dir_all(home.join(".pr-watch")).unwrap();
        }
        let settings = allow_our_rules(&home);
        let tokens = FakeTokens::default();

        let done = Uninstall::new(&only, &NO_SESSIONS, &tokens, &PURGE)
            .run()
            .unwrap();

        assert_eq!(done.app, AppFate::Goes);
        assert_eq!(rules_left(&settings), 0);
        assert_eq!(tokens.github_calls(), ["ghe.corp.example", "github.com"]);
        assert_eq!(tokens.jira_calls(), 1);
        assert!(
            !done
                .lines
                .iter()
                .any(|line| line.contains("~/.pr-watch uses")),
            "{:?}",
            done.lines
        );
        let _ = fs::remove_dir_all(home);
    }
}

#[test]
fn the_only_copy_loses_the_app_and_the_rule_when_it_keeps_its_settings() {
    let (home, only) = home("uninstall-only-copy-keep");
    write_hosts_config(&only);
    let settings = allow_our_rules(&home);

    let done = Uninstall::new(&only, &NO_SESSIONS, &FakeTokens::default(), &KEEP)
        .run()
        .unwrap();

    assert_eq!(done.app, AppFate::Goes);
    assert_eq!(rules_left(&settings), 0);
    assert!(only.config().exists());
    let _ = fs::remove_dir_all(home);
}

#[cfg(unix)]
#[test]
fn a_default_folder_that_cannot_be_looked_into_counts_as_another_copy() {
    for leads_to in [".pr-watch", "a-disk-that-is-not-there"] {
        let (home, second) = home("uninstall-first-unknown");
        write_hosts_config(&second);
        std::os::unix::fs::symlink(home.join(leads_to), home.join(".pr-watch")).unwrap();
        let settings = allow_our_rules(&home);
        let tokens = FakeTokens::default();

        let done = Uninstall::new(&second, &NO_SESSIONS, &tokens, &PURGE)
            .run()
            .unwrap();

        assert_eq!(done.app, AppFate::Stays, "{leads_to}");
        assert_eq!(rules_left(&settings), Permissions::rules().len());
        assert_eq!(tokens.github_calls(), Vec::<String>::new());
        assert_eq!(tokens.jira_calls(), 0);
        let _ = fs::remove_dir_all(home);
    }
}

#[test]
fn a_chosen_folder_without_a_config_and_a_database_is_refused() {
    let (home, _) = home("uninstall-typo");
    let disk = StateDir::new(home.join("Disk"));
    fs::create_dir_all(disk.join("backups")).unwrap();
    fs::write(disk.join("backups").join("photos.zip"), "mine").unwrap();

    let said = refused_with_nothing_touched(&home, &disk);

    let wanted = format!(
        "{} is not a state folder of PR Watch: it has no config.json and no pr-watch.db. Nothing was removed. Check the folder you named.",
        disk.display()
    );
    assert_eq!(said, [wanted.clone(), wanted]);
    let _ = fs::remove_dir_all(home);
}

#[test]
fn an_empty_chosen_folder_holds_nothing_of_pr_watch_and_stays() {
    let (home, _) = home("uninstall-empty");
    let folder = StateDir::new(home.join("Empty"));
    fs::create_dir_all(&folder).unwrap();

    for ask in [DRY, PURGE] {
        let done = Uninstall::new(&folder, &NO_SESSIONS, &FakeTokens::default(), &ask)
            .run()
            .unwrap();

        assert!(
            done.lines
                .contains(&format!("nothing of PR Watch is in {}", folder.display())),
            "{:?}",
            done.lines
        );
        assert!(folder.exists());
    }
    let _ = fs::remove_dir_all(home);
}

#[cfg(unix)]
#[test]
fn a_linked_folder_that_also_holds_your_files_is_refused_also_as_the_default_folder() {
    let (home, _) = home("uninstall-linked-yours");
    let state = default_folder(&home);
    let real = home.join("elsewhere");
    fs::rename(&state, &real).unwrap();
    std::os::unix::fs::symlink(&real, &state).unwrap();
    fs::write(real.join("letter.txt"), "dear you\n").unwrap();

    for way in [
        state.to_path_buf(),
        PathBuf::from(format!("{}/", state.display())),
        real,
    ] {
        for line in refused_with_nothing_touched(&home, &StateDir::new(way)) {
            assert!(line.contains("(letter.txt)"), "{line}");
        }
    }
    let _ = fs::remove_dir_all(home);
}

#[cfg(unix)]
#[test]
fn a_link_to_the_default_folder_is_refused_when_your_files_are_in_it() {
    let (home, _) = home("uninstall-link-to-default");
    let state = default_folder(&home);
    fs::write(state.join("letter.txt"), "dear you\n").unwrap();
    let link = home.join("way");
    std::os::unix::fs::symlink(&state, &link).unwrap();

    for line in refused_with_nothing_touched(&home, &StateDir::new(link)) {
        assert!(line.contains("(letter.txt)"), "{line}");
    }
    let _ = fs::remove_dir_all(home);
}

#[test]
fn a_config_no_copy_of_which_can_be_read_says_a_token_may_stay() {
    const MAY_STAY: &str = "config.json cannot be read: a token of another GitHub host may still be in your password store";
    let (home, _) = home("uninstall-config-unread");
    let state = default_folder(&home);
    let says_so = |ask: &Ask| {
        Uninstall::new(&state, &NO_SESSIONS, &FakeTokens::default(), ask)
            .run()
            .unwrap()
            .lines
            .iter()
            .any(|line| line == MAY_STAY)
    };
    assert!(!says_so(&DRY), "a config that reads names its hosts");
    fs::remove_file(state.config()).unwrap();
    assert!(!says_so(&DRY), "no config names no other host");
    fs::write(state.config(), "{ not json").unwrap();

    assert!(!says_so(&KEEP), "no token is asked for");
    assert!(says_so(&DRY));
    assert!(says_so(&PURGE));
    let _ = fs::remove_dir_all(home);
}

#[test]
fn rules_remove_strips_both_narrow_rules_and_legacy_wildcards() {
    let (home, state) = home("uninstall-rules-legacy");
    let file = home.join(".claude").join("settings.json");
    let pr_watch = prw_core::session::start::tool(prw_core::session::Tool::PrWatch)
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let ticket_workflow = prw_core::session::start::tool(prw_core::session::Tool::TicketWorkflow)
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let mut allow = Permissions::rules();
    allow.push("Bash(ls:*)".into());
    allow.push(format!("Bash({pr_watch}:*)"));
    allow.push(format!("Bash({ticket_workflow}:*)"));
    allow.push("Bash(pr-watch:*)".into());
    allow.push("Bash(ticket-workflow:*)".into());
    allow.push("Bash(/Applications/PR Watch.app/Contents/MacOS/pr-watch:*)".into());
    fs::write(&file, json!({"permissions": {"allow": allow}}).to_string()).unwrap();

    let removed = crate::rules::Rules::new(&state).remove(false).unwrap();
    assert_eq!(removed, Permissions::rules().len() + 5);

    let saved: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(saved["permissions"]["allow"], json!(["Bash(ls:*)"]));
    let _ = fs::remove_dir_all(home);
}

#[test]
fn non_macos_closing_omits_trash_and_login_item_wording() {
    let (home, state) = home("uninstall-non-mac-closing");
    let ask = Ask {
        keep: false,
        dry: false,
        leave_app: true,
    };
    let tokens = FakeTokens::default();
    let uninstall = Uninstall::new(&state, &NO_SESSIONS, &tokens, &ask);

    for system in [prw_types::System::Linux, prw_types::System::Windows] {
        let goes = uninstall.closing_for(&["the skill links"], AppFate::Goes, system);
        assert!(
            goes.contains("delete the extracted app folder"),
            "{system:?}: {goes}"
        );
        assert!(!goes.contains("Trash"), "{system:?}: {goes}");
        assert!(!goes.contains("Applications"), "{system:?}: {goes}");

        let stays = uninstall.closing_for(&["the skill links"], AppFate::Stays, system);
        assert!(!stays.contains("login item"), "{system:?}: {stays}");
        assert!(!stays.contains("Trash"), "{system:?}: {stays}");
    }
    let _ = fs::remove_dir_all(home);
}
