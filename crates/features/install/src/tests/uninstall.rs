use super::*;
use mockall::predicate::eq;
use prw_core::process::Failed;
use prw_core::session::ClientError;
use prw_core::sessions::MockSessions;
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

struct EmptySessions;

impl Sessions for EmptySessions {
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

    fn info(&self, _id: &SessionId) -> Result<serde_json::Value, ClientError> {
        unreachable!("uninstall never reads session info")
    }

    fn end(&self, _id: &SessionId) -> Result<(), ClientError> {
        unreachable!("empty sessions has nothing to end")
    }

    fn list(&self) -> Vec<serde_json::Value> {
        Vec::new()
    }

    fn resize(&self, _id: &SessionId, _cols: u16, _rows: u16) -> Result<(u16, u16), ClientError> {
        unreachable!("uninstall never resizes a session")
    }

    fn attach(&self, _id: &str, _cols: u16, _rows: u16) -> prw_core::sessions::Attaching {
        unreachable!("uninstall never attaches to a session")
    }
}

#[derive(Default)]
struct FakeTokens {
    github_calls: Mutex<Vec<String>>,
    jira_calls: Mutex<usize>,
    require_exists: Option<PathBuf>,
    fail_github: HashMap<String, String>,
    fail_jira: Option<String>,
}

impl FakeTokens {
    fn github_calls(&self) -> Vec<String> {
        self.github_calls.lock().unwrap().clone()
    }

    fn jira_calls(&self) -> usize {
        *self.jira_calls.lock().unwrap()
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
    let (home, state) = home("uninstall-tokens-purge");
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

    let done = Uninstall::new(&state, &EmptySessions, &tokens, &ask)
        .run()
        .unwrap();

    assert_eq!(tokens.github_calls(), ["ghe.corp.example", "github.com"]);
    assert_eq!(tokens.jira_calls(), 1);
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
        done.lines
            .iter()
            .any(|line| line == "Jira login file: removed"),
        "{:?}",
        done.lines
    );
    let closing = done.lines.last().unwrap();
    assert!(
        closing.contains("Tokens stay valid until you revoke them at GitHub and Jira."),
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

    let done = Uninstall::new(&state, &EmptySessions, &tokens, &ask)
        .run()
        .unwrap();

    assert_eq!(tokens.github_calls(), Vec::<String>::new());
    assert_eq!(tokens.jira_calls(), 0);
    assert!(
        !done.lines.iter().any(|line| {
            line.contains("GitHub token") || line.contains("Jira login") || line.contains("revoke")
        }),
        "{:?}",
        done.lines
    );
    assert!(state.exists());
    let _ = fs::remove_dir_all(home);
}

#[test]
fn dry_run_with_keep_off_lists_tokens_and_deletes_nothing() {
    let (home, state) = home("uninstall-tokens-dry");
    write_hosts_config(&state);
    let tokens = FakeTokens::default();
    let ask = Ask {
        keep: false,
        dry: true,
        leave_app: false,
    };

    let done = Uninstall::new(&state, &EmptySessions, &tokens, &ask)
        .run()
        .unwrap();

    assert_eq!(tokens.github_calls(), Vec::<String>::new());
    assert_eq!(tokens.jira_calls(), 0);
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
            .any(|line| line == "would remove Jira login file"),
        "{:?}",
        done.lines
    );
    assert!(state.config().exists());
    let _ = fs::remove_dir_all(home);
}

#[test]
fn a_failing_token_delete_is_reported_and_the_rest_still_goes() {
    let (home, state) = home("uninstall-tokens-fail");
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

    let done = Uninstall::new(&state, &EmptySessions, &tokens, &ask)
        .run()
        .unwrap();

    assert_eq!(tokens.github_calls(), ["ghe.corp.example", "github.com"]);
    assert_eq!(tokens.jira_calls(), 1);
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
            .any(|line| line == "Jira login file: not removed: permission denied"),
        "{:?}",
        done.lines
    );
    assert!(!state.exists(), "state folder still removed");
    let _ = fs::remove_dir_all(home);
}
