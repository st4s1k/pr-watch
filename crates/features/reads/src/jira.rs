//! What a chat reads of Jira: `read board [open|<words>]` and `read ticket <KEY>`. Reads only.
use prw_core::config::Settings;
use prw_core::jira::{adf, Jira};
use prw_core::statedir::StateDir;
use prw_core::wire::{usage, Failure};
use serde_json::{json, Value};

fn prw_jira_failure(fail: prw_core::jira::Fail) -> Failure {
    usage(match fail {
        prw_core::jira::Fail::NoLogin(line)
        | prw_core::jira::Fail::Refused(line)
        | prw_core::jira::Fail::Failed { line, .. } => line,
    })
}

/// The words of a search, safe to put between quotes.
fn quoted(words: &str) -> String {
    words.replace(['"', '\\'], " ")
}

/// The Jira reads of a chat.
pub struct JiraRead<'a> {
    pub state_dir: &'a StateDir,
}

impl JiraRead<'_> {
    fn open(&self) -> Result<Jira, Failure> {
        Jira::open(self.state_dir).map_err(prw_jira_failure)
    }

    /// `read board [open|<words>]`: the team's open tickets, or a search by words, done ones too: key, summary, state,
    /// assignee.
    pub fn board(&self, words: &[&str]) -> Result<String, Failure> {
        let jira = self.open()?;
        let project = Settings::of(self.state_dir)
            .setting("jira_project")
            .as_str()
            .map(String::from)
            .filter(|project| !project.is_empty());
        let scope = project.map_or(String::new(), |project| {
            format!("project = {} AND ", quoted(&project))
        });
        let jql = match words {
            [] | ["open"] => format!("{scope}statusCategory != Done ORDER BY updated DESC"),
            words => format!(
                "{scope}text ~ \"{}\" ORDER BY updated DESC",
                quoted(&words.join(" "))
            ),
        };
        let found = jira
            .search(
                &json!({"jql": jql, "fields": ["summary", "status", "assignee"], "maxResults": 50}),
            )
            .map_err(prw_jira_failure)?;
        Ok(found["issues"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|one| {
                let field = |name: &str, inner: &str| {
                    one["fields"][name][inner]
                        .as_str()
                        .unwrap_or("-")
                        .to_string()
                };
                format!(
                    "{} · {} · {} · {}\n",
                    one["key"].as_str().unwrap_or(""),
                    one["fields"]["summary"].as_str().unwrap_or(""),
                    field("status", "name"),
                    field("assignee", "displayName")
                )
            })
            .collect())
    }

    pub(crate) fn key(key: &str) -> Result<&str, Failure> {
        if key.split_once('-').is_none_or(|(project, number)| {
            project.is_empty()
                || !project
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
                || number.is_empty()
                || !number.bytes().all(|b| b.is_ascii_digit())
        }) {
            return Err(usage(format!("{key:?} is not a ticket key")));
        }
        Ok(key)
    }

    fn facts_of(key: &str, fields: &Value) -> String {
        let mut out = format!(
            "{key} · {}\nstatus: {}\n\n{}\n",
            fields["summary"].as_str().unwrap_or(""),
            fields["status"]["name"].as_str().unwrap_or(""),
            adf::plain(&fields["description"]).trim()
        );
        out.push_str("\nsubtasks:\n");
        for sub in fields["subtasks"].as_array().into_iter().flatten() {
            out.push_str(&format!(
                "  {} · {}\n",
                sub["key"].as_str().unwrap_or(""),
                sub["fields"]["summary"].as_str().unwrap_or("")
            ));
        }
        out.push_str("\nlinks:\n");
        for link in fields["issuelinks"].as_array().into_iter().flatten() {
            let (words, other) = if link["inwardIssue"].is_object() {
                (
                    link["type"]["inward"].as_str().unwrap_or(""),
                    &link["inwardIssue"],
                )
            } else {
                (
                    link["type"]["outward"].as_str().unwrap_or(""),
                    &link["outwardIssue"],
                )
            };
            out.push_str(&format!(
                "  {words} {}\n",
                other["key"].as_str().unwrap_or("")
            ));
        }
        out
    }

    fn issue(&self, key: &str, fields: &str) -> Result<Value, Failure> {
        self.open()?
            .get(&format!("/rest/api/3/issue/{key}?fields={fields}"))
            .map_err(prw_jira_failure)
    }

    pub fn facts(&self, key: &str) -> Result<String, Failure> {
        let key = Self::key(key)?;
        let issue = self.issue(key, "summary,status,description,subtasks,issuelinks")?;
        Ok(Self::facts_of(key, &issue["fields"]))
    }

    /// `read ticket <KEY>`: its whole text, criteria, subtasks, links, comments.
    pub fn ticket(&self, key: &str) -> Result<String, Failure> {
        let key = Self::key(key)?;
        let issue = self.issue(
            key,
            "summary,status,description,subtasks,issuelinks,comment",
        )?;
        let fields = &issue["fields"];
        let mut out = Self::facts_of(key, fields);
        out.push_str("\ncomments:\n");
        for comment in fields["comment"]["comments"]
            .as_array()
            .into_iter()
            .flatten()
        {
            out.push_str(&format!(
                "  {}: {}\n",
                comment["author"]["displayName"].as_str().unwrap_or(""),
                adf::plain(&comment["body"]).trim()
            ));
        }
        Ok(out)
    }
}
