use super::*;

fn call(moves: bool) -> YourCall<'static> {
    YourCall {
        key: "acme-orders#171",
        job: "push-1",
        word: "push_refused",
        because: "[remote rejected] HEAD -> x (pre-receive hook declined)",
        moves,
    }
}

#[test]
fn a_refused_push_whose_read_finds_another_state_still_goes_to_your_call() {
    assert_eq!(call(false).target(Some(Pr::InReview)), Some(Pr::YourCall));
    assert_eq!(call(false).target(Some(Pr::Staged)), Some(Pr::YourCall));
}

#[test]
fn a_move_that_may_follow_the_read_goes_to_the_state_it_found() {
    assert_eq!(
        call(true).target(Some(Pr::BehindMain)),
        Some(Pr::BehindMain)
    );
}

#[test]
fn a_living_owner_keeps_the_pr_whatever_the_caller_allows() {
    assert_eq!(call(true).target(None), None);
    assert_eq!(call(false).target(None), None);
}

#[test]
fn a_move_to_another_state_keeps_the_callers_cause_before_what_the_read_found() {
    let why = call(true).moved_because("GitHub says Behind main");
    assert!(why.starts_with("[remote rejected] HEAD -> x"), "{why}");
    assert!(
        why.ends_with("read before Your call: GitHub says Behind main"),
        "{why}"
    );
}

#[test]
fn a_state_with_no_row_to_your_call_for_the_app_is_refused_and_one_with_a_row_is_not() {
    let mut reg = prw_core::table::Registry::default();
    prw_pr::pr::register(&mut reg);
    let table = reg.table(prw_pr::engine::PR).unwrap();
    for state in [Pr::InReview, Pr::Staged, Pr::Merging] {
        assert!(!YourCall::has_a_row(table, state.id()), "{}", state.id());
    }
    for state in [Pr::Fixing, Pr::BehindMain, Pr::CheckFailing] {
        assert!(YourCall::has_a_row(table, state.id()), "{}", state.id());
    }
}
