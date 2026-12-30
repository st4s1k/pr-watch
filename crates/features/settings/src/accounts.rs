use std::collections::BTreeMap;

use prw_core::cli::login::Login;
use prw_core::cli::loginstatus::LoginStatus;
use prw_core::cli::providers::Providers;
use prw_core::cli::Cli;
use prw_core::config::Settings;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::programs::Programs;
use prw_core::slack::Slack;
use prw_core::ticketboard::signedout::SignedOut;
use prw_core::ticketboard::TicketBoard;
use prw_core::tokens::TokenPlace;
use prw_types::statedir::StateDir;
use serde_json::{json, Map, Value};

use crate::check::asked;
use crate::file::ConfigFile;
use crate::github;
use crate::githubchecks::GithubChecks;

const SAVED_TOKEN_REFUSED: &str = "GitHub refused the saved token.";

pub struct Accounts<'a> {
    pub state_dir: &'a StateDir,
    pub git: Option<&'a dyn Git>,
    pub account: Result<&'a dyn GitHost, &'a str>,
    pub programs: &'a dyn Programs,
    pub board: &'a dyn TicketBoard,
    pub slack: Option<&'a dyn Slack>,
}

impl<'a> Accounts<'a> {
    pub fn of(
        state_dir: &'a StateDir,
        git: Option<&'a dyn Git>,
        account: Result<&'a dyn GitHost, &'a str>,
        programs: &'a dyn Programs,
        board: &'a dyn TicketBoard,
    ) -> Self {
        Self {
            state_dir,
            git,
            account,
            programs,
            board,
            slack: None,
        }
    }

    #[must_use]
    pub fn with_slack(mut self, slack: Option<&'a dyn Slack>) -> Self {
        self.slack = slack;
        self
    }

    pub fn answer(&self, sign_ins: &BTreeMap<String, Value>) -> Value {
        let (stamp, raw) = ConfigFile::of(self.state_dir).read_or_empty_stamped();
        let note = self.programs.mac_name();
        let checks = GithubChecks::of(self.account);
        let hosts: Vec<Value> = Settings::from(raw.clone())
            .hosts()
            .into_iter()
            .map(|host| {
                let token_place = self
                    .account
                    .map_or(TokenPlace::None, |account| account.token_place(&host));
                let (signed_in, answered, why) = match checks.token_login_of(&host) {
                    Ok(Some(login)) => (login, true, String::new()),
                    Ok(None) if token_place == TokenPlace::None => {
                        (String::new(), true, String::new())
                    }
                    Ok(None) => (String::new(), true, SAVED_TOKEN_REFUSED.to_string()),
                    Err(why) => {
                        let why = why.to_string();
                        let answered = why != github::SILENT;
                        (String::new(), answered, why)
                    }
                };
                json!({
                    "host": host,
                    "signedIn": signed_in,
                    "answered": answered,
                    "why": why,
                    "tokenPlace": token_place,
                    "tokenPage": self.account.map(|account| account.token_page(&host, &note)).unwrap_or_default(),
                })
            })
            .collect();
        let net = Providers::with(self.state_dir, self.programs);
        let provider_row =
            |cli: Cli| Self::provider_row(cli, &net.login_for(cli), sign_ins.get(cli.word()));
        let claude = provider_row(Cli::Claude);
        let agy = provider_row(Cli::Agy);
        let jira_site = raw["jira_site"]
            .as_str()
            .unwrap_or("")
            .trim()
            .trim_end_matches('/')
            .to_string();
        let jira_team = raw["jira_team"].as_str().unwrap_or("").trim().to_string();
        let login = self.board.login_info();
        let jira_email = login.email;
        let token_saved = login.has_token;
        let jira_place = login.place;
        let jira_sign_in = self.board.sign_in();
        let jira_unread = match &jira_sign_in {
            Err(SignedOut::Unread(fail)) => fail.to_string(),
            Ok(()) | Err(SignedOut::NothingSaved) => String::new(),
        };
        let slack = self.slack_row(&raw);
        json!({
            "stamp": stamp,
            "github": {
                "hosts": hosts,
            },
            "jira": {
                "site": jira_site,
                "team": jira_team,
                "email": jira_email,
                "tokenSaved": token_saved,
                "tokenPlace": jira_place,
                "signedIn": jira_sign_in != Err(SignedOut::NothingSaved),
                "unread": jira_unread,
            },
            "slack": slack,
            "provider": {
                "claude": claude,
                "agy": agy,
            },
        })
    }

    fn slack_row(&self, raw: &Value) -> Value {
        let slack_cfg = Settings::from(raw.clone()).slack();
        let slack_place = self.slack.map_or(TokenPlace::None, Slack::token_place);
        let slack_saved = slack_place != TokenPlace::None;
        let pkce = self
            .slack
            .map_or_else(prw_core::slack::PkceInfo::default, Slack::pkce_info);
        let (slack_signed_in, slack_user, slack_team, slack_unread) = if slack_saved {
            match self.slack.map(Slack::who) {
                Some(Ok(who)) => (true, who.user, who.team, String::new()),
                Some(Err(why)) => (false, String::new(), String::new(), why.to_string()),
                None => (false, String::new(), String::new(), String::new()),
            }
        } else {
            (false, String::new(), String::new(), String::new())
        };
        let interval_choices =
            crate::intervals::Intervals::choices("slack", &slack_cfg.interval.to_string());
        json!({
            "on": slack_cfg.on,
            "channels": slack_cfg.channels,
            "interval": slack_cfg.interval,
            "intervalChoices": interval_choices,
            "clientId": slack_cfg.client_id,
            "tokenSaved": slack_saved,
            "tokenPlace": slack_place,
            "signedIn": slack_signed_in,
            "user": slack_user,
            "team": slack_team,
            "unread": slack_unread,
            "pkce": {
                "running": pkce.running,
                "url": pkce.url,
                "error": pkce.error,
            },
        })
    }

    fn provider_row(cli: Cli, login: &Login, sign_in: Option<&Value>) -> Value {
        let no_answer = login
            .no_answer
            .as_ref()
            .map(|miss| json!({"since": miss.since_time(), "why": miss.why}));
        let (signed_in, why, account) = match &login.known {
            Some(LoginStatus::SignedIn(account, _)) => (true, "", account.as_str()),
            Some(LoginStatus::SignedOut(why)) => (false, why.as_str(), ""),
            Some(LoginStatus::NoAnswer(_)) | None => (false, "", ""),
        };
        let missing_line = format!("{} is not installed", cli.word());
        let installed = match &login.known {
            Some(LoginStatus::SignedIn(_, _) | LoginStatus::NoAnswer(_)) => true,
            Some(LoginStatus::SignedOut(reason)) => reason != &missing_line,
            None => no_answer.is_some() || cli.program().is_ok(),
        };
        let install_url = (!installed).then(|| cli.provider().info().install_url);
        let sign_in = if no_answer.is_some() || signed_in || !installed {
            None
        } else {
            sign_in
        };
        json!({
            "signedIn": signed_in,
            "installed": installed,
            "installUrl": install_url,
            "why": why,
            "account": account,
            "signIn": sign_in,
            "noAnswer": no_answer,
        })
    }

    pub fn access(&self) -> Value {
        let raw = match ConfigFile::of(self.state_dir).open() {
            Ok(raw) => raw,
            Err(why) => {
                return json!({
                    "ok": false,
                    "message": "",
                    "fields": {},
                    "lines": [why.to_string()],
                });
            }
        };
        let (found, clean) = asked(&raw, self.git, self.account);
        let fields = Map::new();
        let mut lines = Vec::new();
        for (key, value) in &found.errors {
            let text = value.as_str().unwrap_or("");
            lines.push(Self::repo_line(key, text, &clean));
        }
        for (key, value) in &found.notes {
            if !key.starts_with("repos.") {
                let text = value.as_str().unwrap_or("");
                lines.push(format!("{key}: {text}"));
            }
        }
        let ok = fields.is_empty() && lines.is_empty();
        let count = clean["repos"].as_array().map_or(0, Vec::len);
        let message = if ok {
            let (noun, verb) = if count == 1 {
                ("repo", "reads")
            } else {
                ("repos", "read")
            };
            format!("GitHub access is fine. {count} {noun} {verb}.")
        } else {
            String::new()
        };
        json!({
            "ok": ok,
            "message": message,
            "fields": fields,
            "lines": lines,
        })
    }

    fn repo_line(key: &str, text: &str, clean: &Value) -> String {
        if key == "_" || key.starts_with("host:") {
            return text.to_string();
        }
        let row = key
            .strip_prefix("repos.")
            .and_then(|rest| rest.split('.').next()?.parse::<usize>().ok());
        let name = match row {
            Some(row) => match clean["repos"][row]["repo"].as_str() {
                Some(repo) if !repo.is_empty() => repo.to_string(),
                _ => format!("Repo {}", row + 1),
            },
            None => key.to_string(),
        };
        format!("{name}: {text}")
    }
}

#[cfg(test)]
#[path = "tests/accounts.rs"]
mod tests;
