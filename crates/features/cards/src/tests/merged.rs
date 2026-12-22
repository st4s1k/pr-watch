use prw_pr::latercommits::{LaterCommit, LaterCommits};
use prw_pr::picture::{BranchState, Picture};
use prw_pr::pr::Pr;

use super::*;
use crate::mergedrow::MergedRow;
use crate::onecard::card;

const NOW: i64 = 10_000;
const DAY: i64 = 86_400;

fn merged(number: u64, removed: bool) -> Card {
    let pic = Picture {
        mine: true,
        merged: true,
        ..Picture::default()
    };
    let mut made = card(Pr::Merged, "", pic);
    made.key = format!("orders#{number}");
    made.number = prw_types::PrNumber::new(number);
    made.ended = true;
    made.since = NOW - 60;
    made.merge.branch.gone = removed;
    made
}

#[test]
fn a_merged_pr_you_removed_is_left_out_and_the_other_stays() {
    let cards = [merged(167, true), merged(168, false)];
    let keys: Vec<&str> = shown(&cards, NOW, DAY)
        .iter()
        .map(|card| card.key.as_str())
        .collect();
    assert_eq!(keys, ["orders#168"]);
}

#[test]
fn delete_branch_names_the_two_commits_pushed_after_the_merge() {
    let later = |sha: &str, title: &str| LaterCommit {
        sha: sha.parse().unwrap(),
        title: title.into(),
    };
    let mut pushed = merged(167, false);
    pushed.pic.branch = "feature/167".into();
    pushed.pic.branch_state = BranchState {
        branch_there: true,
        branch_tip: "b2c3d4e".parse().ok(),
        later: LaterCommits {
            new_commits: vec![
                later("b2c3d4e", "Add a test"),
                later("a1b2c3d", "Fix the typo"),
            ],
            more_commits: false,
        },
        ..BranchState::default()
    };
    let list = list(&[pushed], NOW, DAY, |_| {
        Some(Place {
            url: String::new(),
            me: "me".into(),
            deploys: Value::Null,
        })
    });
    let row = MergedRow(&list["mine"][0]).row_typed(NOW);
    assert_eq!(
        row.merged_branch().tip,
        "b2c3d4e".parse().ok(),
        "the tip that the question names"
    );
    let delete = row.delete.expect("a branch to delete");
    let ask = delete.ask.expect("a question first");
    assert_eq!(
        (delete.label.as_str(), ask.lines),
        (
            "Delete branch \u{b7} 2 new commits",
            vec![
                "Deletes the remote branch of orders #167 only: your local branch and the PR stay."
                    .to_string(),
                "Pushed to it after the merge, deleted with it:".to_string(),
                "b2c3d4e Add a test".to_string(),
                "a1b2c3d Fix the typo".to_string(),
            ]
        )
    );
}
