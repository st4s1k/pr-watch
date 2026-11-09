//! The GraphQL query of one batch: up to `BATCH` PRs of a repo, each under its own alias `pr<number>`.
use prw_pr::conversation;

pub const BATCH: usize = 10;

/// One PR's part: what the picture needs, no more (a connection under each review makes a query cost far more).
fn part(number: u64) -> String {
    let conversation = conversation::fields();
    format!(
        "pr{number}: pullRequest(number: {number}) {{ number title body createdAt updatedAt headRefName baseRefName headRefOid isDraft merged \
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

#[cfg(test)]
mod tests {
    use super::batch;

    /// The depth after each `{`/`}`, ending at 0 when the braces balance.
    fn depths(query: &str) -> Vec<i32> {
        query
            .chars()
            .filter_map(|c| match c {
                '{' => Some(1),
                '}' => Some(-1),
                _ => None,
            })
            .scan(0, |depth, step| {
                *depth += step;
                Some(*depth)
            })
            .collect()
    }

    #[test]
    fn a_batch_closes_exactly_what_it_opens() {
        for numbers in [&[1][..], &[1, 2, 3][..]] {
            let query = batch(numbers);
            let depths = depths(&query);
            assert_eq!(depths.last(), Some(&0), "unbalanced: {query}");
            assert!(depths.iter().all(|d| *d >= 0), "closed too early: {query}");
        }
    }

    #[test]
    fn each_alias_sits_inside_the_repository_braces() {
        let query = batch(&[1, 2, 3]);
        for number in [1, 2, 3] {
            let at = query.find(&format!("pr{number}:")).unwrap();
            assert_eq!(depths(&query[..at]).last(), Some(&2), "pr{number} depth");
        }
    }
}
