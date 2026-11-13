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
