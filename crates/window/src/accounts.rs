// The wire types of `GET /api/settings` and `POST /api/settings/github/access`: the GitHub and Claude Code accounts,
// a running device sign-in and the GitHub access check, parsed straight from `prw serve`.
use serde::{Deserialize, Deserializer};
use std::collections::BTreeMap;

/// Deserialises `null` as the type's default, so an unset JSON key never fails to parse.
fn null_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

/// The whole `GET /api/settings` answer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Accounts {
    #[serde(deserialize_with = "null_default")]
    pub github: GithubAccount,
    #[serde(deserialize_with = "null_default")]
    pub jira: JiraAccount,
    #[serde(deserialize_with = "null_default")]
    pub credentials: Credentials,
}

impl Accounts {
    pub fn parse(body: &str) -> Result<Accounts, serde_json::Error> {
        serde_json::from_str(body)
    }
}

/// Settings › GitHub: the saved host and login, who `gh` is signed in as, whether `gh` got an answer, and a device sign-in.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct GithubAccount {
    #[serde(deserialize_with = "null_default")]
    pub host: String,
    #[serde(deserialize_with = "null_default")]
    pub host_default: String,
    #[serde(deserialize_with = "null_default")]
    pub me: String,
    #[serde(deserialize_with = "null_default")]
    pub signed_in: String,
    #[serde(deserialize_with = "null_default")]
    pub answered: bool,
    #[serde(deserialize_with = "null_default")]
    pub why: String,
    pub sign_in: Option<SignIn>,
}

impl GithubAccount {
    /// The host `gh` asks: the saved host, or `host_default` ("github.com") while it is empty.
    pub fn effective_host(&self) -> &str {
        if !self.host.is_empty() {
            &self.host
        } else if !self.host_default.is_empty() {
            &self.host_default
        } else {
            "github.com"
        }
    }
}

/// A running or finished `gh auth login --web`: the one-time code, the device link, and what `gh` printed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SignIn {
    #[serde(deserialize_with = "null_default")]
    pub code: String,
    #[serde(deserialize_with = "null_default")]
    pub link: String,
    #[serde(deserialize_with = "null_default")]
    pub done: bool,
    #[serde(deserialize_with = "null_default")]
    pub ok: bool,
    #[serde(deserialize_with = "null_default")]
    pub said: Vec<String>,
}

/// Settings › Credentials: the logins PR Watch uses beside GitHub and Jira.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Credentials {
    #[serde(deserialize_with = "null_default")]
    pub claude: Login,
}

/// Settings › Jira: the saved site and team, saved work email, whether an API token is saved, and whether Jira is signed in.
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
    pub signed_in: bool,
}

/// One login of Credentials: whether it is signed in, or why not.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Login {
    #[serde(deserialize_with = "null_default")]
    pub signed_in: bool,
    #[serde(deserialize_with = "null_default")]
    pub why: String,
}

/// What `POST /api/settings/github/access` answers: `message` when all is well, else field errors (`github_host`, `me`)
/// and repo or host lines.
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
