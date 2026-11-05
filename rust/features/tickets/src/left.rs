//! `prw step <KEY> pr` asks Jira first: a ticket that is not yours any more, or is Done, is no longer the session's to
//! push (a ticket in a testing status stays yours, `testing.rs`). The session is told to stop (exit 3) and nothing moves. A Jira that cannot be asked, or no login, lets it go on.
use std::path::Path;

use prw_core::jira::Jira;

use crate::testing;

/// The line that stops the session when `key` left you in Jira, else none.
pub fn stop(state_dir: &Path, key: &str) -> Option<String> {
    let key = prw_core::paths::ticket_of(key);
    let jira = Jira::open(state_dir).ok()?;
    let me = jira.get("/rest/api/3/myself").ok()?;
    let issue = jira
        .get(&format!("/rest/api/3/issue/{key}?fields=assignee,status"))
        .ok()?;
    let fields = &issue["fields"];
    let tested = testing::named(
        fields["status"]["name"].as_str().unwrap_or(""),
        &testing::given(state_dir),
    );
    let why = if fields["assignee"]["accountId"] != me["accountId"] && !tested {
        "it is not yours in Jira any more"
    } else if fields["status"]["statusCategory"]["key"] == "done" {
        "it is Done in Jira"
    } else {
        return None;
    };
    Some(format!(
        "Stop: {key}: {why}. Push nothing; leave your branch, your folder and the plan as they are."
    ))
}
