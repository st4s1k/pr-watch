//! What Save asks GitHub: each repo readable with gh on its host, and gh logged in as the right login on each host (a
//! wrong login would post reviews and comments under another name).
use std::collections::BTreeMap;
use std::time::Duration;

use prw_core::gh::{Failed, Gh};
use serde_json::{json, Map, Value};

const LIMIT: Duration = Duration::from_secs(20);

#[allow(clippy::disallowed_methods)] // stray until github-owner
fn call(host: &str, args: &[&str]) -> Result<String, String> {
    let args: Vec<String> = args.iter().map(ToString::to_string).collect();
    Gh::find()?
        .call(host, &args, LIMIT)
        .map(|reply| reply.out)
        .map_err(|failed| match failed {
            Failed::TimedOut => "gh did not answer in time".into(),
            Failed::Said(text) => text.chars().take(160).collect(),
        })
}

/// The account gh posts as on `host`.
pub fn login_of(host: &str) -> Result<String, String> {
    call(host, &["api", "user", "--jq", ".login"]).map(|out| out.trim().to_string())
}

/// None when gh can read owner/repo on host, else the error.
pub fn readable(host: &str, repo: &str) -> Option<String> {
    call(
        host,
        &["api", &format!("repos/{repo}"), "--jq", "{n: .full_name}"],
    )
    .err()
}

/// Errors of a clean config: `{field: text}`.
pub fn checks(clean: &Value) -> Map<String, Value> {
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
            .map(|host| (host.to_string(), scope.spawn(|| login_of(host))))
            .collect();
        let reads: Vec<_> = repos
            .iter()
            .map(|(host, repo, _)| scope.spawn(|| readable(host, repo)))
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
    let mut errors = Map::new();
    for ((host, login), field) in &wanted {
        match logins.get(host).cloned().flatten() {
            Some(Err(_)) | None => {
                errors.insert(
                    field.clone(),
                    json!(format!(
                        "gh is not logged in to {host}: gh auth login --hostname {host}"
                    )),
                );
            }
            Some(Ok(found)) if found != *login => {
                errors.insert(
                    field.clone(),
                    json!(format!("gh is logged in as {found}, not {login}")),
                );
            }
            Some(Ok(_)) => {}
        }
    }
    for (index, read) in reads.into_iter().enumerate() {
        if let Some(Some(why)) = read {
            errors
                .entry(format!("repos.{index}"))
                .or_insert(json!(format!("not readable with gh: {why}")));
        }
    }
    errors
}
