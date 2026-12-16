use prw_types::PrNumber;

const AUTHOR: &str = "author { login __typename ... on User { name } }";

pub(super) struct PrQuery<'a> {
    numbers: &'a [PrNumber],
}

impl<'a> PrQuery<'a> {
    pub fn of(numbers: &'a [PrNumber]) -> PrQuery<'a> {
        PrQuery { numbers }
    }

    pub fn talk_fields() -> String {
        format!(
            "comments(last: 100) {{ totalCount nodes {{ id url createdAt body isMinimized authorAssociation {AUTHOR} }} }} \
             reviews(last: 100) {{ totalCount nodes {{ id url state body submittedAt createdAt authorAssociation {AUTHOR} commit {{ oid }} }} }} "
        )
    }

    pub fn text(&self) -> String {
        let parts: String = self
            .numbers
            .iter()
            .map(|number| Self::part(*number))
            .collect();
        format!("query($owner: String!, $name: String!) {{ repository(owner: $owner, name: $name) {{ defaultBranchRef {{ name target {{ oid }} }} {parts}}} }}")
    }

    fn part(number: PrNumber) -> String {
        let conversation = Self::talk_fields();
        format!(
            "pr{number}: pullRequest(number: {number}) {{ number title body createdAt updatedAt headRefName baseRefName headRefOid isDraft merged mergedAt mergeCommit {{ oid }} \
             mergedBy {{ login }} isCrossRepository headRef {{ name }} closed mergeable mergeStateStatus additions deletions \
             {AUTHOR} \
             reviewRequests(first: 20) {{ totalCount nodes {{ requestedReviewer {{ __typename ... on User {{ login }} ... on Team {{ slug }} }} }} }} \
             timelineItems(itemTypes: [REVIEW_REQUESTED_EVENT, REVIEW_REQUEST_REMOVED_EVENT], last: 30) {{ nodes {{ __typename \
             ... on ReviewRequestedEvent {{ createdAt requestedReviewer {{ __typename ... on User {{ login }} ... on Team {{ slug }} }} }} \
             ... on ReviewRequestRemovedEvent {{ createdAt requestedReviewer {{ __typename ... on User {{ login }} ... on Team {{ slug }} }} }} }} }} \
             {conversation} \
             reviewThreads(first: 100) {{ totalCount nodes {{ id isResolved isOutdated path line resolvedBy {{ login }} comments(first: 1) {{ totalCount nodes {{ \
             {AUTHOR} authorAssociation body url createdAt databaseId pullRequestReview {{ id }} }} }} \
             last: comments(last: 3) {{ totalCount nodes {{ databaseId {AUTHOR} authorAssociation body url createdAt }} }} }} }} \
             commits(last: 1) {{ totalCount nodes {{ commit {{ statusCheckRollup {{ contexts(first: 100) {{ totalCount nodes {{ __typename \
             ... on CheckRun {{ name detailsUrl startedAt completedAt status conclusion isRequired(pullRequestNumber: {number}) }} \
             ... on StatusContext {{ context targetUrl description createdAt state isRequired(pullRequestNumber: {number}) }} }} }} }} }} }} }} }} "
        )
    }
}

#[cfg(test)]
#[path = "tests/prquery.rs"]
mod tests;
