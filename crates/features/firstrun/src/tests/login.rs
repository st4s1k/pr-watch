use std::io::{self, Read, Write};
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
#[cfg(unix)]
use std::path::PathBuf;
#[cfg(unix)]
use std::process::{Command, Stdio};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use mockall::predicate::eq;
use prw_core::programs::{MockPrograms, SpawnedPty};
use serde_json::Value;

use super::CliLogin;
use super::Target;

#[cfg(unix)]
fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("firstrun-login-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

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

#[test]
#[allow(clippy::disallowed_methods)]
fn agy_pty_recipe_reads_url_and_sends_code() {
    struct FakePtyReader {
        rx: mpsc::Receiver<Vec<u8>>,
        pending: Vec<u8>,
    }

    impl Read for FakePtyReader {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.pending.is_empty() {
                match self.rx.recv() {
                    Ok(bytes) => self.pending = bytes,
                    Err(_) => return Ok(0),
                }
            }
            let take = buf.len().min(self.pending.len());
            buf[..take].copy_from_slice(&self.pending[..take]);
            self.pending.drain(..take);
            Ok(take)
        }
    }

    struct FakePtyWriter {
        tx: mpsc::Sender<Vec<u8>>,
    }

    impl Write for FakePtyWriter {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            let _ = self.tx.send(buf.to_vec());
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    let (out_tx, out_rx) = mpsc::channel::<Vec<u8>>();
    let (in_tx, in_rx) = mpsc::channel::<Vec<u8>>();
    let (close_tx, close_rx) = mpsc::sync_channel::<()>(1);
    let exited = Arc::new(Mutex::new(None::<bool>));

    let prompt = b"Open this URL to sign in:\r\nhttps://accounts.google.com/o/oauth2/v2/auth?client_id=test-agy\r\nPaste verification code: ";
    out_tx.send(prompt.to_vec()).unwrap();

    let out_driver = out_tx.clone();
    let exited_driver = Arc::clone(&exited);
    std::thread::spawn(move || {
        let mut typed = Vec::new();
        while let Ok(chunk) = in_rx.recv() {
            typed.extend_from_slice(&chunk);
            if typed.contains(&b'\r') {
                let text = String::from_utf8_lossy(&typed);
                let ok = text.trim_end_matches(['\r', '\n']) == "agy-code-456";
                let msg = if ok {
                    b"Signed in\r\n".to_vec()
                } else {
                    b"Bad code\r\n".to_vec()
                };
                let _ = out_driver.send(msg);
                *exited_driver.lock().unwrap() = Some(ok);
                break;
            }
        }
        let _ = close_rx.recv();
        drop(out_driver);
    });

    let target = Target::parse("agy").expect("agy target");
    let mut programs = MockPrograms::new();
    programs
        .expect_find()
        .with(eq("agy"))
        .returning(|_| Some(std::path::PathBuf::from("agy")));
    let exited_try = Arc::clone(&exited);
    let exited_wait = Arc::clone(&exited);
    programs
        .expect_spawn_pty()
        .withf(|program, args, cols, rows| {
            program == "agy" && args == ["acp", "--login"] && *cols == 120 && *rows == 24
        })
        .times(1)
        .return_once(move |_, _, _, _| {
            let reader = Box::new(FakePtyReader {
                rx: out_rx,
                pending: Vec::new(),
            });
            let writer = Box::new(FakePtyWriter { tx: in_tx });
            let killer: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
            let try_exited = Arc::clone(&exited_try);
            let wait_exited = Arc::clone(&exited_wait);
            let try_wait = Box::new(move || Ok(*try_exited.lock().unwrap()));
            let wait = Box::new(move || {
                let deadline = Instant::now() + Duration::from_secs(5);
                loop {
                    if let Some(ok) = *wait_exited.lock().unwrap() {
                        return Ok(ok);
                    }
                    if Instant::now() >= deadline {
                        return Ok(false);
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
            });
            let close = Box::new(move || {
                drop(out_tx);
                let _ = close_tx.send(());
            });
            Ok(SpawnedPty::new(
                reader, writer, killer, try_wait, wait, close,
            ))
        });

    let login = CliLogin::start(&programs, target).expect("agy login starts");
    wait_for(&login, "agy prompt", |state| {
        state["link"] == "https://accounts.google.com/o/oauth2/v2/auth?client_id=test-agy"
            && state["asksCode"] == true
    });

    login.send_code("agy-code-456").expect("code sent");
    let state = wait_for(&login, "agy exit", |state| state["done"] == true);
    assert_eq!(state["ok"], true, "{state}");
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
