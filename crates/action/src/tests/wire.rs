use super::*;

fn args(raw: &[&str]) -> Args {
    let raw: Vec<String> = raw.iter().copied().map(String::from).collect();
    Args::parse(&raw).expect("the flags")
}

#[test]
fn a_state_dir_flag_with_no_folder_after_it_is_refused_by_name() {
    let raw = ["read".to_string(), "--state-dir".to_string()];
    let refused = Args::parse(&raw)
        .err()
        .expect("a bare --state-dir is refused");
    assert_eq!(refused, usage("--state-dir needs a folder"));
}

#[test]
fn every_valued_flag_with_no_argument_is_refused() {
    for flag in VALUED {
        let raw = ["read".to_string(), flag.to_string()];
        let refused = Args::parse(&raw)
            .err()
            .unwrap_or_else(|| panic!("{flag} with no argument was accepted"));
        let expected = if flag == "--state-dir" {
            usage("--state-dir needs a folder")
        } else {
            usage(format!("{flag} needs a value"))
        };
        assert_eq!(refused, expected, "flag {flag}");
    }
}

#[test]
fn trailing_note_flag_is_still_allowed_on_question() {
    let parsed = args(&[
        "question",
        "PRJ-1",
        "--for",
        "dev",
        "--file",
        "note.json",
        "--note",
    ]);
    assert!(parsed.has("--note"));
    assert_eq!(parsed.flag("--note"), None);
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

#[test]
fn finish_to_keeps_json_valid_and_redacts_multiline_and_escaped_fields() {
    let github = concat!("ghp_", "abcdefghijklmnopqrstuvwx");
    let payload = json(serde_json::json!({
        "output": "FOO=1\nAPI_KEY=supersecret123\nBAR=2",
        "spaced": "password: hunter2\nnext=ok",
        "line": "password: \"hunter2\"",
        "has_token": true,
        "token": serde_json::Value::Null,
        "api_token": github,
        "Authorization": "Bearer tokValue1234567890"
    }));

    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = Args::finish_to(Ok(payload), &mut out, &mut err);
    assert_eq!(code, ExitCode::SUCCESS);
    assert_eq!(err, b"");

    let stdout = String::from_utf8(out).unwrap();
    assert!(stdout.ends_with('\n'), "{stdout:?}");
    for secret in ["supersecret123", "hunter2", github, "tokValue1234567890"] {
        assert!(!stdout.contains(secret), "stdout leaked {secret}: {stdout}");
    }

    let parsed: Value = serde_json::from_str(&stdout)
        .unwrap_or_else(|why| panic!("corrupted json ({why}): {stdout}"));
    assert_eq!(parsed["version"], VERSION);
    assert_eq!(parsed["output"], "FOO=1\nAPI_KEY=<secret>\nBAR=2");
    assert_eq!(parsed["spaced"], "password: <secret>\nnext=ok");
    assert_eq!(parsed["line"], "password: \"<secret>\"");
    assert_eq!(parsed["has_token"], true);
    assert!(parsed["token"].is_null());
    assert_eq!(parsed["api_token"], "<secret>");
    assert_eq!(parsed["Authorization"], "Bearer <secret>");
}

#[test]
fn finish_to_returns_exit_one_when_stdout_write_fails() {
    struct FailingWriter(std::io::ErrorKind);
    impl std::io::Write for FailingWriter {
        fn write(&mut self, _buf: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::new(self.0, "write failed"))
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    let mut out = FailingWriter(std::io::ErrorKind::Other);
    let mut err = Vec::new();
    let code = Args::finish_to(Ok("hello\n".into()), &mut out, &mut err);
    assert_eq!(code, ExitCode::from(1));
    assert!(
        String::from_utf8(err).unwrap().contains("write failed"),
        "non-pipe stdout failure is reported on stderr"
    );

    let mut pipe = FailingWriter(std::io::ErrorKind::BrokenPipe);
    let mut pipe_err = Vec::new();
    let pipe_code = Args::finish_to(Ok("hello\n".into()), &mut pipe, &mut pipe_err);
    assert_eq!(pipe_code, ExitCode::from(1));
    assert_eq!(pipe_err, Vec::<u8>::new());
}
