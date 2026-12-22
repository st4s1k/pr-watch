use prw_dev::testsjob::world::{scan_said, STARTED};

#[test]
fn scan_said_skips_the_started_note_and_keeps_the_error() {
    let err = "sonar-rescan: npx: No such file or directory (os error 2)";
    let with_note = format!("{STARTED}\n{err}");
    assert_eq!(scan_said(&with_note).as_deref(), Some(err));
    assert_eq!(scan_said(err).as_deref(), Some(err));
}
