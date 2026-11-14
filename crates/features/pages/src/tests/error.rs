use super::{Error, Handed};

#[test]
fn the_pages_errors_keep_their_words() {
    assert_eq!(Error::GhStopped.to_string(), "gh stopped");
    assert_eq!(
        Error::from(prw_core::wire::refused("kept")).to_string(),
        "kept"
    );
    assert_eq!(Error::NotFinished.to_string(), "the read did not finish");
    assert_eq!(Error::NotDone.to_string(), "It did not finish.");
    let handed: Handed = String::from("the tickets said no").into();
    assert_eq!(Error::from(handed).to_string(), "the tickets said no");
}
