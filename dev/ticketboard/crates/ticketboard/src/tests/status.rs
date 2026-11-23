use super::*;
use crate::ci::{Ci, CiState};
use crate::facts::Review;

#[test]
fn a_pr_needing_you_most_ranks_first() {
    let ci = |state| Ci {
        state,
        text: String::new(),
        failed: vec!["build".into()],
        optional: 0,
    };
    let open = |ci: Option<&Ci>, rv: Review| PrStatus::of("OPEN", ci, &rv);
    let failed = ci(CiState::Failed);
    let running = ci(CiState::Running);
    let mut all = [
        PrStatus::of("MERGED", None, &Review::default()),
        open(
            None,
            Review {
                decision: "APPROVED".into(),
                ..Review::default()
            },
        ),
        open(None, Review::default()),
        open(Some(&running), Review::default()),
        open(
            None,
            Review {
                comments: 1,
                ..Review::default()
            },
        ),
        open(
            None,
            Review {
                changes: 1,
                ..Review::default()
            },
        ),
        open(Some(&failed), Review::default()),
    ];
    all.sort_by_key(PrStatus::rank);
    let words: Vec<String> = all.iter().map(PrStatus::word).collect();
    assert_eq!(
        words,
        [
            "CI failed",
            "changes asked",
            "1 comment",
            "CI running",
            "in review",
            "approved",
            "merged"
        ]
    );
}
