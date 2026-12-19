use prw_core::tokens::TokenPlace;
use serde::{Deserialize, Deserializer};
use std::collections::BTreeMap;

fn null_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Accounts {
    #[serde(deserialize_with = "null_default")]
    pub stamp: String,
    #[serde(deserialize_with = "null_default")]
    pub github: GithubAccount,
    #[serde(deserialize_with = "null_default")]
    pub jira: JiraAccount,
    #[serde(deserialize_with = "null_default")]
    pub provider: ProviderAccounts,
}

impl Accounts {
    pub fn parse(body: &str) -> Result<Accounts, serde_json::Error> {
        serde_json::from_str(body)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct GithubAccount {
    #[serde(deserialize_with = "null_default")]
    pub hosts: Vec<GithubHost>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct GithubHost {
    #[serde(deserialize_with = "null_default")]
    pub host: String,
    #[serde(deserialize_with = "null_default")]
    pub signed_in: String,
    #[serde(deserialize_with = "null_default")]
    pub answered: bool,
    #[serde(deserialize_with = "null_default")]
    pub why: String,
    #[serde(deserialize_with = "null_default")]
    pub token_place: TokenPlace,
    #[serde(deserialize_with = "null_default")]
    pub token_page: String,
}

impl GithubHost {
    pub fn effective_host(&self) -> &str {
        if self.host.is_empty() {
            "github.com"
        } else {
            &self.host
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SignInPrompt {
    #[serde(deserialize_with = "null_default")]
    pub asks_code: bool,
    #[serde(deserialize_with = "null_default")]
    pub asks_enter: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SignIn {
    #[serde(deserialize_with = "null_default")]
    pub target: String,
    #[serde(deserialize_with = "null_default")]
    pub code: String,
    #[serde(deserialize_with = "null_default")]
    pub link: String,
    #[serde(flatten)]
    pub prompt: SignInPrompt,
    #[serde(deserialize_with = "null_default")]
    pub done: bool,
    #[serde(deserialize_with = "null_default")]
    pub ok: bool,
    #[serde(deserialize_with = "null_default")]
    pub cancelled: bool,
    #[serde(deserialize_with = "null_default")]
    pub error: String,
    #[serde(deserialize_with = "null_default")]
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
        if !self.error.is_empty() {
            return self.error.clone();
        }
        self.said
            .iter()
            .rev()
            .find(|line| !line.trim().is_empty())
            .cloned()
            .unwrap_or_else(|| "Sign-in failed.".to_string())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ProviderAccounts {
    #[serde(deserialize_with = "null_default")]
    pub claude: Login,
    pub agy: Option<Login>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct JiraAccount {
    #[serde(deserialize_with = "null_default")]
    pub site: String,
    #[serde(deserialize_with = "null_default")]
    pub team: String,
    #[serde(deserialize_with = "null_default")]
    pub email: String,
    #[serde(deserialize_with = "null_default")]
    pub token_saved: bool,
    #[serde(deserialize_with = "null_default")]
    pub token_place: TokenPlace,
    #[serde(deserialize_with = "null_default")]
    pub signed_in: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Login {
    #[serde(deserialize_with = "null_default")]
    pub signed_in: bool,
    #[serde(deserialize_with = "null_default")]
    pub why: String,
    #[serde(deserialize_with = "null_default")]
    pub account: String,
    pub sign_in: Option<SignIn>,
    pub no_answer: Option<NoAnswer>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct NoAnswer {
    #[serde(deserialize_with = "null_default")]
    pub since: String,
    #[serde(deserialize_with = "null_default")]
    pub why: String,
}

impl NoAnswer {
    pub fn words(&self) -> String {
        format!("no answer since {}", self.since)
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

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Access {
    #[serde(deserialize_with = "null_default")]
    pub ok: bool,
    #[serde(deserialize_with = "null_default")]
    pub message: String,
    #[serde(deserialize_with = "null_default")]
    pub fields: BTreeMap<String, String>,
    #[serde(deserialize_with = "null_default")]
    pub lines: Vec<String>,
}

impl Access {
    pub fn parse(body: &str) -> Result<Access, serde_json::Error> {
        serde_json::from_str(body)
    }
}
