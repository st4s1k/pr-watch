use super::*;

fn logs(rebase: &[&str], reviews: &[&str], merge: &[&str], push: &[&str]) -> Logs {
    let own = |lines: &[&str]| lines.iter().map(|line| line.to_string()).collect();
    [own(rebase), own(reviews), own(merge), own(push)]
}

#[test]
fn a_switch_that_did_nothing_says_so() {
    let said: Vec<String> = lines(&logs(&[], &[], &[], &[]), 0)
        .into_iter()
        .map(|(text, _)| text)
        .collect();
    assert_eq!(
        said,
        [
            "Auto-rebase: nothing to move",
            "Reviews: nothing new",
            "Auto-merge: nothing new",
            "Auto-push: nothing new"
        ]
    );
}

#[test]
fn each_switch_tells_what_it_pushed_started_merged_or_waits_for() {
    let said = lines(
        &logs(
            &[
                "orders#1: rebased",
                "orders#2: rebase lease lost",
                "orders#9: no comment after the push: x",
            ],
            &["api#3: the review session s1 started"],
            &[
                "orders#4: merged #4 · squash",
                "orders#5: not merged: blocked",
            ],
            &["orders#6: pushed", "orders#7: lease_lost"],
        ),
        2,
    );
    let at = |text: &str| {
        said.iter()
            .find(|(line, _)| line == text)
            .map(|(_, amber)| *amber)
    };
    assert_eq!(at("Auto-rebase: orders #1 pushed"), Some(false));
    assert_eq!(
        at("Auto-rebase: orders #2 skipped: rebase lease lost"),
        Some(true)
    );
    assert_eq!(at("Reviews: api #3 started · 2 in line"), Some(false));
    assert_eq!(at("Auto-merge: orders #4 merged · squash"), Some(false));
    assert_eq!(at("Auto-merge: orders #5 not merged: blocked"), Some(true));
    assert_eq!(at("Auto-push: orders #6 pushed"), Some(false));
    assert_eq!(
        at("Auto-push: orders #7 waits: the branch moved"),
        Some(true)
    );
    assert!(said.iter().all(|(text, _)| !text.contains("orders #9")));
}
