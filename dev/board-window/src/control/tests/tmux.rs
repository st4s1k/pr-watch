use super::*;

#[test]
fn a_named_dev_home_goes_into_the_new_session() {
    assert_eq!(
        RealTmux::start_args("a", "run", Some("/h".into())),
        [
            "new-session",
            "-d",
            "-s",
            "a",
            "-e",
            "PR_WATCH_DEV_HOME=/h",
            "run"
        ]
    );
    assert_eq!(
        RealTmux::start_args("a", "run", None),
        ["new-session", "-d", "-s", "a", "run"]
    );
}
