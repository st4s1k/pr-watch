use prw_window::pending::Control;
use prw_window::said::{Press, Said};

fn auto_fix() -> Press {
    Press::Card(vec![(Control::AutoFix, "api#7".into())])
}

#[test]
fn a_press_that_works_says_nothing() {
    let mut said = Said::default();
    said.answer(Press::Check, Ok("Check 1 done".into()));
    assert_eq!(said.words(), None);
}

#[test]
fn a_refusal_stays_until_it_is_closed() {
    let mut said = Said::default();
    said.answer(Press::Check, Err("prw serve is not running".into()));
    assert_eq!(said.words(), Some("prw serve is not running"));
    said.close();
    assert_eq!(said.words(), None);
}

#[test]
fn a_refusal_goes_when_the_same_press_works_and_stays_when_another_works() {
    let mut said = Said::default();
    said.failed(auto_fix(), "This PR changed: reload".into());
    said.answer(Press::Check, Ok(String::new()));
    assert_eq!(
        said.words(),
        Some("This PR changed: reload"),
        "another press"
    );
    said.worked(&auto_fix());
    assert_eq!(said.words(), None, "the same press");
}

#[test]
fn a_newer_refusal_takes_the_place_of_the_older() {
    let mut said = Said::default();
    said.failed(Press::Rebase, "Not rebased: no answer".into());
    said.failed(Press::Merged, "The press ended without an answer".into());
    assert_eq!(said.words(), Some("The press ended without an answer"));
}

#[test]
fn checking_shows_until_the_check_answers() {
    let mut said = Said::default();
    said.wait(Press::Check, "Checking…");
    assert_eq!(said.waiting(), Some("Checking…"));
    said.answer(Press::Check, Ok("Check 1 done".into()));
    assert_eq!(said.waiting(), None);
}

#[test]
fn a_failed_check_ends_the_wait_and_another_press_does_not() {
    let mut said = Said::default();
    said.wait(Press::Check, "Checking…");
    said.worked(&Press::Merged);
    assert_eq!(said.waiting(), Some("Checking…"));
    said.answer(Press::Check, Err("prw serve is not running".into()));
    assert_eq!(said.waiting(), None);
    assert_eq!(said.words(), Some("prw serve is not running"));
}
