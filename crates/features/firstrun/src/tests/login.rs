use mockall::predicate::eq;
use prw_core::programs::MockPrograms;

use super::DeviceLogin;
use crate::Error;

#[test]
fn with_no_gh_no_sign_in_is_started() {
    let mut programs = MockPrograms::new();
    programs.expect_find().returning(|_| None);
    programs.expect_gh_login().times(0);

    let started = DeviceLogin::start(&programs, "github.com");

    assert!(matches!(started, Err(Error::NoGh)));
}

#[test]
fn the_sign_in_asks_gh_once_for_its_host() {
    let mut programs = MockPrograms::new();
    programs
        .expect_find()
        .returning(|name| Some(std::path::PathBuf::from(name)));
    programs
        .expect_gh_login()
        .with(eq("git.example.test"))
        .times(1)
        .returning(|_| Err(std::io::Error::other("no such file")));

    let started = DeviceLogin::start(&programs, "git.example.test");

    assert_eq!(
        started.err().map(|why| why.to_string()),
        Some("gh cannot run: no such file".to_string())
    );
}
