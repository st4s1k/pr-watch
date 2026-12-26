use super::*;

fn args(raw: &[&str]) -> Args {
    let raw: Vec<String> = raw.iter().copied().map(String::from).collect();
    Args::parse(&raw).expect("the flags")
}

#[test]
fn a_state_dir_flag_with_no_folder_after_it_is_refused_by_name() {
    let refused = args(&["read", "--state-dir"])
        .state_dir()
        .expect_err("a bare --state-dir is refused");
    assert_eq!(Failure::from(refused), usage("--state-dir needs a folder"));
}

#[test]
fn a_state_dir_flag_with_an_empty_folder_is_refused_by_name() {
    let refused = args(&["read", "--state-dir", ""])
        .state_dir()
        .expect_err("an empty --state-dir is refused");
    assert_eq!(Failure::from(refused), usage("--state-dir needs a folder"));
}

#[test]
fn a_state_dir_flag_with_a_folder_names_that_folder() {
    let folder = std::env::temp_dir().join("x");
    let found = args(&["read", "--state-dir", folder.to_str().expect("a name")])
        .state_dir()
        .expect("a folder");
    assert_eq!(found, StateDir::new(folder));
}

#[test]
fn no_state_dir_flag_finds_the_folder_as_before() {
    let found = args(&["read"]).state_dir().expect("the usual folder");
    assert_eq!(Ok(found), StateDir::find(None));
}

#[test]
fn finish_to_redacts_secrets_on_stdout_and_stderr() {
    let google = concat!("AIza", "SyAbCdEfGhIjKlMnOpQrStUvWxYz0123456");
    let github = concat!("ghp_", "abcdefghijklmnopqrstuvwx");
    let anthropic = concat!("sk-ant-", "api03-abcdefghijklmnopqrstuvwxyz");
    let atlassian = concat!("ATATT", "3xFfGF0aBcDeFgHiJkLmNoPqR==");
    let slack = concat!("xox", "b-abcdefghijkl");

    let mut out = Vec::new();
    let mut err = Vec::new();
    let payload = format!(
        "{{\"token\":\"{github}\",\"key\":\"{google}\"}} {anthropic} {atlassian} {slack} Authorization: Bearer tokValue1234567890 password=hunter2\n"
    );
    let code = Args::finish_to(Ok(payload), &mut out, &mut err);
    assert_eq!(code, ExitCode::SUCCESS);
    assert_eq!(err, b"");
    let stdout = String::from_utf8(out).unwrap();
    for secret in [
        google,
        github,
        anthropic,
        atlassian,
        slack,
        "tokValue1234567890",
        "hunter2",
    ] {
        assert!(!stdout.contains(secret), "stdout leaked {secret}: {stdout}");
    }
    assert!(stdout.contains("<secret>"), "{stdout}");

    let mut plain_out = Vec::new();
    let mut plain_err = Vec::new();
    let plain_code = Args::finish_to(
        Ok("all checks passed\n".into()),
        &mut plain_out,
        &mut plain_err,
    );
    assert_eq!(plain_code, ExitCode::SUCCESS);
    assert_eq!(String::from_utf8(plain_out).unwrap(), "all checks passed\n");
    assert_eq!(plain_err, b"");

    let mut err_out = Vec::new();
    let mut err_buf = Vec::new();
    let fail = usage(format!(
        "failed with {github} {google} {anthropic} {atlassian} {slack} password=hunter2"
    ));
    let fail_code = Args::finish_to(Err(fail), &mut err_out, &mut err_buf);
    assert_eq!(fail_code, ExitCode::from(2));
    assert_eq!(err_out, b"");
    let stderr = String::from_utf8(err_buf).unwrap();
    for secret in [google, github, anthropic, atlassian, slack, "hunter2"] {
        assert!(!stderr.contains(secret), "stderr leaked {secret}: {stderr}");
    }
    assert!(stderr.contains("<secret>"), "{stderr}");
}
