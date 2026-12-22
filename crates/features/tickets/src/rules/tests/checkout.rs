use super::*;

const LONG_AGO: i64 = 8 * 86_400;
const FORGOTTEN: Option<Goes> = Some(Goes::NothingKept { days: 7 });

fn goes(work: KeptWork, prs: KeptPrs, age: i64) -> Option<Goes> {
    CheckoutFacts {
        in_use: false,
        work,
        prs,
        age,
        keep_days: 7,
    }
    .goes_when_clean()
}

#[test]
fn ended_work_goes_at_any_age_once_it_has_prs_and_none_is_open() {
    for age in [0, LONG_AGO] {
        assert_eq!(
            goes(KeptWork::Ended, KeptPrs::Ended, age),
            Some(Goes::PrsEnded)
        );
        assert_eq!(goes(KeptWork::Ended, KeptPrs::Nothing, age), None);
        assert_eq!(goes(KeptWork::Ended, KeptPrs::Open, age), None);
    }
}

#[test]
fn a_checkout_with_no_kept_work_goes_only_when_older_than_the_kept_days() {
    for prs in [KeptPrs::Nothing, KeptPrs::Ended] {
        assert_eq!(goes(KeptWork::Nothing, prs, LONG_AGO), FORGOTTEN);
        assert_eq!(goes(KeptWork::Nothing, prs, 7 * 86_400 + 1), FORGOTTEN);
        assert_eq!(goes(KeptWork::Nothing, prs, 7 * 86_400), None);
        assert_eq!(goes(KeptWork::Nothing, prs, -5), None);
    }
    assert_eq!(goes(KeptWork::Nothing, KeptPrs::Open, LONG_AGO), None);
}

#[test]
fn work_that_goes_on_and_a_session_always_keep_the_checkout() {
    for prs in [KeptPrs::Nothing, KeptPrs::Open, KeptPrs::Ended] {
        assert_eq!(goes(KeptWork::AtWork, prs, LONG_AGO), None);
    }
    for work in [KeptWork::Nothing, KeptWork::Ended] {
        let used = CheckoutFacts {
            in_use: true,
            work,
            prs: KeptPrs::Ended,
            age: LONG_AGO,
            keep_days: 7,
        };
        assert_eq!(used.goes_when_clean(), None);
    }
}

#[test]
fn one_step_at_work_outweighs_one_that_ended_and_an_empty_one_counts_for_nothing() {
    assert_eq!(KeptWork::of_steps([]), KeptWork::Nothing);
    assert_eq!(KeptWork::of_steps([""]), KeptWork::Nothing);
    assert_eq!(KeptWork::of_steps(["", "done"]), KeptWork::Ended);
    for ended in [
        "finishing",
        "local",
        "moving_jira",
        "your_call",
        "over",
        "done",
    ] {
        assert_eq!(KeptWork::of_steps([ended]), KeptWork::Ended, "{ended}");
    }
    for at_work in ["build", "pr", "stopped", "not_yours", "a_newer_step"] {
        assert_eq!(KeptWork::of_steps([at_work]), KeptWork::AtWork, "{at_work}");
        assert_eq!(KeptWork::of_steps([at_work, "done"]), KeptWork::AtWork);
        assert_eq!(KeptWork::of_steps(["done", at_work]), KeptWork::AtWork);
    }
}

#[test]
fn one_open_pr_outweighs_the_ended_ones() {
    assert_eq!(KeptPrs::of_open([]), KeptPrs::Nothing);
    assert_eq!(KeptPrs::of_open([false, false]), KeptPrs::Ended);
    assert_eq!(KeptPrs::of_open([true, false]), KeptPrs::Open);
    assert_eq!(KeptPrs::of_open([false, true]), KeptPrs::Open);
}
