use std::path::Path;
use std::time::Duration;

use serde_json::{json, Value};

use super::compareanswer::CompareAnswer;
use super::numberedpr::NumberedPr;
use super::openlist::OpenList;
use super::prlist::{self, PrList, MINE};
use super::tipanswer::TipAnswer;
use super::{encode, names, GithubApi, LIMIT};
use prw_core::githost::{Compared, Keyed, OpenPr, Wrote};
use prw_core::HostError as Error;
use prw_types::commitsha::CommitSha;
use prw_types::prkey::PrNumber;
use prw_types::settings::Repo;
use prw_types::ticketkey::TicketKey;

const NAMED: &str = "query($owner: String!, $name: String!, $key: String!) { repository(owner: $owner, name: $name) \
    { refs(refPrefix: \"refs/heads/\", query: $key, first: 100) { nodes { name } } } }";
const MISSING: &str = "reference does not exist";

pub(super) struct GithubBranches<'a> {
    pub(super) github: &'a GithubApi,
    pub(super) repo: &'a Repo,
}

impl GithubBranches<'_> {
    fn listed(&self, list: &PrList) -> Result<Vec<Value>, Error> {
        let out = self
            .github
            .graphql_within(self.repo, &list.query(), list.variables(), LIMIT)?;
        let nodes = PrList::nodes(&out).map_err(|why| Error::Json {
            step: "the PR list is not read",
            why,
        })?;
        Ok(nodes)
    }

    fn listed_own(&self, list: &PrList) -> Result<Vec<Value>, Error> {
        Ok(self
            .listed(list)?
            .into_iter()
            .filter(|one| one["isCrossRepository"] != true)
            .collect())
    }

    fn repository(&self, query: &str, extra: &[(&str, &str)]) -> Result<Value, Error> {
        self.repository_within(query, extra, LIMIT)
    }

    fn repository_within(
        &self,
        query: &str,
        extra: &[(&str, &str)],
        limit: Duration,
    ) -> Result<Value, Error> {
        let more = extra
            .iter()
            .map(|(name, value)| ((*name).to_string(), (*value).into()))
            .collect();
        let out = self.github.graphql_within(self.repo, query, more, limit)?;
        let page: Value =
            serde_json::from_str(&out).map_err(|why| GithubApi::garbled(self.repo, why))?;
        Ok(page["data"]["repository"].clone())
    }

    pub(super) fn branch_tips(
        &self,
        branch_names: &[String],
        limit: Duration,
    ) -> Result<Vec<Keyed<String, CommitSha>>, Error> {
        let (query, fields) = (
            TipAnswer::query(branch_names),
            TipAnswer::variables(branch_names),
        );
        let out = self
            .github
            .graphql_within(self.repo, &query, fields, limit)?;
        TipAnswer::read(&out, branch_names).map_err(|why| GithubApi::garbled(self.repo, why))
    }

    pub(super) fn behind(&self, tip: &str, head: &str, limit: Duration) -> Result<Compared, Error> {
        let path = format!("repos/{}/compare/{tip}...{head}?per_page=1", self.repo.repo);
        let out = self
            .github
            .within(&self.repo.host, &path, limit)
            .map_err(Error::from_failed)?;
        CompareAnswer::read(&out).map_err(|why| GithubApi::garbled(self.repo, why))
    }

    pub(super) fn open_prs(&self) -> Result<Vec<OpenPr>, Error> {
        let list = PrList {
            states: "OPEN",
            head: None,
            first: 100,
        };
        Ok(OpenList::read(&self.listed(&list)?))
    }

    pub(super) fn search_prs(
        &self,
        state: &str,
        search: Option<&str>,
    ) -> Result<Vec<OpenPr>, Error> {
        if let Some(q) = search {
            let qualifier = match state {
                "open" => " is:open",
                "merged" => " is:merged",
                _ => "",
            };
            let query = format!("repo:{} is:pr{qualifier} {q}", self.repo.repo);
            let out =
                self.github
                    .ask(&self.repo.host, prlist::SEARCH, &json!({"q": query}), LIMIT)?;
            let nodes = PrList::found(&out).map_err(|why| Error::Json {
                step: "the PR search is not read",
                why,
            })?;
            return Ok(OpenList::read(&nodes));
        }
        let states = match state {
            "merged" => "MERGED",
            "all" => "OPEN, CLOSED, MERGED",
            _ => "OPEN",
        };
        let list = PrList {
            states,
            head: None,
            first: 100,
        };
        Ok(OpenList::read(&self.listed(&list)?))
    }

    pub(super) fn branches_named(&self, key: &TicketKey) -> Result<Vec<String>, Error> {
        let found = self.repository(NAMED, &[("key", key.as_str())])?;
        Ok(names(&found["refs"]))
    }

    pub(super) fn branches_within(
        &self,
        keys: &[TicketKey],
        limit: Duration,
    ) -> Result<Vec<String>, Error> {
        if keys.is_empty() {
            return Ok(Vec::new());
        }
        let declared: Vec<String> = (0..keys.len())
            .map(|n| format!(", $k{n}: String!"))
            .collect();
        let asked: Vec<String> = (0..keys.len())
            .map(|n| {
                format!(
                    "k{n}: refs(refPrefix: \"refs/heads/\", query: $k{n}, first: 100) {{ nodes {{ name }} }}"
                )
            })
            .collect();
        let query = format!(
            "query($owner: String!, $name: String!{}) {{ repository(owner: $owner, name: $name) {{ {} }} }}",
            declared.concat(),
            asked.join(" ")
        );
        let values: Vec<(String, &str)> = keys
            .iter()
            .enumerate()
            .map(|(n, key)| (format!("k{n}"), key.as_str()))
            .collect();
        let extra: Vec<(&str, &str)> = values
            .iter()
            .map(|(name, key)| (name.as_str(), *key))
            .collect();
        let found = self.repository_within(&query, &extra, limit)?;
        let mut all: Vec<String> = (0..keys.len())
            .flat_map(|n| names(&found[format!("k{n}")]))
            .collect();
        all.sort();
        all.dedup();
        Ok(all)
    }

    pub(super) fn open_prs_on(&self, branch: &str) -> Result<Vec<String>, Error> {
        let owner = self.repo.repo.owner();
        let quoted = encode(branch, false);
        let mut found = Vec::new();
        for side in [format!("base={quoted}"), format!("head={owner}:{quoted}")] {
            let path = format!(
                "repos/{}/pulls?state=open&{side}&per_page=10",
                self.repo.repo
            );
            let out = self.github.read(self.repo, &path)?;
            let listed: Vec<NumberedPr> =
                serde_json::from_str(&out).map_err(|why| Error::Garbled {
                    what: "GitHub's open PRs".into(),
                    why,
                })?;
            found.extend(listed.iter().map(|one| one.number.to_string()));
        }
        found.sort();
        found.dedup();
        Ok(found)
    }

    pub(super) fn open_pr_on(&self, branch: &str) -> Result<Option<String>, Error> {
        let list = PrList {
            states: "OPEN",
            head: Some(branch),
            first: 1,
        };
        let found = self.listed(&list)?;
        Ok(found
            .first()
            .and_then(|one| one["url"].as_str())
            .filter(|url| !url.is_empty())
            .map(String::from))
    }

    pub(super) fn base_merged(&self, branch: &str) -> Result<bool, Error> {
        let list = PrList {
            states: "OPEN, CLOSED, MERGED",
            head: Some(branch),
            first: 10,
        };
        let all = self.listed(&list)?;
        let newest = all.iter().max_by_key(|one| one["number"].as_u64());
        Ok(newest.is_some_and(|one| one["state"] == "MERGED")
            && !all.iter().any(|one| one["state"] == "OPEN"))
    }

    pub(super) fn delete_branch(&self, branch: &str) -> Wrote {
        let path = format!(
            "repos/{}/git/refs/heads/{}",
            self.repo.repo,
            encode(branch, true)
        );
        match self.github.write_rest(self.repo, "DELETE", &path, None) {
            Wrote::Refused(why) if why.0.to_lowercase().contains(MISSING) => Wrote::Already,
            other => other,
        }
    }

    pub(super) fn create_pr(
        &self,
        branch: &str,
        base: &str,
        title: &str,
        body: &Path,
        draft: bool,
    ) -> Wrote {
        if let Err(refused) = GithubApi::check_outward(self.repo, title) {
            return refused;
        }
        let text = match std::fs::read_to_string(body) {
            Ok(text) => text,
            Err(why) => {
                return Wrote::Refused(prw_core::githost::Why(format!(
                    "cannot read {}: {why}",
                    body.display()
                )))
            }
        };
        if let Err(refused) = GithubApi::check_outward(self.repo, &text) {
            return refused;
        }
        let path = format!("repos/{}/pulls", self.repo.repo);
        let payload = json!({
            "title": title,
            "head": branch,
            "base": base,
            "body": text,
            "draft": draft,
        });
        match self
            .github
            .write_rest(self.repo, "POST", &path, Some(payload))
        {
            Wrote::Done(out) => {
                let url = serde_json::from_str::<Value>(&out)
                    .ok()
                    .and_then(|created| created["html_url"].as_str().map(String::from))
                    .unwrap_or_default();
                Wrote::Done(url)
            }
            other => other,
        }
    }

    pub(super) fn merged_under(
        &self,
        branch: &str,
        default: &str,
    ) -> Result<Option<(PrNumber, CommitSha)>, Error> {
        let list = PrList {
            states: "OPEN, CLOSED, MERGED",
            head: Some(branch),
            first: 10,
        };
        let own = self.listed_own(&list)?;
        let own: Vec<&Value> = own.iter().collect();
        if own.iter().any(|one| one["state"] == "OPEN") {
            return Ok(None);
        }
        let Some(newest) = own.iter().max_by_key(|one| one["number"].as_u64()) else {
            return Ok(None);
        };
        let by_you = newest["state"] == "MERGED"
            && newest["baseRefName"] == default
            && self.repo.me.as_ref().is_some_and(|me| {
                newest["author"]["login"]
                    .as_str()
                    .is_some_and(|by| me.is(by))
            });
        Ok(by_you
            .then(|| {
                Some((
                    PrNumber::new(newest["number"].as_u64().unwrap_or(0)),
                    newest["headRefOid"].as_str()?.parse().ok()?,
                ))
            })
            .flatten())
    }

    pub(super) fn merged_into(&self, default: &str) -> Result<Vec<(PrNumber, CommitSha)>, Error> {
        let Some(me) = self.repo.me.as_ref() else {
            return Ok(Vec::new());
        };
        let search = format!(
            "repo:{} is:pr is:merged author:{me} base:{default}",
            self.repo.repo
        );
        let out = self
            .github
            .ask(&self.repo.host, MINE, &json!({"q": search}), LIMIT)?;
        let listed: Vec<Value> = PrList::found(&out)
            .map_err(|why| Error::Json {
                step: "the PR list is not read",
                why,
            })?
            .into_iter()
            .filter(|one| one["isCrossRepository"] != true)
            .collect();
        Ok(listed
            .iter()
            .filter_map(|one| {
                Some((
                    PrNumber::new(one["number"].as_u64().unwrap_or(0)),
                    one["headRefOid"].as_str()?.parse().ok()?,
                ))
            })
            .collect())
    }
}
