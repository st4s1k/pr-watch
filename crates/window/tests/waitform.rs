// Waits for someone: Set waits for who and what.
use prw_window::myprs::Card;
use prw_window::waitform::WaitForm;

fn form() -> WaitForm {
    WaitForm::new(&Card {
        key: "api#221".into(),
        repo: "api".into(),
        number: 221,
        wait_ticket: "API-12".into(),
        ..Card::default()
    })
}

#[test]
fn set_waits_for_who_and_what() {
    let mut one = form();
    assert!(!one.filled());
    one.who = "Lena".into();
    assert!(!one.filled());
    one.what = "which markets count as void?".into();
    assert!(one.filled());
    one.who = "  ".into();
    assert!(!one.filled());
}
