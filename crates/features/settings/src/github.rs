//! What Save asks GitHub: each repo readable with gh on its host, and gh logged in as the right login on each host (a
//! wrong login would post reviews and comments under another name). An answer of no is an error and refuses the save;
//! a call that got no answer is a note and refuses nothing.
use std::collections::BTreeMap;

use prw_core::github::{Github, Unread};
use prw_core::process::STOPPED;
use prw_core::reach::Reach;
use serde_json::{json, Map, Value};

/// What a repo's row says when its read got no answer.
pub const UNCHECKED: &str = "not checked, GitHub does not answer";
/// What a host's line says when a call to it got no answer.
pub const SILENT: &str = "GitHub does not answer";

/// What GitHub said of a clean config, each `{field: text}`: the errors refuse the save, the notes do not.
#[derive(Default)]
pub struct Asked {
    pub errors: Map<String, Value>,
    pub notes: Map<String, Value>,
}

/// gh, or why it cannot run: nothing was asked, so nothing was answered.
fn find() -> Result<Github, Unread> {
    Github::find().map_err(|why| Unread {
        why,
        reach: Reach::Turned,
    })
}

/// The account gh posts as on `host`, or why not with how far the call got.
fn login_asked(host: &str) -> Result<String, Unread> {
    find()?.login(host)
}

/// None when gh can read owner/repo on host, else why not with how far the call got.
fn read_asked(host: &str, repo: &str) -> Option<Unread> {
    match find() {
        Ok(github) => github.unreadable(host, repo),
        Err(unread) => Some(unread),
    }
}

/// True when the call got no answer: lost on the way or never sent. A host that turned it away refuses as an answer,
/// and so does a call stopped with its check: GitHub was never asked.
fn silent(unread: &Unread) -> bool {
    matches!(unread.reach, Reach::Lost | Reach::Offline) && !unread.why.contains(STOPPED)
}

/// The account gh posts as on `host`.
pub fn login_of(host: &str) -> Result<String, String> {
    login_asked(host).map_err(|unread| unread.why)
}

/// None when gh can read owner/repo on host, else the error.
pub fn readable(host: &str, repo: &str) -> Option<String> {
    read_asked(host, repo).map(|unread| unread.why)
}

/// What GitHub says of a clean config: an error for each answer of no, a note for each call that got no answer.
pub fn checks(clean: &Value) -> Asked {
    let default_host = clean["github_host"]
        .as_str()
        .unwrap_or("github.com")
        .to_string();
    let repos: Vec<(String, String, String)> = clean["repos"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|repo| {
            let own = |key: &str| repo[key].as_str().filter(|text| !text.is_empty());
            (
                own("host").unwrap_or(&default_host).to_string(),
                own("repo").unwrap_or("").to_string(),
                own("me").or(clean["me"].as_str()).unwrap_or("").to_string(),
            )
        })
        .collect();
    let mut wanted: BTreeMap<(String, String), String> = BTreeMap::new();
    for (index, (host, _, login)) in repos.iter().enumerate() {
        let field = if *host == default_host && clean["me"].as_str() == Some(login) {
            "me".to_string()
        } else {
            format!("repos.{index}")
        };
        wanted.entry((host.clone(), login.clone())).or_insert(field);
    }
    let (logins, reads) = std::thread::scope(|scope| {
        let mut hosts: Vec<&String> = wanted.keys().map(|(host, _)| host).collect();
        hosts.dedup();
        let logins: Vec<_> = hosts
            .iter()
            .map(|host| (host.to_string(), scope.spawn(|| login_asked(host))))
            .collect();
        let reads: Vec<_> = repos
            .iter()
            .map(|(host, repo, _)| scope.spawn(|| read_asked(host, repo)))
            .collect();
        (
            logins
                .into_iter()
                .map(|(host, handle)| (host, handle.join().ok()))
                .collect::<BTreeMap<_, _>>(),
            reads
                .into_iter()
                .map(|handle| handle.join().ok())
                .collect::<Vec<_>>(),
        )
    });
    let mut asked = Asked::default();
    for ((host, login), field) in &wanted {
        match logins.get(host).cloned().flatten() {
            Some(Err(unread)) if silent(&unread) => {
                asked.notes.insert(host.clone(), json!(SILENT));
            }
            Some(Err(_)) | None => {
                asked.errors.insert(
                    field.clone(),
                    json!(format!(
                        "gh is not logged in to {host}: gh auth login --hostname {host}"
                    )),
                );
            }
            Some(Ok(found)) if found != *login => {
                asked.errors.insert(
                    field.clone(),
                    json!(format!("gh is logged in as {found}, not {login}")),
                );
            }
            Some(Ok(_)) => {}
        }
    }
    for (index, read) in reads.into_iter().enumerate() {
        match read {
            Some(Some(unread)) if silent(&unread) => {
                asked
                    .notes
                    .insert(format!("repos.{index}"), json!(UNCHECKED));
                asked.notes.insert(repos[index].0.clone(), json!(SILENT));
            }
            Some(Some(unread)) => {
                asked
                    .errors
                    .entry(format!("repos.{index}"))
                    .or_insert(json!(format!("not readable with gh: {}", unread.why)));
            }
            _ => {}
        }
    }
    asked
}

#[cfg(test)]
mod tests {
    use prw_core::github::Unread;
    use prw_core::process::{Failed, STOPPED};

    use super::silent;

    fn unread(failed: &Failed, why: &str) -> Unread {
        Unread {
            why: why.into(),
            reach: failed.reach(),
        }
    }

    #[test]
    fn a_call_killed_at_its_limit_got_no_answer_and_one_stopped_with_its_check_was_never_asked() {
        assert!(silent(&unread(
            &Failed::TimedOut,
            "gh did not answer in time"
        )));
        let stopped = format!("gh {STOPPED}");
        assert!(!silent(&unread(&Failed::Said(stopped.clone()), &stopped)));
    }
}
