//! The GraphQL query of one batch: up to `BATCH` PRs of a repo, each under its own alias `pr<number>`.
pub const BATCH: usize = 10;

/// One PR's part: what the picture needs, no more (a connection under each review makes a query cost far more).
fn part(number: u64) -> String {
    format!(
        "pr{number}: pullRequest(number: {number}) {{ number title headRefName baseRefName headRefOid isDraft merged \
         closed mergeable mergeStateStatus additions deletions \
         author {{ login ... on User {{ name }} }} \
         reviewRequests(first: 20) {{ nodes {{ requestedReviewer {{ ... on User {{ login }} ... on Team {{ slug }} }} }} }} \
         reviews(last: 100) {{ nodes {{ author {{ login }} state commit {{ oid }} }} }} \
         reviewThreads(first: 100) {{ nodes {{ id isResolved isOutdated path line comments(first: 1) {{ nodes {{ \
         author {{ login ... on User {{ name }} }} body url createdAt }} }} }} }} \
         commits(last: 1) {{ nodes {{ commit {{ statusCheckRollup {{ contexts(first: 100) {{ nodes {{ __typename \
         ... on CheckRun {{ name detailsUrl completedAt status conclusion isRequired(pullRequestNumber: {number}) }} \
         ... on StatusContext {{ context targetUrl createdAt state isRequired(pullRequestNumber: {number}) }} }} }} }} }} }} }} }} }} "
    )
}

pub fn batch(numbers: &[u64]) -> String {
    let parts: String = numbers.iter().map(|number| part(*number)).collect();
    format!("query($owner: String!, $name: String!) {{ repository(owner: $owner, name: $name) {{ {parts}}} }}")
}

/// The REST call that lists a repo's open PRs, their numbers one per line.
pub fn open_numbers(repo: &str) -> Vec<String> {
    [
        "api",
        &format!("repos/{repo}/pulls?state=open&per_page=100"),
        "--paginate",
        "--jq",
        ".[].number",
    ]
    .map(String::from)
    .to_vec()
}

/// `gh api graphql` for one batch of `repo` (`owner/name`).
pub fn graphql(repo: &str, numbers: &[u64]) -> Vec<String> {
    let (owner, name) = repo.split_once('/').unwrap_or((repo, ""));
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
