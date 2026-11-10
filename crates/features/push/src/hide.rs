//! Hiding PR Watch's own older notes on the maintainer's PRs as outdated. A note carries a hidden line that names its
//! kind (`<!-- pr-watch:rebase -->`, `progress` or `lock`; PR Watch's rebase note and the ticket sessions' notes). Of
//! each kind only the newest stays shown; when the PR merges, all of them go. A note with no marker is never hidden
//! (a fix note, a reply, anything a person wrote), except an old rebase note from before the marker, which is known by
//! the exact start of its words.
use std::time::Duration;

use prw_core::footer;
use prw_core::gh::{Failed, Gh};
use prw_core::settings::Repo;
use serde_json::Value;

const LIMIT: Duration = Duration::from_secs(60);
const KINDS: [&str; 3] = ["rebase", "progress", "lock"];
const MINIMIZE: &str = "mutation($id: ID!) { minimizeComment(input: {subjectId: $id, classifier: OUTDATED}) { minimizedComment { isMinimized } } }";
const COMMENTS: &str = "query($owner: String!, $name: String!, $number: Int!) { repository(owner: $owner, name: $name) { pullRequest(number: $number) { comments(last: 100) { nodes { id createdAt body isMinimized author { login } } } } } }";

/// Fold the comment or review with this node id away as outdated.
pub fn minimize(repo: &Repo, node: &str) -> Result<(), String> {
    call(
        repo,
        &[
            "api",
            "graphql",
            "-f",
            &format!("query={MINIMIZE}"),
            "-f",
            &format!("id={node}"),
        ],
    )
    .map(drop)
}

#[allow(clippy::disallowed_methods)] // stray until github-owner
fn call(repo: &Repo, args: &[&str]) -> Result<String, String> {
    let args: Vec<String> = args.iter().map(ToString::to_string).collect();
    Gh::find()?
        .call(&repo.host, &args, LIMIT)
        .map(|reply| reply.out)
        .map_err(|failed| match failed {
            Failed::TimedOut => "gh did not answer in time".into(),
            Failed::Said(why) => why,
        })
}

/// The kind of a note: the marker line it carries, or for a rebase note from before the marker, the start of its words.
fn kind(body: &str) -> Option<&'static str> {
    if let Some(found) = KINDS.iter().find(|kind| {
        let marker = format!("<!-- pr-watch:{kind} -->");
        body.lines().any(|line| line.trim() == marker)
    }) {
        return Some(found);
    }
    let merged = body
        .strip_prefix('#')
        .map(|rest| rest.trim_start_matches(|c: char| c.is_ascii_digit()))
        .is_some_and(|rest| rest.starts_with(" merged; rebased on "));
    (body.starts_with("Rebased on ") || body.starts_with("Rebased onto ") || merged)
        .then_some("rebase")
}

/// The node ids to fold away among a PR's comments (`comments` is GitHub's `nodes`, oldest first): the notes of `me`
/// that are still shown and are not the newest of their kind, or all of them when the PR `merged`.
pub fn outdated(comments: &[Value], me: &str, merged: bool) -> Vec<String> {
    let notes: Vec<(&Value, &str)> = comments
        .iter()
        .filter(|one| {
            one["author"]["login"]
                .as_str()
                .is_some_and(|login| login.eq_ignore_ascii_case(me))
        })
        .filter_map(|one| Some((one, kind(one["body"].as_str()?)?)))
        .collect();
    let newest = |of: &str| {
        notes
            .iter()
            .rev()
            .find(|(_, kind)| *kind == of)
            .map(|n| n.0)
    };
    notes
        .iter()
        .filter(|(one, of)| merged || !newest(of).is_some_and(|last| std::ptr::eq(last, *one)))
        .filter(|(one, _)| one["isMinimized"] != true)
        .filter_map(|(one, _)| one["id"].as_str().map(String::from))
        .collect()
}

/// The PR merged: fold away every note of PR Watch's kinds on it (one read of its comments).
pub fn after_merge(repo: &Repo, number: u64) -> Result<(), String> {
    let (owner, name) = repo.repo.split_once('/').unwrap_or_default();
    let out = call(
        repo,
        &[
            "api",
            "graphql",
            "-f",
            &format!("query={COMMENTS}"),
            "-f",
            &format!("owner={owner}"),
            "-f",
            &format!("name={name}"),
            "-F",
            &format!("number={number}"),
        ],
    )?;
    let data: Value =
        serde_json::from_str(&out).map_err(|why| format!("GitHub's comments: {why}"))?;
    let nodes = data["data"]["repository"]["pullRequest"]["comments"]["nodes"].as_array();
    for id in outdated(nodes.map_or(&[], Vec::as_slice), &repo.me, true) {
        minimize(repo, &id)?;
    }
    Ok(())
}

const REVIEWS: &str = "query($owner: String!, $name: String!, $number: Int!) { repository(owner: $owner, name: $name) { pullRequest(number: $number) { reviews(last: 100) { nodes { id databaseId state body isMinimized author { login } } } } } }";

/// The node ids of our reviews that a new pass folds away (`reviews` is GitHub's `nodes`): ours (`me`), with the AI
/// footer, dismissed or a change request, not the new lock (`lock`, its REST id) and not folded yet. The new lock is our
/// newest review, so every older change request is one GitHub no longer counts. Approvals, finding reviews and a
/// person's review stay.
pub fn old_reviews(reviews: &[Value], me: &str, lock: &str) -> Vec<String> {
    reviews
        .iter()
        .filter(|one| {
            one["author"]["login"]
                .as_str()
                .is_some_and(|login| login.eq_ignore_ascii_case(me))
                && ["DISMISSED", "CHANGES_REQUESTED"].contains(&one["state"].as_str().unwrap_or(""))
                && one["body"]
                    .as_str()
                    .is_some_and(|body| body.trim_end().ends_with(footer::SHORT))
                && !one["databaseId"]
                    .as_u64()
                    .is_some_and(|id| id.to_string() == lock)
                && one["isMinimized"] != true
        })
        .filter_map(|one| one["id"].as_str().map(String::from))
        .collect()
}

/// A pass started and its own lock (`lock`) is up: fold our earlier locks and change requests on the PR away. One read
/// of its reviews; a fold GitHub refuses is an Err for the caller to log, and the pass goes on.
pub fn fold_old_reviews(repo: &Repo, number: u64, lock: &str) -> Result<(), String> {
    let (owner, name) = repo.repo.split_once('/').unwrap_or_default();
    let out = call(
        repo,
        &[
            "api",
            "graphql",
            "-f",
            &format!("query={REVIEWS}"),
            "-f",
            &format!("owner={owner}"),
            "-f",
            &format!("name={name}"),
            "-F",
            &format!("number={number}"),
        ],
    )?;
    let data: Value =
        serde_json::from_str(&out).map_err(|why| format!("GitHub's reviews: {why}"))?;
    let nodes = data["data"]["repository"]["pullRequest"]["reviews"]["nodes"].as_array();
    for id in old_reviews(nodes.map_or(&[], Vec::as_slice), &repo.me, lock) {
        minimize(repo, &id)?;
    }
    Ok(())
}
