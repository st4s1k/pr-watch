use std::time::Duration;

use serde_json::{json, Value};

use super::account::AccountAnswer;
use super::call::Call;
use super::endedpage::EndedPage;
use super::visiblelist::VisibleList;
use super::wrote::WriteAnswer;
use super::{encode, GithubApi, LIMIT};
use crate::keychain::Keychain;
use prw_core::githost::{EndedPr, SignInRefused, Unread, VisibleRepo};
use prw_core::process::Failed;
use prw_core::reach::Reach;
use prw_core::tokens::TokenPlace;
use prw_core::HostError as Error;
use prw_types::gitlogin::{BadGitLogin, GitLogin};
use prw_types::reposlug::RepoSlug;

const LOOK: Duration = Duration::from_secs(15);
const SEARCH: &str = "query($q: String!, $after: String) { search(query: $q, type: ISSUE, first: 100, after: $after) \
    { pageInfo { hasNextPage endCursor } nodes { ... on PullRequest { number title url closedAt mergedAt headRefName body \
    repository { nameWithOwner } } } } }";
const SEARCH_PAGES: usize = 10;
const ENDED: &str = "is:pr author:@me is:closed";
const SCOPES: [&str; 3] = ["repo", "read:org", "workflow"];

pub(super) struct GithubHost<'a> {
    pub(super) github: &'a GithubApi,
    pub(super) host: &'a str,
}

impl GithubHost<'_> {
    fn asked(&self, path: &str) -> Result<String, Unread> {
        self.github
            .api
            .read(self.host, path, LIMIT)
            .map_err(|failed| Unread {
                reach: failed.reach(),
                why: AccountAnswer::brief(&WriteAnswer::said(&failed)),
            })
    }

    fn look(&self, path: &str) -> Result<String, Failed> {
        self.github.within(self.host, path, LOOK)
    }

    pub(super) fn visible(&self) -> Result<Vec<VisibleRepo>, Error> {
        let items = self
            .github
            .api
            .pages(
                self.host,
                "user/repos?per_page=100&sort=pushed&affiliation=owner,collaborator,organization_member",
                LIMIT,
            )
            .map_err(|failed| AccountAnswer::brief_error(Error::from_failed(failed)))?;
        Ok(VisibleList::read(&items))
    }

    pub(super) fn my_ended(&self, since: Option<String>) -> Result<Vec<EndedPr>, Error> {
        let query = match since {
            Some(since) => format!("{ENDED} closed:>={since}"),
            None => ENDED.to_string(),
        };
        let mut found = Vec::new();
        let mut after = String::new();
        for _ in 0..SEARCH_PAGES {
            let mut variables = json!({"q": query});
            if !after.is_empty() {
                variables["after"] = after.clone().into();
            }
            let out = self
                .github
                .ask(self.host, SEARCH, &variables, LIMIT)
                .map_err(AccountAnswer::brief_error)?;
            let page = EndedPage::read(&out).map_err(|why| Error::Garbled {
                what: format!("GitHub's search answer on {} is no JSON", self.host),
                why,
            })?;
            found.extend(page.prs);
            let Some(next) = page.next else {
                break;
            };
            after = next;
        }
        Ok(found)
    }

    pub(super) fn login(&self) -> Result<GitLogin, Unread> {
        let out = self.asked("user")?;
        let body: Value = serde_json::from_str(&out).unwrap_or(Value::Null);
        let trimmed = body["login"].as_str().unwrap_or_default().trim();
        if trimmed.is_empty() {
            return Err(Unread {
                why: "GitHub did not say who the token is".into(),
                reach: Reach::Answered,
            });
        }
        trimmed.parse().map_err(|why: BadGitLogin| Unread {
            why: why.to_string(),
            reach: Reach::Answered,
        })
    }

    pub(super) fn unreadable(&self, repo: &RepoSlug) -> Option<Unread> {
        self.asked(&format!("repos/{repo}")).err()
    }

    pub(super) fn quick_login(&self) -> Result<Option<GitLogin>, Failed> {
        let answer = self.github.api.get(self.host, "user", LOOK)?;
        if answer.status == 401 {
            return Ok(None);
        }
        let body: Value = serde_json::from_str(&answer.ok()?.body).map_err(|why| {
            Failed::Said(format!("GitHub's answer for the user is no JSON: {why}"))
        })?;
        body["login"]
            .as_str()
            .filter(|login| !login.is_empty())
            .map(|login| {
                login
                    .parse()
                    .map_err(|why: BadGitLogin| Failed::Said(why.to_string()))
            })
            .transpose()
    }

    pub(super) fn quick_repo(&self, repo: &RepoSlug) -> Result<(), Failed> {
        self.look(&format!("repos/{repo}")).map(drop)
    }

    pub(super) fn signed_in(&self) -> bool {
        matches!(self.quick_login(), Ok(Some(_)))
    }

    pub(super) fn unreachable(&self) -> bool {
        self.github
            .api
            .get(self.host, "rate_limit", LOOK)
            .is_err_and(|failed| failed.is_network())
    }

    pub(super) fn sign_in(&self, token: &str) -> Result<GitLogin, SignInRefused> {
        let unsaved = |failed: Failed| {
            let why = WriteAnswer::said(&failed);
            if failed.is_network() {
                SignInRefused::Unreached(why)
            } else {
                SignInRefused::Unsaved(why)
            }
        };
        let answer = self
            .github
            .api
            .fetch(self.host, Some(token), &Call::get("user", LOOK))
            .map_err(unsaved)?;
        if answer.status == 401 {
            return Err(SignInRefused::Refused);
        }
        let scopes = answer.scopes();
        let answer = answer.ok().map_err(unsaved)?;
        if let Some(missing) = scopes
            .map(|held| scopes_lacking(&held))
            .filter(|lack| !lack.is_empty())
        {
            return Err(SignInRefused::Lacks(missing));
        }
        let login: GitLogin = serde_json::from_str::<Value>(&answer.body)
            .ok()
            .and_then(|body| body["login"].as_str()?.parse().ok())
            .ok_or_else(|| SignInRefused::Unsaved("GitHub did not say who the token is".into()))?;
        Keychain::for_optional(self.github.api.state_dir())
            .put_github(self.host, token)
            .map_err(unsaved)?;
        let cache_host = if self.host.is_empty() {
            "github.com"
        } else {
            self.host
        };
        prw_core::login::LoginCache::put(cache_host, login.clone(), prw_types::clock::now());
        Ok(login)
    }

    pub(super) fn credential(&self) -> Option<String> {
        Keychain::for_optional(self.github.api.state_dir())
            .get_github(self.host)
            .ok()
            .flatten()
    }

    pub(super) fn token_place(&self) -> TokenPlace {
        Keychain::for_optional(self.github.api.state_dir()).github_place(self.host)
    }

    pub(super) fn token_page(&self, note: &str) -> String {
        let host = if self.host.is_empty() {
            "github.com"
        } else {
            self.host
        };
        format!(
            "https://{host}/settings/tokens/new?scopes={}&description={}",
            SCOPES.join(","),
            encode(note, false)
        )
    }
}

fn scopes_lacking(held: &[String]) -> Vec<String> {
    let has = |scope: &str| held.iter().any(|one| one == scope);
    let org = has("read:org") || has("write:org") || has("admin:org");
    SCOPES
        .iter()
        .filter(|scope| match **scope {
            "read:org" => !org,
            other => !has(other),
        })
        .map(ToString::to_string)
        .collect()
}
