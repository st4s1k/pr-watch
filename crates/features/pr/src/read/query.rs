use crate::answer::AUTHOR;
use crate::conversation::Conversation;
use prw_types::PrNumber;

pub const BATCH: usize = 10;

pub(super) struct Query<'a> {
    numbers: &'a [PrNumber],
}

impl<'a> Query<'a> {
    pub fn of(numbers: &'a [PrNumber]) -> Query<'a> {
        Query { numbers }
    }

    pub fn text(&self) -> String {
        let parts: String = self
            .numbers
            .iter()
            .map(|number| Self::part(*number))
            .collect();
        format!("query($owner: String!, $name: String!) {{ repository(owner: $owner, name: $name) {{ defaultBranchRef {{ name }} {parts}}} }}")
    }

    fn part(number: PrNumber) -> String {
        let conversation = Conversation::fields();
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
             {AUTHOR} body url createdAt databaseId pullRequestReview {{ id }} }} }} \
             last: comments(last: 3) {{ totalCount nodes {{ databaseId {AUTHOR} body url createdAt }} }} }} }} \
             commits(last: 1) {{ totalCount nodes {{ commit {{ statusCheckRollup {{ contexts(first: 100) {{ totalCount nodes {{ __typename \
             ... on CheckRun {{ name detailsUrl startedAt completedAt status conclusion isRequired(pullRequestNumber: {number}) }} \
             ... on StatusContext {{ context targetUrl description createdAt state isRequired(pullRequestNumber: {number}) }} }} }} }} }} }} }} }} "
        )
    }
}

#[cfg(test)]
#[path = "tests/query.rs"]
mod tests;
