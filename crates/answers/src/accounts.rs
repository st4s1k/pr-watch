use std::collections::BTreeMap;

use prw_types::tokenplace::TokenPlace;
use serde::{Deserialize, Serialize};

use crate::slack::SlackAccount;
use crate::wire::NullDefault;

pub const PASTE_TOKEN_FIRST: &str = "Paste a token first.";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Accounts {
    #[serde(deserialize_with = "NullDefault::read")]
    pub stamp: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub github: GithubAccount,
    #[serde(deserialize_with = "NullDefault::read")]
    pub jira: JiraAccount,
    #[serde(deserialize_with = "NullDefault::read")]
    pub slack: SlackAccount,
    #[serde(deserialize_with = "NullDefault::read")]
    pub provider: ProviderAccounts,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct GithubAccount {
    #[serde(deserialize_with = "NullDefault::read")]
    pub hosts: Vec<GithubHost>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct GithubHost {
    #[serde(deserialize_with = "NullDefault::read")]
    pub host: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub signed_in: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub answered: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub why: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub token_place: TokenPlace,
    #[serde(deserialize_with = "NullDefault::read")]
    pub token_page: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostLogin<'a> {
    SignedIn(&'a str),
    NoToken,
    Failed(&'a str),
    NoAnswer,
}

impl GithubHost {
    pub fn login(&self) -> HostLogin<'_> {
        if !self.answered {
            HostLogin::NoAnswer
        } else if !self.signed_in.is_empty() {
            HostLogin::SignedIn(&self.signed_in)
        } else if self.why.is_empty() {
            HostLogin::NoToken
        } else {
            HostLogin::Failed(&self.why)
        }
    }

    pub fn effective_host(&self) -> &str {
        if self.host.is_empty() {
            "github.com"
        } else {
            &self.host
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SignInPrompt {
    #[serde(deserialize_with = "NullDefault::read")]
    pub asks_code: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub asks_enter: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SignIn {
    #[serde(deserialize_with = "NullDefault::read")]
    pub target: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub link: String,
    #[serde(flatten)]
    pub prompt: SignInPrompt,
    #[serde(deserialize_with = "NullDefault::read")]
    pub done: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub ok: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub cancelled: bool,
    pub error: Option<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub said: Vec<String>,
}

impl SignIn {
    pub fn running(&self) -> bool {
        !self.done && !self.cancelled
    }

    pub fn failed(&self) -> bool {
        self.done && !self.ok && !self.cancelled
    }

    pub fn failure_line(&self) -> String {
        if let Some(error) = self.error.as_deref().filter(|error| !error.is_empty()) {
            return error.to_string();
        }
        self.said
            .iter()
            .rev()
            .find(|line| !line.trim().is_empty())
            .cloned()
            .unwrap_or_else(|| "Sign-in failed.".to_string())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SignInAnswer {
    #[serde(deserialize_with = "NullDefault::read")]
    pub ok: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub sign_in: SignIn,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SignInSend {
    Code(String),
    Enter,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ProviderAccounts {
    #[serde(deserialize_with = "NullDefault::read")]
    pub claude: Login,
    pub agy: Option<Login>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct JiraAccount {
    #[serde(deserialize_with = "NullDefault::read")]
    pub site: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub team: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub email: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub token_saved: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub token_place: TokenPlace,
    #[serde(deserialize_with = "NullDefault::read")]
    pub signed_in: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub unread: String,
}

fn default_installed() -> bool {
    true
}

fn read_installed<'de, D>(deserializer: D) -> Result<bool, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(Option::<bool>::deserialize(deserializer)?.unwrap_or(true))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Login {
    #[serde(deserialize_with = "NullDefault::read")]
    pub signed_in: bool,
    #[serde(default = "default_installed", deserialize_with = "read_installed")]
    pub installed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub install_url: Option<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub why: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub account: String,
    pub sign_in: Option<SignIn>,
    pub no_answer: Option<NoAnswer>,
}

impl Default for Login {
    fn default() -> Self {
        Self {
            signed_in: false,
            installed: true,
            install_url: None,
            why: String::new(),
            account: String::new(),
            sign_in: None,
            no_answer: None,
        }
    }
}

impl Login {
    pub fn signed_out(&self) -> bool {
        !self.signed_in && self.no_answer.is_none()
    }

    pub fn account_shown(&self) -> &str {
        if self.account.is_empty() {
            "Signed in"
        } else {
            &self.account
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct NoAnswer {
    #[serde(deserialize_with = "NullDefault::read")]
    pub since: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub why: String,
}

impl NoAnswer {
    pub fn words(&self) -> String {
        format!("no answer since {}", self.since)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Access {
    #[serde(deserialize_with = "NullDefault::read")]
    pub ok: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub message: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub fields: BTreeMap<String, String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub lines: Vec<String>,
}
