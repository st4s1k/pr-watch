use std::collections::BTreeMap;

use prw_core::account::Account;
use prw_core::claudenet::ClaudeNet;
use prw_core::cli::loginstatus::LoginStatus;
use prw_core::cli::Cli;
use prw_core::git::Git;
use prw_core::statedir::StateDir;
use prw_core::ticketboard::TicketBoard;
use serde_json::{json, Map, Value};

use crate::check::asked;
use crate::defaults::Defaults;
use crate::file::ConfigFile;
use crate::github;

pub struct Accounts<'a> {
    pub state_dir: &'a StateDir,
    pub git: Option<&'a dyn Git>,
    pub account: Result<&'a dyn Account, &'a str>,
    pub board: &'a dyn TicketBoard,
}

impl<'a> Accounts<'a> {
    pub fn of(
        state_dir: &'a StateDir,
        git: Option<&'a dyn Git>,
        account: Result<&'a dyn Account, &'a str>,
        board: &'a dyn TicketBoard,
    ) -> Self {
        Self {
            state_dir,
            git,
            account,
            board,
        }
    }

    pub fn answer(&self, sign_ins: &BTreeMap<String, Value>) -> Value {
        let raw = ConfigFile::of(self.state_dir).read_or_empty();
        let host = raw["github_host"].as_str().unwrap_or("").trim().to_string();
        let me = raw["me"].as_str().unwrap_or("").trim().to_string();
        let host_default = Defaults::top()["github_host"]
            .as_str()
            .unwrap_or("github.com")
            .to_string();
        let effective_host = if host.is_empty() {
            host_default.as_str()
        } else {
            host.as_str()
        };
        let (signed_in, answered, why) = match github::login_of(self.account, effective_host) {
            Ok(login) => (login, true, String::new()),
            Err(why) => {
                let why = why.to_string();
                let answered = why != github::SILENT;
                (String::new(), answered, why)
            }
        };
        let net = ClaudeNet::new(self.state_dir);
        let provider_row = |cli: Cli| match net.login_status_for(cli) {
            LoginStatus::SignedIn(account) => {
                json!({"signedIn": true, "why": "", "account": account, "signIn": null})
            }
            LoginStatus::SignedOut(why) => json!({
                "signedIn": false,
                "why": why,
                "account": "",
                "signIn": sign_ins.get(cli.word()),
            }),
        };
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
        let jira_signed_in = self.board.signed_in();
        let gh_sign_in = sign_ins.get(&format!("gh:{effective_host}"));
        json!({
            "github": {
                "host": host,
                "hostDefault": host_default,
                "me": me,
                "signedIn": signed_in,
                "answered": answered,
                "why": why,
                "signIn": gh_sign_in,
            },
            "jira": {
                "site": jira_site,
                "team": jira_team,
                "email": jira_email,
                "tokenSaved": token_saved,
                "signedIn": jira_signed_in,
            },
            "provider": {
                "claude": claude,
                "agy": agy,
            },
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
        let mut fields = Map::new();
        let mut lines = Vec::new();
        for (key, value) in &found.errors {
            let text = value.as_str().unwrap_or("");
            if key == "github_host" || key == "me" {
                fields.insert(key.clone(), json!(text));
            } else {
                lines.push(Self::repo_line(key, text, &clean));
            }
        }
        for (key, value) in &found.notes {
            if !key.starts_with("repos.") {
                let text = value.as_str().unwrap_or("");
                lines.push(format!("{key}: {text}"));
            }
        }
        let ok = fields.is_empty() && lines.is_empty();
        let me = clean["me"].as_str().unwrap_or("");
        let count = clean["repos"].as_array().map_or(0, Vec::len);
        let message = if ok {
            let (noun, verb) = if count == 1 {
                ("repo", "reads")
            } else {
                ("repos", "read")
            };
            format!("GitHub access is fine. gh is logged in as {me}, and {count} {noun} {verb}.")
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
        if key == "_" {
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
