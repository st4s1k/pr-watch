//! A ticket in testing stays yours, whoever has it now: a tester takes it, the work is still yours (the maintainer,
//! 2026-10-15). A testing status has "test" or "QA" in its name (In Testing, Ready for QA), or Settings › Tickets'
//! Testing statuses names it (`tickets.testing_statuses`, names split by commas, case ignored). The search reads your
//! tickets and those you had that are in a testing status now. Jira's status names are asked once a day and kept.
use prw_core::clock;
use prw_core::config::Settings;
use prw_core::jira::Jira;
use prw_core::keep;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use serde_json::{json, Value};

const KEPT: &str = "tickets-statuses";
const DAY: i64 = 86_400;

/// The names Settings › Tickets' Testing statuses gives, as typed: "Verify, UAT" is ["Verify", "UAT"].
pub fn given(state_dir: &StateDir) -> Vec<String> {
    Settings::of(state_dir).setting("tickets")["testing_statuses"]
        .as_str()
        .unwrap_or("")
        .split(',')
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty())
        .collect()
}

/// True for a status name of testing: "test" in it, "QA" as a word, or one of `extra`.
pub fn named(name: &str, extra: &[String]) -> bool {
    let text = name.trim().to_lowercase();
    !text.is_empty()
        && (text.contains("test")
            || text
                .split(|c: char| !c.is_alphanumeric())
                .any(|word| word == "qa")
            || extra.iter().any(|one| one.to_lowercase() == text))
}

/// True for a status name of delivered work: a testing one (`named`), or one that says "deployed" or "verified"
/// (Deployed on DEV, Verified on Dev, Verified on Stage). Only a row's words use it: such a ticket's PR may be one this
/// store never kept (it merged before the store began), so the status is all there is to go by.
pub fn delivered(name: &str, extra: &[String]) -> bool {
    let text = name.trim().to_lowercase();
    named(name, extra) || text.contains("deployed") || text.contains("verified")
}

/// Jira's status names of `site`, kept for a day.
fn statuses(conn: &mut Connection, jira: &Jira, now: i64) -> Vec<String> {
    let kept: Value = keep::serve_get(conn, KEPT)
        .ok()
        .flatten()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    let fresh = kept["site"] == jira.site() && kept["at"].as_i64().is_some_and(|at| now - at < DAY);
    let names = if fresh {
        kept["names"].clone()
    } else {
        match jira.get("/rest/api/3/status") {
            Ok(listed) => {
                let names: Vec<&str> = listed
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|one| one["name"].as_str())
                    .collect();
                let put = json!({"site": jira.site(), "at": now, "names": names});
                let _ = keep::serve_put(conn, KEPT, &put.to_string());
                put["names"].clone()
            }
            Err(_) => kept["names"].clone(), // the search goes on with what was kept
        }
    };
    names
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|one| one.as_str().map(String::from))
        .collect()
}

/// The testing statuses of the site, each once as Jira spells it. A name in Settings that Jira has no status of stays
/// out: the search would fail on it.
pub fn names(state_dir: &StateDir, conn: &mut Connection, jira: &Jira) -> Vec<String> {
    let extra = given(state_dir);
    let mut found: Vec<String> = Vec::new();
    for name in statuses(conn, jira, clock::now()) {
        if named(&name, &extra) && !found.iter().any(|one| one.eq_ignore_ascii_case(&name)) {
            found.push(name);
        }
    }
    found
}

fn quoted(name: &str) -> String {
    format!("\"{}\"", name.replace('\\', "\\\\").replace('"', "\\\""))
}

/// My tickets' search: your tickets, and those you had that are in a testing status now, in Jira's rank.
pub fn jql(testing: &[String]) -> String {
    const MINE: &str = "assignee = currentUser()";
    if testing.is_empty() {
        return format!("{MINE} ORDER BY Rank ASC");
    }
    let list: Vec<String> = testing.iter().map(|one| quoted(one)).collect();
    format!(
        "{MINE} OR (assignee was currentUser() AND status in ({})) ORDER BY Rank ASC",
        list.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_status_is_testing_by_its_words_or_by_settings() {
        let extra = vec!["Verify".to_string()];
        for yes in ["In Testing", "Ready for QA", "QA", "verify", " Verify "] {
            assert!(named(yes, &extra), "{yes}");
        }
        for no in ["", "In Progress", "Aqaba", "Done"] {
            assert!(!named(no, &extra), "{no}");
        }
    }

    #[test]
    fn the_search_adds_the_testing_statuses_quoted() {
        assert_eq!(jql(&[]), "assignee = currentUser() ORDER BY Rank ASC");
        assert_eq!(
            jql(&["In Testing".into(), "Say \"hi\"".into()]),
            "assignee = currentUser() OR (assignee was currentUser() AND status in (\"In Testing\", \"Say \\\"hi\\\"\")) ORDER BY Rank ASC"
        );
    }
}
