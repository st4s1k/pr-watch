use super::*;

fn pr(merged: bool) -> Pr {
    Pr {
        repo: "trading".into(),
        number: "214".into(),
        merged,
        closed: false,
    }
}

#[test]
fn a_done_ticket_has_no_stop_and_a_build_has() {
    assert!(!stoppable("done"), "Done has no Stop row");
    assert!(stoppable("build"));
}

#[test]
fn a_ticket_whose_prs_all_merged_is_over() {
    assert_eq!(merged_of(&[pr(true)], &[]), (1, true));
    assert_eq!(merged_of(&[pr(true), pr(false)], &[]), (1, false));
    assert_eq!(merged_of(&[], &[]), (0, false));
    assert_eq!(merged_of(&[pr(true)], &["API-2".to_string()]), (1, false));
}
