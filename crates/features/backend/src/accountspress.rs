use std::collections::BTreeMap;
use std::sync::Mutex;

use prw_answers::accounts::{Access, Accounts, SignInAnswer, SignInSend};
use prw_answers::fields::Fields;
use prw_answers::refusal::Refusal;
use prw_answers::settings::{AutoPickResult, ModelsSnapshot, SettingRefused, SettingSaved};
use prw_core::cli::providers::Providers;
use prw_core::cli::Cli;
use prw_firstrun::login::CliLogin;
use prw_settings::accounts::Accounts as RawAccounts;
use prw_settings::apply::Apply;
use prw_settings::autopick::AutoPick;
use prw_settings::file::ConfigFile;
use prw_settings::githubtoken::GithubToken;
use prw_settings::jiralogin::JiraLogin;
use prw_settings::sectionview::SectionView;
use prw_settings::slacklogin::SlackLogin;
use prw_store::store::Store;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::parts::BackendParts;
use crate::runtime::AppRuntime;

pub struct AccountRoutes;

impl AccountRoutes {
    pub fn settings_typed(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        sign_in_map: Option<&Mutex<BTreeMap<String, CliLogin>>>,
    ) -> Result<Accounts, Refusal> {
        let sign_ins: BTreeMap<String, Value> = sign_in_map.map_or_else(BTreeMap::new, |slot| {
            let mut map = slot
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let mut finished = Vec::new();
            let mut out = BTreeMap::new();
            for (key, login) in map.iter() {
                let state = login.state();
                if state["cancelled"] == json!(true) {
                    continue;
                }
                if state["done"] == json!(true) && state["ok"] == json!(true) {
                    finished.push(key.clone());
                    continue;
                }
                out.insert(key.clone(), state);
            }
            if !finished.is_empty() {
                Providers::clear_cache();
            }
            for key in finished {
                map.remove(&key);
            }
            out
        });
        let raw = RawAccounts::of(
            state_dir,
            parts.git(),
            parts.host_or(),
            parts.programs(),
            parts.board(),
        )
        .with_slack(parts.slack())
        .answer(&sign_ins);
        Refusal::from_json(raw)
    }

    pub fn fields_typed(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        find: &str,
    ) -> Result<Fields, Refusal> {
        let jira = parts.board().signed_in();
        let names = if jira {
            Store::open_read(&state_dir.db())
                .map(|conn| prw_tickets::Statuses::kept_names(&conn))
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        let raw = SectionView::of(state_dir).answer_found(jira, &names, find);
        Refusal::from_json(raw)
    }

    pub fn set_typed(
        runtime: &AppRuntime,
        key: &str,
        value: &Value,
    ) -> Result<SettingSaved, SettingRefused> {
        let done = Apply::of(&runtime.state_dir).set(key, value, "window: settings");
        if done["ok"] == json!(true) {
            if key.starts_with("slack.") {
                runtime.owed.owe();
            }
            runtime.nudge();
            Ok(SettingSaved {
                ok: true,
                message: "Saved.".into(),
                stamp: ConfigFile::of(&runtime.state_dir).stamp(),
            })
        } else {
            let errors: BTreeMap<String, String> = done["errors"]
                .as_object()
                .into_iter()
                .flatten()
                .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
                .collect();
            let message = errors
                .get(key)
                .or_else(|| errors.values().next())
                .cloned()
                .unwrap_or_else(|| "not saved".to_string());
            Err(SettingRefused {
                ok: false,
                message,
                errors,
            })
        }
    }

    fn start_target(runtime: &AppRuntime, cli: Cli) -> Result<SignInAnswer, Refusal> {
        let key = cli.word().to_string();
        let mut slot = runtime
            .sign_in
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(running) = slot.get(&key) {
            let state = running.state();
            if state["done"] != json!(true) {
                runtime.nudge();
                return Ok(SignInAnswer {
                    ok: true,
                    sign_in: Refusal::from_json(state)?,
                });
            }
        }
        match CliLogin::start(runtime.parts.programs(), cli) {
            Ok(login) => {
                let state = login.state();
                slot.insert(key, login);
                runtime.nudge();
                Ok(SignInAnswer {
                    ok: true,
                    sign_in: Refusal::from_json(state)?,
                })
            }
            Err(why) => Err(Refusal::upstream(why.to_string())),
        }
    }

    pub fn sign_in_target_typed(runtime: &AppRuntime, raw: &str) -> Result<SignInAnswer, Refusal> {
        let Some(cli) = Cli::parse(raw.trim()) else {
            return Err(Refusal::bad_input("unknown sign-in target"));
        };
        Self::start_target(runtime, cli)
    }

    pub fn sign_in_code_typed(
        runtime: &AppRuntime,
        raw: &str,
        send: &SignInSend,
    ) -> Result<SignInAnswer, Refusal> {
        let Some(cli) = Cli::parse(raw.trim()) else {
            return Err(Refusal::bad_input("unknown sign-in target"));
        };
        let key = cli.word().to_string();
        let slot = runtime
            .sign_in
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(login) = slot.get(&key) else {
            return Err(Refusal::bad_input(format!(
                "no sign-in is running for {key}"
            )));
        };
        let sent = match send {
            SignInSend::Enter => login.send_enter(),
            SignInSend::Code(code) => login.send_code(code),
        };
        match sent {
            Ok(()) => {
                runtime.nudge();
                Ok(SignInAnswer {
                    ok: true,
                    sign_in: Refusal::from_json(login.state())?,
                })
            }
            Err(why) => Err(Refusal::bad_input(why.to_string())),
        }
    }

    pub fn sign_in_cancel_typed(runtime: &AppRuntime, raw: &str) -> Result<String, Refusal> {
        let Some(cli) = Cli::parse(raw.trim()) else {
            return Err(Refusal::bad_input("unknown sign-in target"));
        };
        let key = cli.word().to_string();
        let mut slot = runtime
            .sign_in
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(login) = slot.remove(&key) {
            login.cancel();
        }
        runtime.nudge();
        Ok("Cancelled.".into())
    }

    pub fn github_token_typed(
        runtime: &AppRuntime,
        host: &str,
        token: &str,
    ) -> Result<String, Refusal> {
        let (ok, message) = GithubToken::save(runtime.parts.host_or(), host, token);
        if ok {
            runtime.nudge();
            Ok(message)
        } else {
            Err(Refusal::bad_input(message))
        }
    }

    pub fn access_typed(state_dir: &StateDir, parts: &dyn BackendParts) -> Result<Access, Refusal> {
        let raw = RawAccounts::of(
            state_dir,
            parts.git(),
            parts.host_or(),
            parts.programs(),
            parts.board(),
        )
        .access();
        Refusal::from_json(raw)
    }

    pub fn jira_test_typed(
        runtime: &AppRuntime,
        site: &str,
        email: &str,
        token: &str,
    ) -> Result<String, Refusal> {
        let (ok, message) = JiraLogin::test(
            &runtime.state_dir,
            runtime.parts.board(),
            site,
            email,
            token,
        );
        if ok {
            runtime.nudge();
            Ok(message)
        } else {
            Err(Refusal::bad_input(message))
        }
    }

    pub fn jira_login_typed(
        runtime: &AppRuntime,
        email: &str,
        token: &str,
    ) -> Result<String, Refusal> {
        let (ok, message) = JiraLogin::save(runtime.parts.board(), email, token);
        if ok {
            runtime.nudge();
            Ok(message)
        } else {
            Err(Refusal::bad_input(message))
        }
    }

    fn slack_action(
        runtime: &AppRuntime,
        owe: bool,
        run: impl FnOnce(&dyn prw_core::slack::Slack) -> (bool, String),
    ) -> Result<String, Refusal> {
        let Some(slack) = runtime.parts.slack() else {
            return Err(Refusal::bad_input("Slack is not available here."));
        };
        let (ok, message) = run(slack);
        if ok {
            if owe {
                runtime.owed.owe();
            }
            runtime.nudge();
            Ok(message)
        } else {
            Err(Refusal::bad_input(message))
        }
    }

    pub fn slack_test_typed(runtime: &AppRuntime, token: &str) -> Result<String, Refusal> {
        Self::slack_action(runtime, false, |slack| SlackLogin::test(slack, token))
    }

    pub fn slack_save_token_typed(runtime: &AppRuntime, token: &str) -> Result<String, Refusal> {
        Self::slack_action(runtime, true, |slack| SlackLogin::save(slack, token))
    }

    pub fn slack_start_pkce_typed(
        runtime: &AppRuntime,
        client_id: &str,
    ) -> Result<String, Refusal> {
        Self::slack_action(runtime, true, |slack| {
            SlackLogin::start_pkce(slack, client_id)
        })
    }

    pub fn slack_cancel_pkce_typed(runtime: &AppRuntime) -> Result<String, Refusal> {
        if let Some(slack) = runtime.parts.slack() {
            SlackLogin::cancel_pkce(slack);
        }
        runtime.owed.owe();
        runtime.nudge();
        Ok("Cancelled.".into())
    }

    pub fn slack_mentions_typed(
        runtime: &AppRuntime,
    ) -> Result<prw_answers::slack::MentionsAnswer, Refusal> {
        if let Some(cached) = runtime
            .fresh_slices()
            .and_then(|slices| slices.mentions.clone())
        {
            return Ok(cached);
        }
        let conn = runtime
            .reader()
            .map_err(|why| Refusal::failed(why.to_string()))?;
        Ok(crate::slackslice::SlackSlice::read(
            &runtime.state_dir,
            &conn,
            runtime.parts.slack(),
        ))
    }

    pub fn slack_mark_read_typed(
        runtime: &AppRuntime,
        channel: &str,
        upto_ts: &str,
    ) -> Result<String, Refusal> {
        let change = crate::keepwrites::SlackMarkedRead {
            channel: channel.to_string(),
            upto_ts: upto_ts.to_string(),
        };
        let wrote = runtime
            .tokio
            .block_on(runtime.write(change))
            .map_err(|why| Refusal::failed(why.to_string()))?;
        wrote.map_err(|why| Refusal::failed(why.to_string()))?;
        runtime.owed.owe();
        runtime.nudge();
        Ok("Marked read.".into())
    }

    pub fn auto_pick_models_typed(runtime: &AppRuntime) -> Result<AutoPickResult, Refusal> {
        let result = AutoPick::run(
            &runtime.state_dir,
            runtime.parts.programs(),
            runtime.parts.claude(),
        )
        .map_err(|err| Refusal::upstream(err.refusal()))?;
        runtime.nudge();
        Ok(result)
    }

    pub fn restore_models_typed(
        runtime: &AppRuntime,
        snapshot: &ModelsSnapshot,
    ) -> Result<String, Refusal> {
        let message = AutoPick::restore(&runtime.state_dir, snapshot)
            .map_err(|err| Refusal::bad_input(err.refusal()))?;
        runtime.nudge();
        Ok(message)
    }
}
