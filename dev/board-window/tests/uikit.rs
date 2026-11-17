// The UI kit button's press: `prw ui-kit` answering well says its words; a failure says prw's reason, so Notifications shows it.
use prw_dev::cmds::uikit::UiKit;

#[test]
fn a_good_run_says_its_words() {
    assert_eq!(UiKit::answer(Some(0), "opened\n", "").unwrap(), "opened");
}

#[test]
fn a_failed_run_says_prws_reason() {
    let why = "prw serve is not running: open the PR Watch app, or run prw serve";
    let e = UiKit::answer(Some(1), "", &format!("{why}\n")).unwrap_err();
    assert_eq!(e.to_string(), why);
}

#[test]
fn a_failed_run_with_no_words_says_its_exit() {
    let e = UiKit::answer(Some(3), "", "").unwrap_err();
    assert_eq!(e.to_string(), "prw ui-kit exit 3");
}
