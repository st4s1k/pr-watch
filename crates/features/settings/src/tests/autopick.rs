use std::fs;
use std::path::Path;
use std::sync::Mutex;

use prw_core::cli::loginstatus::LoginStatus;
use prw_core::cli::models::Models;
use prw_core::cli::provider::Provider;
use prw_core::cli::Cli;
use prw_core::plan::Plan;
use prw_core::process::Failed;
use prw_core::turn::Turn;
use prw_core::{PlanError, TurnError};
use prw_types::fresh_dir;
use prw_types::model::Model;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use super::AutoPick;
use crate::standins::{programs_signing_in, StandIns};
use crate::Error;

struct RecordedTurn {
    cli: Cli,
    no_tools: bool,
    prompt: String,
}

struct FakeProvider {
    outcome: Result<String, fn() -> TurnError>,
    calls: Mutex<Vec<RecordedTurn>>,
}

impl FakeProvider {
    fn reply(text: impl Into<String>) -> Self {
        Self {
            outcome: Ok(text.into()),
            calls: Mutex::new(Vec::new()),
        }
    }

    fn timed_out() -> Self {
        Self {
            outcome: Err(|| TurnError::TurnTimedOut("auto-pick".into())),
            calls: Mutex::new(Vec::new()),
        }
    }

    fn calls(&self) -> Vec<RecordedTurn> {
        let mut guard = self.calls.lock().unwrap();
        std::mem::take(&mut *guard)
    }
}

impl Provider for FakeProvider {
    fn message(&self, _: &Path, _: &str, _: &str) -> Result<String, Failed> {
        Ok(String::new())
    }

    fn turn<'a>(&self, turn: &'a Turn<'a>) -> Result<String, TurnError> {
        self.calls.lock().unwrap().push(RecordedTurn {
            cli: turn.cli,
            no_tools: turn.no_tools,
            prompt: turn.prompt.to_string(),
        });
        match &self.outcome {
            Ok(text) => Ok(text.clone()),
            Err(make) => Err(make()),
        }
    }

    fn plan(&self) -> Result<Plan, PlanError> {
        Err(PlanError::NotLoggedIn)
    }
}

fn world(name: &str, config: &Value) -> StateDir {
    let folder = fresh_dir(&format!("prw-autopick-{name}"));
    let state_dir = StateDir::new(folder);
    fs::write(state_dir.config(), format!("{config}\n")).unwrap();
    state_dir
}

fn saved(state_dir: &StateDir) -> Value {
    serde_json::from_str(&fs::read_to_string(state_dir.config()).unwrap()).expect("config.json")
}

fn agy_catalog() -> Models {
    Models::from_models(vec![
        Model {
            id: "gemini-4-neon".into(),
            name: "Gemini Neon".into(),
            efforts: vec!["low".into(), "medium".into(), "high".into(), "xhigh".into()],
        },
        Model {
            id: "gemini-4-carbon".into(),
            name: "Gemini Carbon".into(),
            efforts: vec!["low".into(), "medium".into(), "high".into()],
        },
        Model {
            id: "gemini-4-hydrogen".into(),
            name: "Gemini Hydrogen".into(),
            efforts: vec!["low".into(), "medium".into(), "high".into()],
        },
        Model {
            id: "gemini-pro-orchestrator-neon".into(),
            name: "Orchestrator (Neon)".into(),
            efforts: vec!["low".into(), "medium".into(), "high".into(), "xhigh".into()],
        },
    ])
}

#[test]
fn parses_plain_and_fenced_json_validates_live_catalog_and_snapshots_prior() {
    let before = json!({
        "me": "me",
        "sessions": {"cli": "claude", "usage_fallback": false},
        "auto_review": {
            "models": {
                "claude": {
                    "full": {"model": "sonnet", "effort": "medium"}
                }
            }
        }
    });
    let state_dir = world("plain-and-fenced", &before);
    let provider = FakeProvider::reply(
        r#"```json
{
  "full": {"model": "opus", "effort": "xhigh"},
  "recheck": {"model": "sonnet", "effort": "medium"},
  "description": {"model": "haiku", "effort": "low"}
}
```"#,
    );

    let result = AutoPick::run_with(&state_dir, Cli::Claude, &Models::claude(), &provider, true)
        .expect("valid fenced json succeeds");

    let calls = provider.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].cli, Cli::Claude);
    assert!(calls[0].no_tools, "must run with no_tools: true");
    assert!(
        calls[0].prompt.contains("opus"),
        "prompt includes live models"
    );
    assert!(
        calls[0].prompt.contains("mine_first"),
        "plus prompt lists plus slots"
    );

    assert_eq!(result.cli, "claude");
    assert_eq!(result.cli_name, "Claude Code");
    assert_eq!(result.updated, 3);
    assert!(result.summary.contains('3') && result.summary.contains("Claude Code"));

    let after = saved(&state_dir);
    assert_eq!(after["sessions"]["cli"], json!("claude"));
    assert_eq!(after["sessions"]["usage_fallback"], json!(false));
    assert_eq!(
        after["auto_review"]["models"]["claude"]["full"],
        json!({"model": "opus", "effort": "xhigh"})
    );
    assert_eq!(
        after["auto_review"]["models"]["claude"]["recheck"],
        json!({"model": "sonnet", "effort": "medium"})
    );
    assert_eq!(
        after["auto_review"]["models"]["claude"]["description"],
        json!({"model": "haiku", "effort": "low"})
    );
    assert!(
        state_dir.config().with_extension("json.bak").exists(),
        "atomic edit writes config.json.bak"
    );

    assert_eq!(result.snapshot.cli, "claude");
    assert_eq!(
        result.snapshot.slots.get("full"),
        Some(&Some(json!({"model": "sonnet", "effort": "medium"})))
    );
    assert_eq!(result.snapshot.slots.get("recheck"), Some(&None));
    assert_eq!(result.snapshot.slots.get("description"), Some(&None));

    AutoPick::restore(&state_dir, &result.snapshot).expect("restore succeeds");
    let restored = saved(&state_dir);
    assert_eq!(
        restored["auto_review"]["models"]["claude"]["full"],
        json!({"model": "sonnet", "effort": "medium"})
    );
    assert!(
        restored["auto_review"]["models"]["claude"]
            .get("recheck")
            .is_none(),
        "newly added key is removed on restore"
    );
    assert!(
        restored["auto_review"]["models"]["claude"]
            .get("description")
            .is_none(),
        "newly added key is removed on restore"
    );
}

#[test]
fn plain_json_works_for_base_edition_and_rejects_plus_only_slots() {
    let state_dir = world("base-edition", &json!({"me": "me"}));
    let provider = FakeProvider::reply(
        r#"{"full":{"model":"opus","effort":"high"},"chat":{"model":"sonnet","effort":"medium"}}"#,
    );

    let done = AutoPick::run_with(&state_dir, Cli::Claude, &Models::claude(), &provider, false)
        .expect("base slots accepted");
    let calls = provider.calls();
    assert_eq!(calls.len(), 1);
    assert!(!calls[0].prompt.contains("mine_first"));
    assert!(calls[0].prompt.contains("full"));
    assert_eq!(done.updated, 2);

    let bad_provider = FakeProvider::reply(r#"{"mine_first":{"model":"opus","effort":"high"}}"#);
    let before = saved(&state_dir);
    let err = AutoPick::run_with(
        &state_dir,
        Cli::Claude,
        &Models::claude(),
        &bad_provider,
        false,
    )
    .expect_err("plus-only slot rejected in base edition");
    assert!(err.to_string().contains("mine_first"), "{err}");
    assert_eq!(saved(&state_dir), before, "config untouched on refusal");
}

#[test]
fn rejects_unknown_model_unsupported_effort_bad_json_and_empty_without_mutating() {
    let initial = json!({
        "me": "me",
        "sessions": {"cli": "agy", "usage_fallback": true},
        "auto_review": {
            "models": {
                "agy": {
                    "full": {"model": "gemini-4-neon", "effort": "high"}
                }
            }
        }
    });
    let state_dir = world("rejects", &initial);
    let catalog = agy_catalog();

    for (label, reply) in [
        (
            "unknown model",
            r#"{"full":{"model":"nonexistent-model","effort":"high"}}"#,
        ),
        (
            "unsupported effort for model",
            r#"{"full":{"model":"gemini-4-carbon","effort":"xhigh"}}"#,
        ),
        ("malformed json", "here you go: {not json"),
        ("empty object", "{}"),
        ("json array", "[]"),
        (
            "missing effort",
            r#"{"full":{"model":"gemini-4-neon","effort":""}}"#,
        ),
        (
            "unknown slot",
            r#"{"made_up":{"model":"gemini-4-neon","effort":"high"}}"#,
        ),
    ] {
        let provider = FakeProvider::reply(reply);
        let err =
            AutoPick::run_with(&state_dir, Cli::Agy, &catalog, &provider, true).expect_err(label);
        assert!(matches!(err, Error::Refused(_)), "{label}: {err}");
        assert_eq!(
            saved(&state_dir),
            initial,
            "{label}: config.json must stay untouched"
        );
    }

    let failing = FakeProvider::timed_out();
    let err = AutoPick::run_with(&state_dir, Cli::Agy, &catalog, &failing, true)
        .expect_err("turn failure rejected");
    assert!(
        matches!(err, Error::Turn(TurnError::TurnTimedOut(_))),
        "{err}"
    );
    assert!(err.to_string().contains("time limit"), "{err}");
    assert_eq!(saved(&state_dir), initial);
}

#[test]
fn clears_stale_executor_when_leaving_orchestrator_and_restores_it_on_undo() {
    let initial = json!({
        "sessions": {"cli": "agy"},
        "auto_review": {
            "models": {
                "agy": {
                    "building": {
                        "model": "gemini-pro-orchestrator-neon",
                        "effort": "high",
                        "executor": "gemini-4-hydrogen"
                    }
                }
            }
        }
    });
    let state_dir = world("executor-undo", &initial);
    let catalog = agy_catalog();
    let provider =
        FakeProvider::reply(r#"{"building":{"model":"gemini-4-neon","effort":"xhigh"}}"#);

    let done = AutoPick::run_with(&state_dir, Cli::Agy, &catalog, &provider, true)
        .expect("switches away from orchestrator");
    let after = saved(&state_dir);
    assert_eq!(
        after["auto_review"]["models"]["agy"]["building"],
        json!({"model": "gemini-4-neon", "effort": "xhigh"})
    );

    AutoPick::restore(&state_dir, &done.snapshot).expect("restores orchestrator + executor");
    assert_eq!(saved(&state_dir), initial);
}

#[test]
fn run_fails_honestly_when_no_provider_is_signed_in() {
    let _standins = StandIns::signed_out();
    let state_dir = world("signed-out", &json!({"me": "me"}));
    let programs = programs_signing_in(|_, _| LoginStatus::SignedOut("not signed in".into()));
    let provider = FakeProvider::reply("{}");
    let err = AutoPick::run(&state_dir, &programs, &provider).expect_err("no signed-in CLI");
    assert!(err.to_string().contains("No AI provider"), "{err}");
    assert!(provider.calls().is_empty());
}
