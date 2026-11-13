use super::opens_page;

fn rest(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

#[test]
fn a_read_with_web_opens_a_page_also_bundled_with_its_other_switch() {
    assert!(opens_page("pr view", &rest(&["7", "--web"])));
    assert!(opens_page("pr view", &rest(&["-w", "7"])));
    assert!(opens_page("pr view", &rest(&["7", "-cw"])));
    assert!(opens_page("run view", &rest(&["5", "-vw"])));
    assert!(!opens_page("pr view", &rest(&["7", "--json", "title"])));
}

#[test]
fn a_workflow_filter_of_the_run_list_is_not_a_page() {
    assert!(!opens_page("run list", &rest(&["-w", "ci"])));
    assert!(!opens_page("pr merge", &rest(&["7", "--web"])));
}
