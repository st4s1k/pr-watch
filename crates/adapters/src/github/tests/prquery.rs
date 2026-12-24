use super::PrQuery;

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
    let n = prw_types::PrNumber::new;
    for numbers in [&[n(1)][..], &[n(1), n(2), n(3)][..]] {
        let query = PrQuery::of(numbers).text();
        let depths = depths(&query);
        assert_eq!(depths.last(), Some(&0), "unbalanced: {query}");
        assert!(depths.iter().all(|d| *d >= 0), "closed too early: {query}");
    }
}

#[test]
fn each_alias_sits_inside_the_repository_braces() {
    let n = prw_types::PrNumber::new;
    let query = PrQuery::of(&[n(1), n(2), n(3)]).text();
    for number in [1, 2, 3] {
        let at = query.find(&format!("pr{number}:")).unwrap();
        assert_eq!(depths(&query[..at]).last(), Some(&2), "pr{number} depth");
    }
}

#[test]
fn the_document_asks_main_s_runs_by_the_ref_in_one_closed_alias() {
    let n = prw_types::PrNumber::new;
    let query = PrQuery::document(&[n(1)], &[]);
    let at = query
        .find("mainRuns: ref(qualifiedName: \"refs/heads/main\")")
        .unwrap();
    assert_eq!(depths(&query[..at]).last(), Some(&2), "{query}");
    assert_eq!(depths(&query).last(), Some(&0), "{query}");
    assert!(!query.contains("event"), "{query}");
}

#[test]
fn a_page_of_runs_asks_the_commit_by_its_id_and_reads_from_a_cursor() {
    let oid: prw_types::commitsha::CommitSha =
        "bbbb111122223333444455556666777788889999".parse().unwrap();
    let query = PrQuery::runs_page(&oid);
    assert!(
        query.contains("object(oid: \"bbbb111122223333444455556666777788889999\")"),
        "{query}"
    );
    assert!(
        query.contains("contexts(first: 100, after: $after)"),
        "{query}"
    );
    assert_eq!(depths(&query).last(), Some(&0), "{query}");
}

fn arguments_ask(args: &str) -> Option<u64> {
    ["first: ", "last: "].iter().find_map(|word| {
        let at = args.find(word)?;
        let digits: String = args[at + word.len()..]
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        digits.parse().ok()
    })
}

fn points(query: &str) -> u64 {
    let mut requests: u64 = 1;
    let mut stack: Vec<u64> = vec![1];
    let mut args = String::new();
    let mut pending: Option<u64> = None;
    let mut in_args = false;
    for c in query.chars() {
        let here = *stack.last().expect("a level");
        match c {
            '(' => {
                in_args = true;
                args.clear();
            }
            ')' => {
                in_args = false;
                pending = arguments_ask(&args);
                if pending.is_some() {
                    requests += here;
                }
            }
            '{' => {
                stack.push(here * pending.take().unwrap_or(1));
            }
            '}' => {
                stack.pop();
            }
            other if in_args => args.push(other),
            _ => {}
        }
    }
    ((requests + 50) / 100).max(1)
}

fn numbers(count: u64) -> Vec<prw_types::PrNumber> {
    (1..=count).map(prw_types::PrNumber::new).collect()
}

#[test]
fn the_counter_gives_the_points_github_measured() {
    let ten = numbers(10);
    assert_eq!(points(&PrQuery::of(&ten).asking(100).text()), 21);
    assert_eq!(points(&PrQuery::of(&ten).asking(20).text()), 5);
    assert_eq!(points(&PrQuery::of(&ten).asking(10).text()), 3);
    let one = numbers(1);
    assert_eq!(points(&PrQuery::of(&one).asking(100).text()), 2);
    assert_eq!(points(&PrQuery::of(&one).asking(20).text()), 1);
}

#[test]
fn ten_prs_cost_at_most_six_points_in_a_batch_and_in_the_document() {
    let ten = numbers(10);
    assert!(points(&PrQuery::of(&ten).text()) <= 6);
    let keys: Vec<prw_types::ticketkey::TicketKey> = (1..=13)
        .map(|at| format!("PRJ-{at}").parse().unwrap())
        .collect();
    assert!(points(&PrQuery::document(&ten, &keys)) <= 6);
}

#[test]
fn a_batch_asks_twenty_threads_and_the_read_again_asks_a_hundred() {
    let one = numbers(1);
    assert!(PrQuery::of(&one)
        .text()
        .contains("reviewThreads(first: 20)"));
    assert!(PrQuery::of(&one)
        .asking(100)
        .text()
        .contains("reviewThreads(first: 100)"));
}

#[test]
fn probe_of_ten_prs_costs_one_point_and_threads_do_not_multiply() {
    let ten = numbers(10);
    let query = PrQuery::probe(&ten, &[prw_types::PrNumber::new(99)]);
    let depths = depths(&query);
    assert_eq!(depths.last(), Some(&0), "unbalanced: {query}");
    assert!(depths.iter().all(|d| *d >= 0), "closed too early: {query}");
    assert!(points(&query) <= 1, "points={}: {query}", points(&query));
    assert!(
        query.contains(
            "reviewThreads(first: 100) { totalCount nodes { id isResolved isOutdated comments { totalCount } } }"
        ),
        "{query}"
    );
    assert!(
        query.contains("m99: pullRequest(number: 99) { headRef { target { oid } } }"),
        "{query}"
    );
    assert!(points(&PrQuery::document(&ten, &[])) <= 6);
}

#[test]
fn probe_prs_asks_only_pr_fields_omits_repo_fields_and_costs_one_point() {
    let eight = numbers(8);
    let query = PrQuery::probe_prs(&eight);
    let depths = depths(&query);
    assert_eq!(depths.last(), Some(&0), "unbalanced: {query}");
    assert!(depths.iter().all(|d| *d >= 0), "closed too early: {query}");
    assert!(points(&query) <= 1, "points={}: {query}", points(&query));
    for n in 1..=8 {
        assert!(
            query.contains(&format!("pr{n}: pullRequest(number: {n})")),
            "{query}"
        );
    }
    assert!(
        query.contains(
            "reviewThreads(first: 100) { totalCount nodes { id isResolved isOutdated comments { totalCount } } }"
        ),
        "{query}"
    );
    assert!(
        query.contains("comments(last: 100) { totalCount nodes { id isMinimized } }"),
        "{query}"
    );
    for forbidden in [
        "defaultBranchRef",
        "pushedAt",
        "pullRequests",
        "mainRuns",
        "m1:",
    ] {
        assert!(
            !query.contains(forbidden),
            "unexpected {forbidden} in {query}"
        );
    }
}

#[test]
fn a_whole_pr_asks_the_six_newest_commits_of_its_branch() {
    let query = PrQuery::of(&numbers(1)).text();
    assert!(
        query.contains(
            "headRef { name target { oid ... on Commit { history(first: 6) { nodes { oid messageHeadline } } } } }"
        ),
        "{query}"
    );
}

#[test]
fn a_page_of_a_prs_checks_asks_its_head_by_number_and_reads_from_a_cursor() {
    let query = PrQuery::checks_page(prw_types::PrNumber::new(7));
    assert!(
        query.contains("pullRequest(number: 7) { commits(last: 1)"),
        "{query}"
    );
    assert!(query.contains("commit { oid statusCheckRollup"), "{query}");
    assert!(
        query.contains("contexts(first: 100, after: $after) { totalCount pageInfo"),
        "{query}"
    );
    assert!(
        query.contains("isRequired(pullRequestNumber: 7)"),
        "{query}"
    );
    assert_eq!(depths(&query).last(), Some(&0), "{query}");
}

#[test]
fn both_pages_of_a_threads_comments_ask_when_each_was_published() {
    let query = PrQuery::of(&numbers(1)).text();
    let (_, threads) = query.split_once("reviewThreads(").expect("the threads");
    let (first, last) = threads.split_once("last: comments(").expect("both pages");
    let (last, _) = last.split_once("commits(").expect("the checks after");
    for page in [first, last] {
        assert!(page.contains("createdAt publishedAt"), "{page}");
    }
}
