use std::fs;
use std::sync::Mutex;

use prw_core::slack::{Channel, Fail, Message, Person, PkceInfo, Slack, Who};
use prw_core::tokens::TokenPlace;
use prw_types::fresh_dir;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::apply::Apply;
use crate::slacklogin::SlackLogin;

struct StubSlack {
    checked: Mutex<Vec<String>>,
    saved: Mutex<Vec<String>>,
}

impl StubSlack {
    fn new() -> Self {
        Self {
            checked: Mutex::new(Vec::new()),
            saved: Mutex::new(Vec::new()),
        }
    }
}

impl Slack for StubSlack {
    fn check(&self, token: &str) -> Result<Who, Fail> {
        self.checked.lock().unwrap().push(token.to_string());
        Ok(Who {
            user_id: "U1".into(),
            user: "alex".into(),
            team_id: "T1".into(),
            team: "Example Team".into(),
            url: "https://example.slack.com/".into(),
        })
    }

    fn who(&self) -> Result<Who, Fail> {
        Err(Fail::Refused("Slack refused the token".into()))
    }

    fn channels(&self) -> Result<Vec<Channel>, Fail> {
        Ok(Vec::new())
    }

    fn history(&self, _channel: &str, _oldest: &str) -> Result<Vec<Message>, Fail> {
        Ok(Vec::new())
    }

    fn replies(&self, _channel: &str, _thread: &str, _oldest: &str) -> Result<Vec<Message>, Fail> {
        Ok(Vec::new())
    }

    fn search(&self, _query: &str, _oldest: &str) -> Result<Vec<Message>, Fail> {
        Ok(Vec::new())
    }

    fn person(&self, _user: &str) -> Result<Person, Fail> {
        Err(Fail::NoToken("none".into()))
    }

    fn token_place(&self) -> TokenPlace {
        TokenPlace::Store
    }

    fn save_token(&self, token: &str) -> Result<TokenPlace, Fail> {
        self.saved.lock().unwrap().push(token.to_string());
        Ok(TokenPlace::Store)
    }

    fn start_pkce(&self, _client_id: &str) -> Result<String, Fail> {
        Ok(String::new())
    }

    fn pkce_info(&self) -> PkceInfo {
        PkceInfo::default()
    }

    fn cancel_pkce(&self) {}
}

#[test]
fn saving_another_setting_preserves_hand_written_slack_block() {
    let dir = fresh_dir("prw-slack-preserve");
    let state_dir = StateDir::new(dir);
    let initial = json!({
        "check_interval": 60,
        "slack": {
            "on": true,
            "channels": ["build"],
            "interval": 600
        }
    });
    fs::write(state_dir.config(), initial.to_string()).unwrap();

    let result = Apply::of(&state_dir).set("check_interval", &json!(90), "test: slack preserve");
    assert_eq!(result["ok"], json!(true), "{result}");

    let saved: Value =
        serde_json::from_str(&fs::read_to_string(state_dir.config()).unwrap()).unwrap();
    assert_eq!(saved["check_interval"], json!(90));
    assert_eq!(
        saved["slack"],
        json!({"on": true, "channels": ["build"], "interval": 600})
    );
}

#[test]
fn slack_login_checks_access_validates_xoxp_and_saves() {
    let stub = StubSlack::new();

    assert_eq!(
        SlackLogin::test(&stub, "not-a-slack-token"),
        (
            false,
            "Paste a Slack user token starting with xoxp-.".into()
        )
    );
    assert_eq!(
        SlackLogin::test(&stub, "xoxp-valid-123"),
        (true, "Connected as alex in Example Team".into())
    );
    assert_eq!(stub.checked.lock().unwrap().as_slice(), ["xoxp-valid-123"]);
    assert_eq!(
        SlackLogin::test(&stub, ""),
        (false, "Slack refused the token".into())
    );

    assert_eq!(
        SlackLogin::save(&stub, ""),
        (false, prw_answers::accounts::PASTE_TOKEN_FIRST.into())
    );
    assert_eq!(
        SlackLogin::save(&stub, "xoxb-bot-token"),
        (
            false,
            "Paste a Slack user token starting with xoxp-.".into()
        )
    );
    let (ok, saved_msg) = SlackLogin::save(&stub, "xoxp-valid-123");
    assert!(ok, "{saved_msg}");
    assert_eq!(stub.saved.lock().unwrap().as_slice(), ["xoxp-valid-123"]);
}

#[test]
fn apply_set_slack_channels_round_trips_through_settings_slack() {
    let dir = fresh_dir("prw-slack-channels-roundtrip");
    let state_dir = StateDir::new(dir);

    let set = Apply::of(&state_dir).set(
        "slack.channels",
        &json!("#build, releases, #build"),
        "test: slack channels",
    );
    assert_eq!(set["ok"], json!(true), "{set}");
    assert_eq!(
        prw_core::config::Settings::of(&state_dir).slack().channels,
        vec!["build", "releases"]
    );

    let cleared = Apply::of(&state_dir).set("slack.channels", &json!(""), "test: clear channels");
    assert_eq!(cleared["ok"], json!(true), "{cleared}");
    assert_eq!(
        prw_core::config::Settings::of(&state_dir).slack().channels,
        Vec::<String>::new()
    );
}

#[test]
fn apply_typed_omitting_slack_preserves_all_slack_keys() {
    let dir = fresh_dir("prw-slack-apply-typed");
    let state_dir = StateDir::new(dir);
    let initial = json!({
        "check_interval": 60,
        "repos": [{"repo": "acme/shop", "name": "shop"}],
        "slack": {
            "on": true,
            "channels": ["build", "releases"],
            "interval": 600,
            "client_id": "1234.5678"
        }
    });
    fs::write(state_dir.config(), initial.to_string()).unwrap();

    let form = json!({
        "check_interval": 90,
        "repos": [{"repo": "acme/shop", "name": "shop"}]
    });
    let checked = Apply::of(&state_dir).apply_typed(
        &form,
        true,
        Some("test: apply form"),
        None,
        Err("no host"),
    );
    assert_eq!(
        checked.extra.get("config").and_then(|c| c.get("slack")),
        Some(&json!({
            "on": true,
            "channels": ["build", "releases"],
            "interval": 600,
            "client_id": "1234.5678"
        }))
    );

    let outcome = Apply::of(&state_dir).keep_typed(&form, "test: apply form", None);
    assert!(outcome.ok, "{:?}", outcome.errors);

    let saved: Value =
        serde_json::from_str(&fs::read_to_string(state_dir.config()).unwrap()).unwrap();
    assert_eq!(saved["check_interval"], json!(90));
    assert_eq!(
        saved["slack"],
        json!({
            "on": true,
            "channels": ["build", "releases"],
            "interval": 600,
            "client_id": "1234.5678"
        })
    );
}
