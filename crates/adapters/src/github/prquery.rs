use prw_core::githost::HeadRef;
use prw_types::commitsha::CommitSha;
use prw_types::ticketkey::TicketKey;
use prw_types::PrNumber;
use serde_json::{Map, Value};

const AUTHOR: &str = "author { login __typename ... on User { name } }";
const RUN_NODES: &str = "nodes { __typename ... on CheckRun { name detailsUrl startedAt completedAt status conclusion checkSuite { app { slug } workflowRun { workflow { name } } } } }";
const RUN_PAGE_INFO: &str = "pageInfo { hasNextPage endCursor }";
const PROBE_CONTEXTS: &str = "statusCheckRollup { state contexts(first: 100) { totalCount nodes { __typename ... on CheckRun { name status conclusion } ... on StatusContext { context state } } } }";
pub(super) const THREADS_FIRST: u64 = 20;
const THREADS_ALL: u64 = 100;
const OPEN_PAGE: &str = "query($owner: String!, $name: String!, $after: String) { repository(owner: $owner, name: $name) { pullRequests(states: [OPEN], first: 100, after: $after) { pageInfo { hasNextPage endCursor } nodes { number } } } }";

pub(super) struct PrQuery<'a> {
    numbers: &'a [PrNumber],
    threads: u64,
}

impl<'a> PrQuery<'a> {
    pub fn of(numbers: &'a [PrNumber]) -> PrQuery<'a> {
        PrQuery {
            numbers,
            threads: THREADS_FIRST,
        }
    }

    pub fn asking(self, threads: u64) -> PrQuery<'a> {
        PrQuery { threads, ..self }
    }

    pub fn reread(self) -> PrQuery<'a> {
        self.asking(THREADS_ALL)
    }

    pub fn open_numbers() -> &'static str {
        OPEN_PAGE
    }

    pub fn document(numbers: &[PrNumber], ticket_keys: &[TicketKey]) -> String {
        let mut declared = String::new();
        let mut branch_fields = String::new();
        for at in 0..ticket_keys.len() {
            let index = at.to_string();
            declared.push_str(", $k");
            declared.push_str(&index);
            declared.push_str(": String!");
            branch_fields.push('k');
            branch_fields.push_str(&index);
            branch_fields.push_str(": refs(refPrefix: \"refs/heads/\", query: $k");
            branch_fields.push_str(&index);
            branch_fields.push_str(", first: 100) { nodes { name } } ");
        }
        let parts: String = numbers
            .iter()
            .map(|number| Self::part(*number, THREADS_FIRST))
            .collect();
        format!(
            "query($owner: String!, $name: String!{declared}) {{ repository(owner: $owner, name: $name) {{ defaultBranchRef {{ name target {{ oid }} }} mainRuns: ref(qualifiedName: \"refs/heads/main\") {{ target {{ oid ... on Commit {{ statusCheckRollup {{ contexts(first: 100) {{ {RUN_PAGE_INFO} {RUN_NODES} }} }} }} }} }} pullRequests(states: [OPEN], first: 100) {{ pageInfo {{ hasNextPage endCursor }} nodes {{ number }} }} {parts}{branch_fields}}} }}"
        )
    }

    pub fn probe(numbers: &[PrNumber], merged: &[PrNumber]) -> String {
        let parts: String = numbers
            .iter()
            .map(|number| Self::probe_part(*number))
            .collect();
        let merged_parts: String = merged
            .iter()
            .map(|number| Self::merged_part(*number))
            .collect();
        format!(
            "query($owner: String!, $name: String!) {{ repository(owner: $owner, name: $name) {{ defaultBranchRef {{ name target {{ oid }} }} pushedAt pullRequests(states: [OPEN], first: 100) {{ pageInfo {{ hasNextPage endCursor }} nodes {{ number }} }} mainRuns: ref(qualifiedName: \"refs/heads/main\") {{ target {{ oid ... on Commit {{ {PROBE_CONTEXTS} }} }} }} {parts}{merged_parts}}} }}"
        )
    }

    pub fn probe_prs(numbers: &[PrNumber]) -> String {
        let parts: String = numbers
            .iter()
            .map(|number| Self::probe_part(*number))
            .collect();
        format!(
            "query($owner: String!, $name: String!) {{ repository(owner: $owner, name: $name) {{ {parts}}} }}"
        )
    }

    fn probe_part(number: PrNumber) -> String {
        format!(
            "pr{number}: pullRequest(number: {number}) {{ number updatedAt headRefOid baseRefName baseRefOid isDraft closed merged mergeable mergeStateStatus reviewDecision \
             reviewRequests {{ totalCount }} \
             timelineItems(itemTypes: [REVIEW_REQUESTED_EVENT, REVIEW_REQUEST_REMOVED_EVENT]) {{ totalCount }} \
             reviewThreads(first: 100) {{ totalCount nodes {{ id isResolved isOutdated comments {{ totalCount }} }} }} \
             comments(last: 100) {{ totalCount nodes {{ id isMinimized }} }} \
             reviews(last: 50) {{ totalCount nodes {{ id state }} }} \
             commits(last: 1) {{ nodes {{ commit {{ oid {PROBE_CONTEXTS} }} }} }} }} "
        )
    }

    fn merged_part(number: PrNumber) -> String {
        format!("m{number}: pullRequest(number: {number}) {{ headRef {{ target {{ oid }} }} }} ")
    }

    pub fn runs_page(oid: &CommitSha) -> String {
        format!(
            "query($owner: String!, $name: String!, $after: String) {{ repository(owner: $owner, name: $name) {{ object(oid: \"{oid}\") {{ ... on Commit {{ statusCheckRollup {{ contexts(first: 100, after: $after) {{ {RUN_PAGE_INFO} {RUN_NODES} }} }} }} }} }} }}"
        )
    }

    pub fn document_variables(ticket_keys: &[TicketKey]) -> Map<String, Value> {
        ticket_keys
            .iter()
            .enumerate()
            .map(|(at, key)| (format!("k{at}"), key.as_str().into()))
            .collect()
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
            .map(|number| Self::part(*number, self.threads))
            .collect();
        format!("query($owner: String!, $name: String!) {{ repository(owner: $owner, name: $name) {{ defaultBranchRef {{ name target {{ oid }} }} {parts}}} }}")
    }

    fn part(number: PrNumber, threads: u64) -> String {
        let branch = Self::branch_fields();
        let conversation = Self::talk_fields();
        let checks = Self::first_checks(number);
        format!(
            "pr{number}: pullRequest(number: {number}) {{ number title body createdAt updatedAt headRefName baseRefName headRefOid isDraft merged mergedAt mergeCommit {{ oid }} \
             mergedBy {{ login }} isCrossRepository {branch} closed mergeable mergeStateStatus reviewDecision additions deletions \
             {AUTHOR} \
             reviewRequests(first: 20) {{ totalCount nodes {{ requestedReviewer {{ __typename ... on User {{ login }} ... on Team {{ slug }} }} }} }} \
             timelineItems(itemTypes: [REVIEW_REQUESTED_EVENT, REVIEW_REQUEST_REMOVED_EVENT], last: 30) {{ nodes {{ __typename \
             ... on ReviewRequestedEvent {{ createdAt requestedReviewer {{ __typename ... on User {{ login }} ... on Team {{ slug }} }} }} \
             ... on ReviewRequestRemovedEvent {{ createdAt requestedReviewer {{ __typename ... on User {{ login }} ... on Team {{ slug }} }} }} }} }} \
             {conversation} \
             reviewThreads(first: {threads}) {{ totalCount nodes {{ id isResolved isOutdated path line resolvedBy {{ login }} comments(first: 1) {{ totalCount nodes {{ \
             {AUTHOR} authorAssociation body url createdAt publishedAt databaseId pullRequestReview {{ id }} }} }} \
             last: comments(last: 3) {{ totalCount nodes {{ databaseId {AUTHOR} authorAssociation body url createdAt publishedAt }} }} }} }} \
             {checks} }} "
        )
    }

    fn branch_fields() -> String {
        format!(
            "headRef {{ name target {{ oid ... on Commit {{ history(first: {}) {{ nodes {{ oid messageHeadline }} }} }} }} }}",
            HeadRef::HISTORY_ASKED
        )
    }

    pub fn checks_page(number: PrNumber) -> String {
        let checks = Self::head_checks(number, "first: 100, after: $after");
        format!(
            "query($owner: String!, $name: String!, $after: String) {{ repository(owner: $owner, name: $name) {{ pullRequest(number: {number}) {{ {checks} }} }} }}"
        )
    }

    pub fn first_checks(number: PrNumber) -> String {
        Self::head_checks(number, "first: 100")
    }

    fn head_checks(number: PrNumber, window: &str) -> String {
        format!(
            "commits(last: 1) {{ totalCount nodes {{ commit {{ oid statusCheckRollup {{ contexts({window}) {{ totalCount {RUN_PAGE_INFO} nodes {{ __typename \
             ... on CheckRun {{ name detailsUrl startedAt completedAt status conclusion isRequired(pullRequestNumber: {number}) }} \
             ... on StatusContext {{ context targetUrl description createdAt state isRequired(pullRequestNumber: {number}) }} }} }} }} }} }} }}"
        )
    }
}

#[cfg(test)]
#[path = "tests/prquery.rs"]
mod tests;
