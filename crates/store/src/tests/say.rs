use prw_core::state::sound;

use super::Say;

#[test]
fn the_table_is_sound() {
    sound::<Say>().unwrap();
}

#[test]
fn a_reply_marker_is_taken_off_the_text_people_read() {
    let body = format!("{}\nDone.", Say::marker(7));

    assert_eq!(Say::unmarked(&body), "Done.");
    assert_eq!(
        Say::unmarked("<!-- other -->\nDone."),
        "<!-- other -->\nDone."
    );
}
