use crate::answer::AUTHOR;
use crate::conversation::Conversation;

pub const BATCH: usize = 10;

fn part(number: u64) -> String {
    let conversation = Conversation::fields();
    format!(
        "pr{number}: pullRequest(number: {number}) {{ number title body createdAt updatedAt headRefName baseRefName headRefOid isDraft merged mergedAt mergeCommit {{ oid }} \
         mergedBy {{ login }} isCrossRepository headRef {{ name }} closed mergeable mergeStateStatus additions deletions \
         {AUTHOR} \
         reviewRequests(first: 20) {{ totalCount nodes {{ requestedReviewer {{ __typename ... on User {{ login }} ... on Team {{ slug }} }} }} }} \
         {conversation} \
         reviewThreads(first: 100) {{ totalCount nodes {{ id isResolved isOutdated path line resolvedBy {{ login }} comments(first: 1) {{ totalCount nodes {{ \
         {AUTHOR} body url createdAt databaseId pullRequestReview {{ id }} }} }} \
         last: comments(last: 3) {{ totalCount nodes {{ databaseId {AUTHOR} body url createdAt }} }} }} }} \
         commits(last: 1) {{ totalCount nodes {{ commit {{ statusCheckRollup {{ contexts(first: 100) {{ totalCount nodes {{ __typename \
         ... on CheckRun {{ name detailsUrl startedAt completedAt status conclusion isRequired(pullRequestNumber: {number}) }} \
         ... on StatusContext {{ context targetUrl description createdAt state isRequired(pullRequestNumber: {number}) }} }} }} }} }} }} }} }} "
    )
}

pub fn batch(numbers: &[u64]) -> String {
    let parts: String = numbers.iter().map(|number| part(*number)).collect();
    format!("query($owner: String!, $name: String!) {{ repository(owner: $owner, name: $name) {{ defaultBranchRef {{ name }} {parts}}} }}")
}

pub(super) struct Query<'a> {
    repo: &'a str,
}

impl<'a> Query<'a> {
    pub fn of(repo: &'a str) -> Query<'a> {
        Query { repo }
    }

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
