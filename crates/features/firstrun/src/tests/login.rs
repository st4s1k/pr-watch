#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
#[cfg(unix)]
use std::path::PathBuf;
#[cfg(unix)]
use std::process::{Command, Stdio};
#[cfg(unix)]
use std::time::{Duration, Instant};

#[cfg(unix)]
use mockall::predicate::eq;
#[cfg(unix)]
use prw_core::programs::MockPrograms;
#[cfg(unix)]
use serde_json::Value;

#[cfg(unix)]
use super::CliLogin;
use super::Target;

#[cfg(unix)]
fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("firstrun-login-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[cfg(unix)]
#[allow(clippy::disallowed_methods)]
fn wait_for(login: &CliLogin, what: &str, ready: impl Fn(&Value) -> bool) -> Value {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let state = login.state();
        if ready(&state) {
            return state;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for {what}: {state}"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn target_parse_takes_claude_and_agy_and_no_gh() {
    assert_eq!(Target::parse("claude"), Some(Target::Claude));
    assert_eq!(Target::parse("agy"), Some(Target::Agy));
    assert_eq!(Target::parse("gh"), None);
    assert_eq!(Target::parse("gh:git.acme.test"), None);
    assert_eq!(Target::parse(""), None);
}

#[test]
fn decode_utf8_chunk_keeps_split_letters_whole() {
    let mut carry = Vec::new();
    let mut out = super::decode_utf8_chunk(&mut carry, &[0xC3]);
    out.push_str(&super::decode_utf8_chunk(&mut carry, &[0xA9]));
    out.push_str(super::flush_utf8_carry(&mut carry));
    assert_eq!(out, "é");

    let four = "😀".as_bytes();
    assert_eq!(four.len(), 4);

    let mut carry = Vec::new();
    let mut out = super::decode_utf8_chunk(&mut carry, &four[..1]);
    out.push_str(&super::decode_utf8_chunk(&mut carry, &four[1..]));
    out.push_str(super::flush_utf8_carry(&mut carry));
    assert_eq!(out, "😀");

    let mut carry = Vec::new();
    let mut out = super::decode_utf8_chunk(&mut carry, &four[..3]);
    out.push_str(&super::decode_utf8_chunk(&mut carry, &four[3..]));
    out.push_str(super::flush_utf8_carry(&mut carry));
    assert_eq!(out, "😀");

    let mut carry = Vec::new();
    let mut out = super::decode_utf8_chunk(&mut carry, &[0xFF, b'o', b'k']);
    out.push_str(super::flush_utf8_carry(&mut carry));
    assert_eq!(out, "\u{FFFD}ok");

    let mut carry = Vec::new();
    let mut out = super::decode_utf8_chunk(&mut carry, &[b'a', 0xC3]);
    out.push_str(super::flush_utf8_carry(&mut carry));
    assert_eq!(out, "a\u{FFFD}");

    let mut carry = Vec::new();
    let mut out = super::decode_utf8_chunk(&mut carry, b"hello world");
    out.push_str(super::flush_utf8_carry(&mut carry));
    assert_eq!(out, "hello world");
}

#[cfg(unix)]
#[allow(clippy::disallowed_methods)]
fn claude_programs(script: &std::path::Path) -> MockPrograms {
    let found = script.to_path_buf();
    let spawned = script.to_path_buf();
    let mut programs = MockPrograms::new();
    programs
        .expect_find()
        .with(eq("claude"))
        .returning(move |_| Some(found.clone()));
    programs
        .expect_spawn_piped()
        .withf(|program, args, _| program == "claude" && args == ["auth", "login"])
        .times(1)
        .returning(move |_, _, _| {
            Command::new(&spawned)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
        });
    programs
}

#[cfg(unix)]
#[test]
#[allow(clippy::disallowed_methods)]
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

    let programs = claude_programs(&script);

    let login = CliLogin::start(&programs, Target::Claude).expect("claude login starts");
    wait_for(&login, "prompt", |state| {
        state["link"] == "https://claude.ai/oauth/authorize?code=1" && state["asksCode"] == true
    });

    login.send_code("test-code-123").expect("code sent");
    let state = wait_for(&login, "exit", |state| state["done"] == true);
    assert_eq!(state["ok"], true, "{state}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
#[allow(clippy::disallowed_methods)]
fn agy_pty_recipe_reads_url_and_sends_code() {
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

    let target = Target::parse("agy").expect("agy target");
    let script_path = script.clone();
    let mut programs = MockPrograms::new();
    programs
        .expect_find()
        .with(eq("agy"))
        .returning(move |_| Some(script_path.clone()));

    let login = CliLogin::start(&programs, target).expect("agy login starts");
    wait_for(&login, "agy prompt", |state| {
        state["link"] == "https://accounts.google.com/o/oauth2/v2/auth?client_id=test-agy"
            && state["asksCode"] == true
    });

    login.send_code("agy-code-456").expect("code sent");
    let state = wait_for(&login, "agy exit", |state| state["done"] == true);
    assert_eq!(state["ok"], true, "{state}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
#[allow(clippy::disallowed_methods)]
fn a_claude_sign_in_is_done_when_claude_ends_even_if_a_helper_it_started_runs_on() {
    let dir = temp_dir("claude-helper");
    let script = dir.join("fake-claude");
    std::fs::write(
        &script,
        "#!/bin/sh\n\
         printf 'Login successful\\n'\n\
         sleep 20 &\n\
         exit 0\n",
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let programs = claude_programs(&script);

    let login = CliLogin::start(&programs, Target::Claude).expect("claude login starts");
    let began = Instant::now();
    let mut state = login.state();
    while state["done"] != true && began.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(20));
        state = login.state();
    }

    assert_eq!(
        (state["done"].clone(), state["ok"].clone()),
        (Value::Bool(true), Value::Bool(true)),
        "claude ended {:?} ago: {state}",
        began.elapsed()
    );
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

mod random_texts {
    use proptest::prelude::*;
    use prw_core::session::TermScreen;
    use testkit::Texts;

    use super::super::{
        extract_url, extract_url_from_screen, observe_fragment, observe_screen, strip_ansi, Inner,
        Target,
    };

    fn screens() -> BoxedStrategy<String> {
        let long = format!("Open https://login.test/oauth?code={}", "a".repeat(120));
        Texts::new()
            .pieces(&[
                "https://",
                "http://",
                "\u{1b}[31m",
                "\u{1b}]8;;x\u{7}",
                "\u{1b}\\",
                "Paste code here:",
                "Press Enter",
                "Choose",
                "\u{276f} ",
                "code >",
            ])
            .samples(&[
                "Visit https://login.test/a?b=1. then\nPaste code here: ",
                "\u{1b}[1mSelect\u{1b}[0m a method\n\u{276f} Subscription\n\u{2014} \u{e9}",
                long.as_str(),
            ])
            .strategy()
    }

    proptest! {
        #[test]
        fn a_terminal_text_is_read_for_a_link_and_a_question_without_stopping(text in screens()) {
            let _ = strip_ansi(&text);
            let _ = extract_url(&text);
            let lines: Vec<String> = text.split('\n').map(String::from).collect();
            let _ = extract_url_from_screen(&lines);
            let mut now = Inner::default();
            observe_screen(&lines, &mut now);
            for target in [Target::Claude, Target::Agy] {
                observe_fragment(&target, &text, &mut now);
            }
        }

        #[test]
        fn a_terminal_screen_takes_any_bytes_and_any_cursor(text in screens(), since in screens()) {
            let mut screen = TermScreen::new(40, 6);
            screen.process(text.as_bytes());
            let _ = screen.lines();
            let _ = screen.replay();
            let _ = screen.answer(Some(&since));
            screen.process(&text.as_bytes()[text.len() / 2..]);
            let _ = screen.answer(None);
        }
    }
}
