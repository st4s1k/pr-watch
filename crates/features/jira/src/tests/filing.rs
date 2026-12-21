use std::path::Path;

use super::*;

#[test]
fn a_tickets_folder_under_home_joins_onto_home() {
    let home = Path::new("/home/someone");
    let filing = Filing::at("~/tickets", Some(home));
    assert_eq!(filing.dir(), home.join("tickets"));
}

#[test]
fn with_no_home_the_tickets_folder_keeps_its_text_and_never_becomes_the_bare_rest() {
    let filing = Filing::at("~/tickets", None);
    assert_ne!(filing.dir(), Path::new("tickets"));
    assert_eq!(filing.dir(), Path::new("~/tickets"));
}
