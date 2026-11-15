//! The GraphQL query of one batch: up to `BATCH` PRs of a repo, each under its own alias `pr<number>`.
use crate::conversation::Conversation;

pub const BATCH: usize = 10;

/// One PR's part: what the picture needs, no more (a connection under each review makes a query cost far more).
fn part(number: u64) -> String {
    let conversation = Conversation::fields();
    format!(
        "pr{number}: pullRequest(number: {number}) {{ number title body createdAt updatedAt headRefName baseRefName headRefOid isDraft merged mergedAt mergeCommit {{ oid }} \
         mergedBy {{ login }} isCrossRepository headRef {{ name }} closed mergeable mergeStateStatus additions deletions \
         author {{ login ... on User {{ name }} }} \
         reviewRequests(first: 20) {{ nodes {{ requestedReviewer {{ ... on User {{ login }} ... on Team {{ slug }} }} }} }} \
         {conversation} \
         reviewThreads(first: 100) {{ nodes {{ id isResolved isOutdated path line resolvedBy {{ login }} comments(first: 1) {{ nodes {{ \
         author {{ login ... on User {{ name }} }} body url createdAt databaseId }} }} \
         last: comments(last: 3) {{ nodes {{ databaseId author {{ login ... on User {{ name }} }} body url createdAt }} }} }} }} \
         commits(last: 1) {{ totalCount nodes {{ commit {{ statusCheckRollup {{ contexts(first: 100) {{ nodes {{ __typename \
         ... on CheckRun {{ name detailsUrl startedAt completedAt status conclusion isRequired(pullRequestNumber: {number}) }} \
         ... on StatusContext {{ context targetUrl description createdAt state isRequired(pullRequestNumber: {number}) }} }} }} }} }} }} }} }} "
    )
}

pub fn batch(numbers: &[u64]) -> String {
    let parts: String = numbers.iter().map(|number| part(*number)).collect();
    format!("query($owner: String!, $name: String!) {{ repository(owner: $owner, name: $name) {{ defaultBranchRef {{ name }} {parts}}} }}")
}

/// The calls of one repo (`owner/name`).
pub(super) struct Query<'a> {
    repo: &'a str,
}

impl<'a> Query<'a> {
    pub fn of(repo: &'a str) -> Query<'a> {
        Query { repo }
    }

    /// The REST call that lists a repo's open PRs, their numbers one per line.
    pub fn open_numbers(&self) -> Vec<String> {
        [
            "api",
            &format!("repos/{}/pulls?state=open&per_page=100", self.repo),
            "--paginate",
            "--jq",
            ".[].number",
        ]
        .map(String::from)
        .to_vec()
    }

    /// `gh api graphql` for one batch of the repo.
    pub fn graphql(&self, numbers: &[u64]) -> Vec<String> {
        let (owner, name) = self.repo.split_once('/').unwrap_or((self.repo, ""));
        vec![
            "api".into(),
            "graphql".into(),
            "-f".into(),
            format!("query={}", batch(numbers)),
            "-f".into(),
            format!("owner={owner}"),
            "-f".into(),
            format!("name={name}"),
        ]
    }
}

#[cfg(test)]
#[path = "tests/query.rs"]
mod tests;
