//! Jira for the reader's facts (real.rs): the login is core's (the site of the config, the email and token `prw jira
//! login` saved), every answer but the probe's is kept 2 minutes in the temp folder, shared by every session; the
//! tickets with their links, and a ticket's changes and comments.
use std::collections::BTreeMap;

use prw_core::jira::{Fail, Jira};
use serde_json::{json, Value};

use crate::facts::{str_of, text, JiraEvent, JiraIssue};
use crate::jira::adf_first_line;
use crate::real::Real;

/// How long a Jira answer is kept.
const JIRA_KEEP_S: i64 = 120;
const FIELDS: [&str; 6] = [
    "summary",
    "issuetype",
    "status",
    "assignee",
    "updated",
    "issuelinks",
];

/// The card's words for a Jira call that failed.
fn call_why(fail: &Fail) -> String {
    let line: String = fail.to_string().chars().take(100).collect();
    format!("Jira did not answer ({line}). The board asks again in 2 minutes.")
}

/// The card's words for a Jira that did not open: no site or login says core's own line, any other is a call that failed.
fn open_why(fail: &Fail) -> String {
    match fail {
        Fail::NoLogin(line) => line.clone(),
        _ => call_why(fail),
    }
}

/// Jira's words for a link, read from this side: "implements", "blocked by", "relates to".
fn link_words(words: &str) -> &str {
    match words.strip_prefix("is") {
        Some(rest) if rest.starts_with(char::is_whitespace) => rest.trim_start(),
        _ => words,
    }
}

/// A ticket from Jira's search answer. `me` is the login's account: its tickets say "you".
pub fn issue_of(v: &Value, me: &str) -> JiraIssue {
    let f = &v["fields"];
    let (mut links, mut how) = (Vec::new(), BTreeMap::new());
    for link in f["issuelinks"].as_array().into_iter().flatten() {
        let outward = link["outwardIssue"].is_object();
        let other = str_of(
            &link[if outward {
                "outwardIssue"
            } else {
                "inwardIssue"
            }],
            "key",
        );
        if other.is_empty() {
            continue;
        }
        let words = link["type"][if outward { "outward" } else { "inward" }].as_str();
        links.push(other.to_string());
        how.entry(other.to_string()).or_insert_with(|| {
            link_words(words.filter(|w| !w.is_empty()).unwrap_or("linked")).to_string()
        });
    }
    let assignee = &f["assignee"];
    let mine = !me.is_empty() && str_of(assignee, "accountId") == me;
    JiraIssue {
        key: text(v, "key"),
        summary: text(f, "summary"),
        kind: text(&f["issuetype"], "name"),
        status: text(&f["status"], "name"),
        assignee: if mine {
            "you".into()
        } else {
            text(assignee, "displayName")
        },
        updated: text(f, "updated"),
        links,
        how,
    }
}

/// A ticket's changes and comments, oldest first. `pages` are the changelog's pages, `comments` the comments' answer.
pub fn events_of(
    pages: &[Value],
    comments: &Value,
    me: &str,
    site: &str,
    key: &str,
) -> Vec<JiraEvent> {
    let who = |a: &Value| match !me.is_empty() && str_of(a, "accountId") == me {
        true => "you".to_string(),
        false => Some(text(a, "displayName"))
            .filter(|n| !n.is_empty())
            .unwrap_or("?".into()),
    };
    let page_url = format!("{site}/browse/{key}");
    let mut events = Vec::new();
    for entry in pages
        .iter()
        .flat_map(|p| p["values"].as_array().into_iter().flatten())
    {
        for item in entry["items"].as_array().into_iter().flatten() {
            let field = text(item, "field");
            let to = match field == "assignee" && !me.is_empty() && str_of(item, "to") == me {
                true => "you".to_string(),
                false => text(item, "toString"),
            };
            events.push(JiraEvent {
                at: text(entry, "created"),
                who: who(&entry["author"]),
                kind: "change".into(),
                field,
                from: text(item, "fromString"),
                to,
                url: page_url.clone(),
                ..JiraEvent::default()
            });
        }
    }
    for c in comments["comments"].as_array().into_iter().flatten() {
        let at = Some(text(c, "updated")).filter(|u| !u.is_empty());
        events.push(JiraEvent {
            at: at.unwrap_or_else(|| text(c, "created")),
            who: who(&c["author"]),
            kind: "comment".into(),
            what: adf_first_line(&c["body"]),
            url: format!("{page_url}?focusedCommentId={}", str_of(c, "id")),
            ..JiraEvent::default()
        });
    }
    events.sort_by(|a, b| a.at.cmp(&b.at));
    events
}

/// The `updated` of each ticket of a search answer.
fn stamps_of_search(found: &Value) -> BTreeMap<String, String> {
    let issues = found["issues"].as_array().into_iter().flatten();
    issues
        .map(|i| (text(i, "key"), text(&i["fields"], "updated")))
        .collect()
}

impl Real {
    /// Jira, opened at the first ask; an `Err` is the card's why.
    fn jira(&self) -> Result<&Jira, String> {
        let opened = self
            .jira
            .get_or_init(|| Jira::open(&self.state_dir).map_err(|f| open_why(&f)));
        opened.as_ref().map_err(String::clone)
    }

    /// One Jira answer kept 2 minutes under `name`; a failure is not kept.
    fn kept_ask(
        &self,
        name: &Value,
        call: impl FnOnce(&Jira) -> Result<Value, Fail>,
    ) -> Result<Value, String> {
        let jira = self.jira()?;
        let mut why = "Jira did not answer. The board asks again in 2 minutes.".to_string();
        let kept = self.cached(&name.to_string(), JIRA_KEEP_S, || {
            call(jira).map_err(|fail| why = call_why(&fail)).ok()
        });
        kept.ok_or(why)
    }

    fn get(&self, path: &str) -> Result<Value, String> {
        self.kept_ask(&json!(["jira", path]), |jira| jira.get(path))
    }

    /// The login's account id.
    fn account(&self) -> Result<String, String> {
        Ok(text(&self.get("/rest/api/3/myself")?, "accountId"))
    }

    pub(crate) fn site(&self) -> Result<String, String> {
        Ok(self.jira()?.site().to_string())
    }

    pub(crate) fn issues(&self, keys: &[String]) -> Result<Vec<JiraIssue>, String> {
        if keys.is_empty() {
            return Ok(Vec::new());
        }
        let me = self.account()?;
        let mut sorted = keys.to_vec();
        sorted.sort();
        let body = json!({"jql": format!("key in ({})", sorted.join(",")), "fields": FIELDS, "maxResults": keys.len()});
        let found = self.kept_ask(&json!(["jira", &body]), |jira| jira.search(&body))?;
        let issues = found["issues"].as_array().into_iter().flatten();
        Ok(issues.map(|i| issue_of(i, &me)).collect())
    }

    /// The change probe: one search, only `updated`, asked every time, never read from the cache or written to it.
    pub(crate) fn probe(
        &self,
        keys: &[String],
        parent: &str,
    ) -> Result<BTreeMap<String, String>, String> {
        let jql = format!("key in ({}) OR parent = {parent}", keys.join(","));
        let body = json!({"jql": jql, "fields": ["updated"], "maxResults": 100});
        let found = self.jira()?.search(&body).map_err(|fail| call_why(&fail))?;
        Ok(stamps_of_search(&found))
    }

    pub(crate) fn events(&self, key: &str) -> Result<Vec<JiraEvent>, String> {
        let (me, site) = (self.account()?, self.site()?);
        let (mut pages, mut start) = (Vec::new(), 0);
        loop {
            let page = self.get(&format!(
                "/rest/api/3/issue/{key}/changelog?startAt={start}&maxResults=100"
            ))?;
            let count = page["values"].as_array().map_or(0, Vec::len);
            let last = page["isLast"].as_bool().unwrap_or(true);
            pages.push(page);
            if last || count == 0 {
                break;
            }
            start += count;
        }
        let comments = self.get(&format!(
            "/rest/api/3/issue/{key}/comment?orderBy=-created&maxResults=30"
        ))?;
        Ok(events_of(&pages, &comments, &me, &site, key))
    }
}

#[cfg(test)]
#[path = "tests/jirahttp.rs"]
mod tests;
