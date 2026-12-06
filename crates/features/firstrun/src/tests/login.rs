use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use mockall::predicate::eq;
use prw_core::programs::MockPrograms;

use super::{CliLogin, Target};
use crate::Error;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("firstrun-login-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn with_no_gh_no_sign_in_is_started() {
    let mut programs = MockPrograms::new();
    programs.expect_find().returning(|_| None);
    programs.expect_spawn_piped().times(0);

    let started = CliLogin::start(&programs, Target::Gh("github.com".into()));

    assert!(matches!(started, Err(Error::NoGh)));
}

#[test]
fn the_sign_in_asks_gh_once_for_its_host() {
    let mut programs = MockPrograms::new();
    programs
        .expect_find()
        .returning(|name| Some(PathBuf::from(name)));
    programs
        .expect_spawn_piped()
        .withf(|program, args, env| {
            program == "gh"
                && args.contains(&"git.example.test".to_string())
                && env
                    .iter()
                    .any(|(k, v)| k == "GH_HOST" && v == "git.example.test")
        })
        .times(1)
        .returning(|_, _, _| Err(std::io::Error::other("no such file")));

    let started = CliLogin::start(&programs, Target::Gh("git.example.test".into()));

    assert_eq!(
        started.err().map(|why| why.to_string()),
        Some("gh cannot run: no such file".to_string())
    );
}

#[test]
fn target_parse_handles_gh_and_claude() {
    assert_eq!(
        Target::parse("gh", "github.com"),
        Some(Target::Gh("github.com".into()))
    );
    assert_eq!(
        Target::parse("gh:git.acme.test", "github.com"),
        Some(Target::Gh("git.acme.test".into()))
    );
    assert_eq!(Target::parse("claude", "github.com"), Some(Target::Claude));
    assert_eq!(Target::parse("", "github.com"), None);
}

#[test]
fn claude_recipe_reads_link_and_sends_pasted_code() {
    let dir = temp_dir("claude-code");
    let script = dir.join("fake-claude");
    std::fs::write(
        &script,
        "#!/bin/sh\n\
         printf 'Opening browser: https://claude.ai/oauth/authorize?code=1\\n'\n\
         printf 'Paste code here if prompted > '\n\
         IFS= read -r code\n\
         if [ \"$code\" = \"test-code-123\" ]; then\n\
           printf 'Login successful\\n'\n\
           exit 0\n\
         fi\n\
         printf 'Invalid code\\n' >&2\n\
         exit 1\n",
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();

    let script_path = script.clone();
    let mut programs = MockPrograms::new();
    programs
        .expect_find()
        .with(eq("claude"))
        .returning(move |_| Some(script_path.clone()));
    let spawn_path = script.clone();
    programs
        .expect_spawn_piped()
        .withf(|program, args, _| program == "claude" && args == ["auth", "login"])
        .times(1)
        .returning(move |_, _, _| {
            Command::new(&spawn_path)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
        });

    let login = CliLogin::start(&programs, Target::Claude).expect("claude login starts");
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let state = login.state();
        if state["link"] == "https://claude.ai/oauth/authorize?code=1" && state["asksCode"] == true
        {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for prompt: {state}"
        );
        std::thread::sleep(Duration::from_millis(20));
    }

    login.send_code("test-code-123").expect("code sent");
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let state = login.state();
        if state["done"] == true {
            assert_eq!(state["ok"], true, "{state}");
            break;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for exit: {state}"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn agy_pty_recipe_reads_url_and_sends_code() {
    use std::os::unix::fs::PermissionsExt;
    use std::time::{Duration, Instant};

    let dir = temp_dir("agy-pty");
    let script = dir.join("agy");
    std::fs::write(
        &script,
        "#!/bin/sh\n\
         if [ \"$1\" != \"acp\" ] || [ \"$2\" != \"--login\" ]; then\n\
           printf 'unexpected args: %s %s\\n' \"$1\" \"$2\"\n\
           exit 2\n\
         fi\n\
         printf 'Open this URL to sign in:\\r\\n'\n\
         printf 'https://accounts.google.com/o/oauth2/v2/auth?client_id=test-agy\\r\\n'\n\
         printf 'Paste verification code: '\n\
         IFS= read -r code\n\
         if [ \"$code\" = \"agy-code-456\" ]; then\n\
           printf 'Signed in\\r\\n'\n\
           exit 0\n\
         fi\n\
         printf 'Bad code\\r\\n'\n\
         exit 1\n",
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();

    let target = Target::parse("agy", "github.com").expect("agy target");
    let script_path = script.clone();
    let mut programs = MockPrograms::new();
    programs
        .expect_find()
        .with(eq("agy"))
        .returning(move |_| Some(script_path.clone()));

    let login = CliLogin::start(&programs, target).expect("agy login starts");
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let state = login.state();
        if state["link"] == "https://accounts.google.com/o/oauth2/v2/auth?client_id=test-agy"
            && state["asksCode"] == true
        {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for agy prompt: {state}"
        );
        std::thread::sleep(Duration::from_millis(20));
    }

    login.send_code("agy-code-456").expect("code sent");
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let state = login.state();
        if state["done"] == true {
            assert_eq!(state["ok"], true, "{state}");
            break;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for agy exit: {state}"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn oauth_url_and_exit_code_do_not_trigger_code_prompt() {
    let lines = vec![
        "Open this URL:".to_string(),
        "https://accounts.google.com/o/oauth2/v2/auth?response_type=code&code_challenge=xyz"
            .to_string(),
        "Choose sign-in method:".to_string(),
        "❯ Google account".to_string(),
        "Press Enter to continue".to_string(),
    ];
    let mut now = super::Inner::default();
    super::observe_screen(&lines, &mut now);
    assert_eq!(
        now.link.as_deref(),
        Some("https://accounts.google.com/o/oauth2/v2/auth?response_type=code&code_challenge=xyz")
    );
    assert!(!now.asks_code);
    assert!(now.asks_enter);

    for benign in [
        "Exit code: 1",
        "Status code: 401",
        "https://claude.ai/oauth/authorize?response_type=code",
    ] {
        assert!(!super::is_code_prompt(benign), "{benign}");
    }

    for prompt in [
        "Paste code here if prompted > ",
        "Paste verification code: ",
        "Enter authorization code:",
        "Code: ",
    ] {
        assert!(super::is_code_prompt(prompt), "{prompt}");
    }
}
