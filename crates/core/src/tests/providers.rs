#![allow(unsafe_code)]
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::Arc;

use serde_json::json;

use crate::cli::agy::Agy;
use crate::cli::claude::Claude;
use crate::cli::loginstatus::LoginStatus;
use crate::cli::providers::{Providers, ServerProbe};
use crate::cli::standing::Standing;
use crate::cli::Cli;
use crate::config::Settings;
use crate::programs::MockPrograms;
use prw_types::clock;
use prw_types::statedir::StateDir;

const CLAUDE_IN: &str =
    r#"echo '{"loggedIn":true,"email":"lena@acme.test","subscriptionType":"pro"}'"#;
const CLAUDE_OUT: &str = "echo '{\n  \"loggedIn\": false,\n  \"authMethod\": \"none\"\n}'";
const AGY_IN: &str = "echo 'model-a  Model A'";
const AGY_NO_HOST: &str =
    "echo 'cannot fetch oauth token: dial tcp: lookup auth.example.test: no such host' >&2; exit 1";

struct TcpProbe;

impl ServerProbe for TcpProbe {
    fn answers(&self, url: &str) -> bool {
        let Some(addr) = url
            .strip_prefix("http://")
            .and_then(|s| s.split('/').next())
        else {
            return true;
        };
        let Ok(mut stream) = TcpStream::connect(addr) else {
            return false;
        };
        let _ = stream.write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n");
        let mut buf = [0u8; 16];
        let _ = stream.read(&mut buf);
        true
    }
}

struct Fakes {
    dir: PathBuf,
    state: StateDir,
}

impl Fakes {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("prw-providers-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("bin")).unwrap();
        std::fs::create_dir_all(dir.join("state")).unwrap();
        std::env::set_var("PATH", dir.join("bin"));
        std::env::set_var("PRW_PLACES", dir.join("bin"));
        let fakes = Fakes {
            state: StateDir::new(dir.join("state")),
            dir,
        };
        std::fs::write(fakes.state.config(), "{}").unwrap();
        clock::fix("2026-12-17T11:39:00Z");
        Providers::probe_through(Arc::new(TcpProbe));
        Providers::clear_cache();
        fakes
    }

    fn program(&self, name: &str, body: &str) {
        let path = self.dir.join("bin").join(name);
        let count = self.dir.join(format!("{name}.count"));
        prw_types::program_file(
            &path,
            &format!("#!/bin/sh\necho $$ >> '{}'\n{body}\n", count.display()),
        );
    }

    fn claude(&self, body: &str) {
        self.program("claude", body);
    }

    fn held_claude(&self, then: &str) -> PathBuf {
        let release = self.dir.join("release");
        self.claude(&format!(
            "while [ ! -e '{}' ] && [ -d '{}' ]; do sleep 0.05; done; {then}",
            release.display(),
            self.dir.display()
        ));
        release
    }

    fn agy(&self, body: &str) {
        self.program("agy", body);
    }

    fn runs(&self, name: &str) -> usize {
        std::fs::read_to_string(self.dir.join(format!("{name}.count")))
            .map_or(0, |text| text.lines().count())
    }

    fn pid(&self, name: &str) -> Option<i32> {
        std::fs::read_to_string(self.dir.join(format!("{name}.count")))
            .ok()?
            .lines()
            .next()?
            .trim()
            .parse()
            .ok()
    }

    fn settings(&self, raw: &serde_json::Value) {
        std::fs::write(self.state.config(), raw.to_string()).unwrap();
    }

    fn net(&self) -> Providers<'_> {
        Providers::new(&self.state)
    }

    fn later(seconds: i64) {
        clock::fix(&clock::stamp(clock::now() + seconds));
    }
}

impl Drop for Fakes {
    fn drop(&mut self) {
        Providers::clear_cache();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn a_look_without_an_answer_keeps_the_last_signed_in_state() {
    let fakes = Fakes::new("keeps");
    fakes.settings(&json!({"sessions": {"cli": "agy"}}));
    fakes.agy(AGY_IN);
    fakes.claude(CLAUDE_IN);
    assert_eq!(fakes.net().standing_for(Cli::Agy), Standing::In);

    fakes.agy(AGY_NO_HOST);
    Providers::look_again();
    let login = fakes.net().login_for(Cli::Agy);

    assert_eq!(login.standing(), Standing::In);
    assert_eq!(login.account(), Some("Signed in"));
    assert!(login.no_answer.is_some());
    assert_eq!(fakes.net().active_cli(), Cli::Agy);
    assert_eq!(fakes.net().used_clis(), vec![Cli::Agy]);
    assert_eq!(fakes.runs("claude"), 0);
}

#[test]
fn a_look_without_an_answer_and_nothing_known_leaves_the_settings_pick() {
    let fakes = Fakes::new("unknown");
    fakes.settings(&json!({"sessions": {"cli": "agy"}}));
    fakes.agy(AGY_NO_HOST);
    fakes.claude(CLAUDE_IN);

    assert_eq!(fakes.net().standing_for(Cli::Agy), Standing::Unknown);
    assert_eq!(fakes.net().active_cli(), Cli::Agy);
    assert_eq!(fakes.net().login_state_for(Cli::Agy), None);
    assert!(!fakes.net().both_signed_in());
}

#[test]
fn a_program_that_says_signed_out_hands_the_pick_to_the_other_one() {
    let fakes = Fakes::new("says-out");
    fakes.claude(CLAUDE_OUT);
    fakes.agy(AGY_IN);
    assert_eq!(fakes.net().active_cli(), Cli::Agy);

    Providers::clear_cache();
    fakes.settings(&json!({"sessions": {"cli": "agy"}}));
    fakes.agy("echo 'unauthenticated: sign in first' >&2; exit 1");
    fakes.claude(CLAUDE_IN);
    assert_eq!(fakes.net().standing_for(Cli::Agy), Standing::Out);
    assert_eq!(fakes.net().active_cli(), Cli::Claude);
}

#[test]
fn claudes_signed_out_answer_counts_with_exit_zero_and_with_exit_one() {
    let fakes = Fakes::new("out-exit");
    for body in [CLAUDE_OUT.to_string(), format!("{CLAUDE_OUT}; exit 1")] {
        Providers::clear_cache();
        fakes.claude(&body);
        let login = fakes.net().login_for(Cli::Claude);
        assert_eq!(login.standing(), Standing::Out, "{body}");
        assert!(login.no_answer.is_none());
    }
}

#[test]
fn a_signed_out_program_is_looked_at_again_after_60_seconds_and_at_once_on_check_again() {
    let fakes = Fakes::new("out-short");
    fakes.claude(CLAUDE_OUT);
    assert_eq!(fakes.net().standing_for(Cli::Claude), Standing::Out);

    fakes.claude(CLAUDE_IN);
    Fakes::later(30);
    assert_eq!(fakes.net().standing_for(Cli::Claude), Standing::Out);
    Fakes::later(31);
    assert_eq!(fakes.net().standing_for(Cli::Claude), Standing::In);

    Providers::clear_cache();
    fakes.claude(CLAUDE_OUT);
    assert_eq!(fakes.net().standing_for(Cli::Claude), Standing::Out);
    fakes.claude(CLAUDE_IN);
    Providers::look_again();
    assert_eq!(fakes.net().standing_for(Cli::Claude), Standing::In);
}

#[test]
fn a_signed_in_program_is_kept_600_seconds() {
    let fakes = Fakes::new("in-long");
    fakes.claude(CLAUDE_IN);
    fakes.net().standing_for(Cli::Claude);
    Fakes::later(599);
    fakes.net().standing_for(Cli::Claude);
    assert_eq!(fakes.runs("claude"), 1);
    Fakes::later(2);
    fakes.net().standing_for(Cli::Claude);
    assert_eq!(fakes.runs("claude"), 2);
}

#[test]
fn claudes_answers_that_say_nothing_are_no_answer() {
    for out in [
        "",
        "{\"loggedIn\": tr",
        "{}",
        "{\"loggedIn\": \"yes\"}",
        "ok",
    ] {
        assert!(
            matches!(Claude::login_answer(out), LoginStatus::NoAnswer(_)),
            "{out:?}"
        );
    }
}

#[test]
fn claude_with_nothing_on_stdout_and_exit_one_is_no_answer() {
    let fakes = Fakes::new("claude-empty");
    fakes.claude("exit 1");
    let login = fakes.net().login_for(Cli::Claude);
    assert_eq!(login.standing(), Standing::Unknown);
    assert!(login.no_answer.is_some());
}

#[test]
fn antigravity_errors_that_name_the_network_or_a_certificate_are_no_answer() {
    for why in [
        "cannot fetch oauth token: dial tcp: lookup auth.example.test: no such host",
        "x509: certificate signed by unknown authority",
        "connection reset by peer",
        "something broke",
    ] {
        assert!(
            matches!(Agy::login_error(why), LoginStatus::NoAnswer(_)),
            "{why}"
        );
    }
    for why in ["unauthenticated", "please sign in", "invalid credentials"] {
        assert!(
            matches!(Agy::login_error(why), LoginStatus::SignedOut(_)),
            "{why}"
        );
    }
}

#[test]
fn antigravity_with_an_empty_list_is_no_answer() {
    let fakes = Fakes::new("agy-empty");
    fakes.agy("exit 0");
    let login = fakes.net().login_for(Cli::Agy);
    assert_eq!(login.standing(), Standing::Unknown);
    assert!(login.no_answer.is_some());
}

#[test]
fn a_program_that_is_not_installed_is_signed_out() {
    let fakes = Fakes::new("missing");
    let login = fakes.net().login_for(Cli::Claude);
    assert_eq!(login.standing(), Standing::Out);
    assert_eq!(login.problem().as_deref(), Some("claude is not installed"));
}

#[test]
fn a_held_fake_ends_once_its_test_is_gone() {
    use std::panic::AssertUnwindSafe;
    use std::sync::atomic::{AtomicI32, Ordering};
    use std::time::{Duration, Instant};

    let pid = AtomicI32::new(0);
    let mut holder = None;
    let outcome = std::panic::catch_unwind(AssertUnwindSafe(|| {
        let fakes = Fakes::new("held-gone");
        fakes.held_claude(CLAUDE_IN);
        let state = fakes.state.clone();
        holder = Some(std::thread::spawn(move || {
            Providers::new(&state).standing_for(Cli::Claude)
        }));
        let child = loop {
            if let Some(id) = fakes.pid("claude") {
                break id;
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        pid.store(child, Ordering::SeqCst);
        panic!("simulated test failure");
    }));
    assert!(outcome.is_err());

    let child = pid.load(Ordering::SeqCst);
    assert!(child > 0);
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut gone = false;
    while Instant::now() < deadline {
        if unsafe { libc::kill(child, 0) } != 0 {
            gone = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    if !gone {
        unsafe {
            libc::kill(child, libc::SIGKILL);
        }
    }
    if let Some(handle) = holder {
        let _ = handle.join();
    }
    assert!(gone, "held fake claude {child} outlived its dropped test");
}

#[test]
fn a_caller_during_a_running_look_gets_the_last_state_at_once() {
    let fakes = Fakes::new("running");
    let release = fakes.held_claude(CLAUDE_IN);
    fakes.agy(AGY_IN);
    let state = fakes.state.clone();
    let holder = std::thread::spawn(move || Providers::new(&state).standing_for(Cli::Claude));
    while fakes.runs("claude") == 0 {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }

    assert_eq!(fakes.net().standing_for(Cli::Claude), Standing::Unknown);
    assert_eq!(fakes.net().standing_for(Cli::Agy), Standing::In);
    std::fs::write(&release, "").unwrap();
    assert_eq!(holder.join().unwrap(), Standing::In);
    assert_eq!(fakes.runs("claude"), 1);
    assert_eq!(fakes.net().standing_for(Cli::Claude), Standing::In);
    assert_eq!(fakes.runs("claude"), 1);
}

#[test]
fn gone_waits_for_a_running_look_instead_of_saying_reachable() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    let fakes = Fakes::new("gone-waits");
    let release = fakes.held_claude(CLAUDE_OUT);
    fakes.agy("echo 'unauthenticated' >&2; exit 1");
    std::env::set_var("PRW_CLAUDE_URL", "http://127.0.0.1:1/");

    let state = fakes.state.clone();
    let holder = std::thread::spawn(move || Providers::new(&state).standing_for(Cli::Claude));
    while fakes.runs("claude") == 0 {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }

    let state_gone = fakes.state.clone();
    let done = Arc::new(AtomicBool::new(false));
    let done_mark = Arc::clone(&done);
    let prober = std::thread::spawn(move || {
        let away = Providers::new(&state_gone).gone();
        done_mark.store(true, Ordering::SeqCst);
        away
    });
    std::thread::sleep(std::time::Duration::from_millis(80));
    assert!(!done.load(Ordering::SeqCst));

    std::fs::write(&release, "").unwrap();
    assert_eq!(holder.join().unwrap(), Standing::Out);
    assert!(prober.join().unwrap());
    assert_eq!(fakes.runs("claude"), 1);
}

#[test]
fn a_clear_during_a_look_drops_the_old_answer() {
    let fakes = Fakes::new("cleared");
    let release = fakes.held_claude(CLAUDE_IN);
    let state = fakes.state.clone();
    let holder = std::thread::spawn(move || Providers::new(&state).standing_for(Cli::Claude));
    while fakes.runs("claude") == 0 {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    Providers::clear_cache();
    fakes.claude(CLAUDE_OUT);
    std::fs::write(&release, "").unwrap();
    holder.join().unwrap();

    assert_eq!(fakes.net().standing_for(Cli::Claude), Standing::Out);
}

#[test]
fn five_callers_after_a_miss_make_one_look_and_the_next_check_makes_one_more() {
    let fakes = Fakes::new("misses");
    fakes.claude("exit 1");
    for _ in 0..5 {
        fakes.net().standing_for(Cli::Claude);
    }
    assert_eq!(fakes.runs("claude"), 1);
    let first = fakes.net().login_for(Cli::Claude).no_answer.unwrap().since;

    Fakes::later(300);
    Providers::look_again_at_misses();
    for _ in 0..5 {
        fakes.net().standing_for(Cli::Claude);
    }
    assert_eq!(fakes.runs("claude"), 2);
    assert_eq!(
        fakes.net().login_for(Cli::Claude).no_answer.unwrap().since,
        first
    );

    fakes.claude(CLAUDE_IN);
    Providers::look_again_at_misses();
    let login = fakes.net().login_for(Cli::Claude);
    assert_eq!(login.standing(), Standing::In);
    assert!(login.no_answer.is_none());
}

#[test]
fn a_miss_is_looked_at_again_after_600_seconds_without_a_check() {
    let fakes = Fakes::new("misses-long");
    fakes.claude("exit 1");
    fakes.net().standing_for(Cli::Claude);
    Fakes::later(599);
    fakes.net().standing_for(Cli::Claude);
    assert_eq!(fakes.runs("claude"), 1);
    Fakes::later(2);
    fakes.net().standing_for(Cli::Claude);
    assert_eq!(fakes.runs("claude"), 2);
}

#[test]
fn the_network_going_out_after_a_good_look_still_pauses_and_coming_back_keeps_the_account() {
    let fakes = Fakes::new("gone");
    fakes.claude(CLAUDE_IN);
    std::env::set_var("PRW_CLAUDE_URL", "http://127.0.0.1:1/");
    assert!(!fakes.net().gone());

    fakes.claude("exit 1");
    Providers::look_again();
    assert!(fakes.net().gone());
    assert_eq!(
        fakes.net().login_for(Cli::Claude).account(),
        Some("lena@acme.test · Pro plan")
    );
    assert!(fakes.net().gone());

    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    std::env::set_var(
        "PRW_CLAUDE_URL",
        format!("http://{}/", server.local_addr().unwrap()),
    );
    let answer = std::thread::spawn(move || {
        use std::io::{BufRead, Write};
        let (mut stream, _) = server.accept().unwrap();
        let mut request = std::io::BufReader::new(stream.try_clone().unwrap());
        let mut line = String::new();
        while request.read_line(&mut line).unwrap() > 2 {
            line.clear();
        }
        stream
            .write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 0\r\n\r\n")
            .unwrap();
    });
    fakes.claude(CLAUDE_IN);
    assert!(!fakes.net().gone());
    answer.join().unwrap();
    let login = fakes.net().login_for(Cli::Claude);
    assert_eq!(login.account(), Some("lena@acme.test · Pro plan"));
    assert!(login.no_answer.is_none());
}

#[test]
fn the_settings_pick_is_read_without_asking_a_program() {
    let fakes = Fakes::new("picked");
    let settings = Settings::from(json!({"sessions": {"cli": "agy"}}));
    assert_eq!(Cli::picked(&settings), Cli::Agy);
    assert_eq!(fakes.runs("agy"), 0);
}

#[test]
fn claude_is_found_where_the_sessions_find_it() {
    let fakes = Fakes::new("local");
    std::env::remove_var("PRW_PLACES");
    let home = fakes.dir.join("home");
    let place = home.join(".claude").join("local");
    std::fs::create_dir_all(&place).unwrap();
    let path = place.join("claude");
    prw_types::program_file(&path, &format!("#!/bin/sh\n{CLAUDE_IN}\n"));
    std::env::set_var("PATH", "/usr/bin:/bin");
    std::env::set_var("HOME", &home);

    assert_eq!(
        fakes.net().login_for(Cli::Claude).account(),
        Some("lena@acme.test · Pro plan")
    );
}

#[test]
fn antigravity_says_it_is_signed_out_on_a_later_line_of_its_error() {
    let fakes = Fakes::new("agy-later-line");
    fakes.agy(
        "echo 'Fetching available models...' >&2; echo 'Error: Please sign in to view available models.' >&2; exit 1",
    );
    let login = fakes.net().login_for(Cli::Agy);
    assert_eq!(login.standing(), Standing::Out);
    assert!(login.no_answer.is_none());

    Providers::clear_cache();
    fakes.agy(
        "echo 'Fetching available models...' >&2; echo 'Error: dial tcp: no such host' >&2; exit 1",
    );
    let login = fakes.net().login_for(Cli::Agy);
    assert_eq!(login.standing(), Standing::Unknown);
    assert_eq!(
        login.no_answer.map(|miss| miss.why).as_deref(),
        Some("Error: dial tcp: no such host")
    );
}

#[test]
fn a_book_given_programs_asks_them_and_starts_no_program() {
    let dir = std::env::temp_dir().join(format!("prw-providers-given-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let state = StateDir::new(dir.clone());
    std::fs::write(state.config(), "{}").unwrap();
    Providers::clear_cache();
    let mut programs = MockPrograms::new();
    programs
        .expect_sign_in()
        .withf(|cli, _| *cli == Cli::Claude)
        .times(1)
        .returning(|_, _| LoginStatus::SignedIn("lena@acme.test · Pro plan".into(), None));

    let first = Providers::with(&state, &programs).login_for(Cli::Claude);
    let second = Providers::with(&state, &programs).login_for(Cli::Claude);

    assert_eq!(first.account(), Some("lena@acme.test · Pro plan"));
    assert_eq!(second.account(), Some("lena@acme.test · Pro plan"));
    programs.checkpoint();
    Providers::clear_cache();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_rule_that_starts_reviews_wants_the_background_with_automatic_review_off() {
    let fakes = Fakes::new("rule-wants");
    let rule = |level: &str| json!([{"author": "lena", "review_level": level}]);
    for (rules, background, wanted) in [
        (rule("full"), true, true),
        (rule("full"), false, false),
        (rule("ask"), true, false),
    ] {
        let config =
            json!({"auto_review": {"on": false, "background": background}, "rules": rules});
        fakes.settings(&config);
        assert_eq!(fakes.net().background_wanted(), wanted, "{config}");
    }
}
