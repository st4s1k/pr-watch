use std::path::Path;

use crate::store;

use super::*;

const NOW: i64 = 1_800_000_000;

fn alice() -> GitLogin {
    "alice".parse().unwrap()
}

#[test]
fn a_kept_login_is_fresh_for_an_hour_and_its_name_stays_after() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    let notes = LoginNote::on(&conn);
    assert_eq!(notes.fresh("github.com", NOW), None);
    notes.keep("github.com", &alice(), NOW);
    assert_eq!(notes.fresh("github.com", NOW + 3599), Some((NOW, alice())));
    assert_eq!(notes.fresh("github.com", NOW + 3600), None);
    assert_eq!(notes.name("github.com"), Some(alice()));
    assert_eq!(notes.time("github.com"), Some(NOW));
}

#[test]
fn a_name_alone_has_no_time_and_is_never_fresh() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    let notes = LoginNote::on(&conn);
    notes.keep_name("github.com", &alice());
    assert_eq!(notes.name("github.com"), Some(alice()));
    assert_eq!(notes.fresh("github.com", NOW), None);
}
