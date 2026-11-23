//! Sessions in prw, part 1 end to end: `prw host` starts a session in a host of its own, `prw attach` opens it in a
//! terminal (the test's own, a pty with a vt100 screen), `prw send`, `prw screen` and `prw sessions` reach it. The
//! program in the session is the testkit's fake tty.
use std::io::{Read, Write};
use std::num::NonZeroU16;
use std::path::Path;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use serde_json::Value;
use testkit::Sandbox;

const PRW: &str = env!("CARGO_BIN_EXE_prw");

/// A terminal for the test: runs a program in a pty and keeps what it draws in a vt100 screen.
struct Term {
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    screen: Arc<Mutex<vt100::Parser>>,
    child: Box<dyn Child + Send + Sync>,
}

impl Term {
    fn open(s: &Sandbox, args: &[&str]) -> Term {
        let pair = native_pty_system()
            .openpty(PtySize {
                rows: 24,
                cols: 80,
                pixel_width: 0,
                pixel_height: 0,
            })
            .expect("a pty");
        let from = s.command(Path::new(PRW));
        let mut command = CommandBuilder::new(PRW);
        command.args(args);
        if let Some(dir) = from.get_current_dir() {
            command.cwd(dir);
        }
        for (key, value) in from.get_envs() {
            match value {
                Some(value) => command.env(key, value),
                None => command.env_remove(key),
            }
        }
        let child = pair.slave.spawn_command(command).expect("prw attach runs");
        let screen = Arc::new(Mutex::new(vt100::Parser::new(nz(24), nz(80), 0)));
        let mut reader = pair.master.try_clone_reader().expect("a reader");
        let drawn = screen.clone();
        std::thread::spawn(move || {
            let mut chunk = [0u8; 4096];
            while let Ok(n) = reader.read(&mut chunk) {
                if n == 0 {
                    break;
                }
                drawn.lock().unwrap().process(&chunk[..n]);
            }
        });
        Term {
            writer: pair.master.take_writer().expect("a writer"),
            master: pair.master,
            screen,
            child,
        }
    }

    fn type_in(&mut self, text: &str) {
        self.writer.write_all(text.as_bytes()).expect("typing");
        self.writer.flush().expect("typing");
    }

    fn resize(&self, cols: u16, rows: u16) {
        self.master
            .resize(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .expect("a resize");
        self.screen.lock().unwrap().set_size(nz(rows), nz(cols));
    }

    fn text(&self) -> String {
        self.screen.lock().unwrap().screen().contents()
    }

    fn sees(&self, word: &str) -> bool {
        wait(|| self.text().contains(word))
    }

    /// Closing the window: the pty goes away with the program in it.
    fn close(mut self) {
        let _ = self.child.kill();
    }
}

fn nz(n: u16) -> NonZeroU16 {
    NonZeroU16::new(n).expect("not zero")
}

fn wait(mut done: impl FnMut() -> bool) -> bool {
    let ends = Instant::now() + Duration::from_secs(60);
    while Instant::now() < ends {
        if done() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

fn sessions(s: &Sandbox) -> Value {
    s.prw(&["sessions", "--json"]).json()
}

fn attached(s: &Sandbox, id: &str) -> Option<bool> {
    sessions(s)["sessions"]
        .as_array()?
        .iter()
        .find(|session| session["id"] == id)?["attached"]
        .as_bool()
}

/// Ends the session's program when a failing test leaves it behind.
struct Cleanup<'a>(&'a Sandbox);

impl Drop for Cleanup<'_> {
    fn drop(&mut self) {
        self.0.prw(&["send", "t1", "quit"]);
    }
}

#[test]
fn a_session_runs_in_a_host_and_opens_in_a_terminal() {
    let s = Sandbox::new(PRW);
    let log = s.home().join("tty.log");
    let tty = s.fake("fake-tty");
    let started = s.prw_with(
        &[("FAKE_TTY_LOG", log.to_str().unwrap())],
        "",
        &[
            "host",
            "t1",
            "--job",
            "fix",
            "--ticket",
            "PRJ-1",
            "--pr",
            "121",
            "--",
            tty.to_str().unwrap(),
        ],
    );
    assert_eq!(started.code, 0, "{}", started.err);
    let _cleanup = Cleanup(&s);

    // The host outlives the prw that started it and is listed with what it was started for.
    let listed = sessions(&s);
    assert_eq!(listed["version"], 1);
    let session = &listed["sessions"][0];
    assert_eq!(session["id"], "t1");
    assert_eq!(session["job"], "fix");
    assert_eq!(session["ticket"], "PRJ-1");
    assert_eq!(session["pr"], "121");
    assert_eq!(session["attached"], false);
    assert!(session["since"].as_str().unwrap().ends_with('Z'));

    // Its socket opens for your user only, and the process list names it.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let folder = s.state().join("sessions");
        let mode = std::fs::metadata(&folder).unwrap().permissions().mode();
        assert_eq!(mode & 0o077, 0, "the sessions folder is yours only");
        let pid = session["pid"].as_u64().unwrap().to_string();
        let name = Command::new("ps")
            .args(["-o", "comm=", "-p", &pid])
            .output()
            .unwrap();
        assert!(
            // Linux cuts the name to 15 letters.
            String::from_utf8_lossy(&name.stdout).contains("pr-watch-sessio"),
            "the process is named PR Watch Session"
        );
    }

    // Attaching shows the screen at once, and typing reaches the program.
    let mut term = Term::open(&s, &["attach", "t1"]);
    assert!(term.sees("ready"), "the screen at attach: {}", term.text());
    assert_eq!(attached(&s, "t1"), Some(true));
    term.type_in("hello\r");
    assert!(term.sees("got: hello"), "typed in: {}", term.text());

    // A resize of the window reaches the program.
    term.resize(100, 30);
    // Under load the resize can reach the program after a first ask, so ask again until it answers the new size.
    let resized = wait(|| {
        term.type_in("size\r");
        std::thread::sleep(Duration::from_millis(300));
        term.text().contains("size 100x30")
    });
    assert!(resized, "resized: {}", term.text());

    // Closing the window detaches; the program goes on.
    term.close();
    assert!(wait(|| attached(&s, "t1") == Some(false)), "detached");

    // A message is typed in once and the screen shows it.
    let sent = s.prw(&["send", "t1", "from prw"]);
    assert_eq!(sent.code, 0, "{}", sent.err);
    let seen = wait(|| s.prw(&["screen", "t1"]).out.contains("got: from prw"));
    assert!(seen, "{}", s.prw(&["screen", "t1"]).out);
    let lines = std::fs::read_to_string(&log).unwrap();
    assert_eq!(lines.matches("from prw").count(), 1, "sent once: {lines}");

    // The screen as lines, and attaching again shows what happened while nobody watched.
    let screen = s.prw(&["screen", "t1", "--json"]).json();
    assert_eq!(screen["version"], 1);
    let all: Vec<&str> = screen["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(all.contains(&"ready"), "{all:?}");
    let mut again = Term::open(&s, &["attach", "t1"]);
    assert!(again.sees("got: from prw"), "{}", again.text());

    // The program ends: the attach ends and the session is gone from the list.
    again.type_in("quit\r");
    assert!(wait(|| attached(&s, "t1").is_none()), "the session ended");
    assert!(sessions(&s)["sessions"].as_array().unwrap().is_empty());
}

mod sessions_end_and_flow {
    //! Part 2 of "Sessions and the self-check in Rust", end to end with the clock set by `PRW_NOW`: a fix session no
    //! record knows ends once its ticket is closed, its PR is merged and it is an hour old; a key that stays in a state
    //! past its limit is a Health problem (`late`); an old state folder is named in Errors until it is gone.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::jiraworld::issue;
    use common::ticketworld::{check, github, jira_of, sub, world, T0};
    use common::{wait, PRW};
    use serde_json::{json, Value};
    use testkit::Sandbox;

    fn session_name() -> &'static str {
        session_id(Kind::Fix, "PRJ-2", "orders", "121")
    }

    fn stray(w: &common::World, now: &str) {
        *w.now.borrow_mut() = now.into();
        let args = [
            "host",
            session_name(),
            "--job",
            "fix",
            "--ticket",
            "PRJ-2",
            "--pr",
            "121",
            "--",
            "claude",
        ];
        assert_eq!(w.run(&[], "", &args).code, 0);
    }

    /// The story and its subtask PRJ-2 in `status`, both yours.
    fn family(status: (&str, &str)) -> [Value; 2] {
        [
            issue(
                "PRJ-1",
                "The story",
                "Story",
                ("In Progress", "indeterminate"),
                Some("active"),
            ),
            sub("PRJ-2", status, "PRJ-1"),
        ]
    }

    fn running(w: &common::World) -> bool {
        w.s.prw(&["sessions", "--json"]).json()["sessions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|one| one["id"] == session_name())
    }

    #[test]
    fn a_fix_session_no_record_knows_ends_when_its_work_is_over_and_it_is_an_hour_old() {
        let jira = jira_of(&family(("Done", "done")));
        let w = world(&jira);
        github(&w, &[(121, "PRJ-2", "open")]);
        stray(&w, T0);
        check(&w, T0);
        github(&w, &[(121, "PRJ-2", "merged")]);
        // Ticket closed and PR merged, but only half an hour old: it stays.
        check(&w, "2026-11-02T09:30:00Z");
        assert!(running(&w), "a young session stays");
        // An hour old: ended, and the check says so.
        let report = check(&w, "2026-11-02T10:05:00Z");
        assert!(
            report.to_string().contains("the session on PRJ-2 ended"),
            "{report}"
        );
        assert!(wait(|| !running(&w)), "ended");
    }

    #[test]
    fn a_fix_session_whose_ticket_is_still_open_is_left_alone() {
        let jira = jira_of(&family(("In Progress", "indeterminate")));
        let w = world(&jira);
        github(&w, &[(121, "PRJ-2", "open")]);
        stray(&w, T0);
        check(&w, T0);
        github(&w, &[(121, "PRJ-2", "merged")]);
        check(&w, "2026-11-02T12:00:00Z");
        assert!(running(&w));
    }

    fn health(s: &Sandbox, now: &str) -> Value {
        s.prw_with(&[("PRW_NOW", now)], "", &["health", "--json"])
            .json()
    }

    #[test]
    fn a_key_past_its_states_limit_is_a_late_health_problem() {
        let s = Sandbox::new(PRW);
        s.config(r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#);
        let picture = json!({"key": "orders#182", "mine": true, "behind_main": true, "head": "h1", "base": "main", "reviews": []});
        let body = json!({"pictures": [picture]}).to_string();
        for _ in 0..2 {
            let sent = s.prw_with(&[("PRW_NOW", T0)], &body, &["state", "pictures", "--json"]);
            assert_eq!(sent.code, 0, "{}", sent.err);
        }
        let late = |found: &Value| {
            found["problems"]
                .as_array()
                .unwrap()
                .iter()
                .find(|one| one["rule"] == "late")
                .cloned()
        };
        // Behind main may last 25 minutes.
        assert!(late(&health(&s, "2026-11-02T09:10:00Z")).is_none());
        let found = late(&health(&s, "2026-11-02T09:30:00Z")).expect("late");
        assert_eq!(
        found["line"],
        "pr orders#182 in Behind main since 09:00 UTC: 30 min, limit 25 min, owner app · app · late"
    );
        // A day later it is no longer looked at.
        assert!(late(&health(&s, "2026-11-03T10:00:00Z")).is_none());
    }

    #[test]
    fn in_review_with_its_pass_coming_is_not_late() {
        let s = Sandbox::new(PRW);
        s.config(r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#);
        let picture = |at: &str, head: &str| {
            let one = json!({"key": "orders#182", "mine": true, "head": head, "base": "main", "reviews": []});
            let body = json!({"pictures": [one]}).to_string();
            let run = s.prw_with(&[("PRW_NOW", at)], &body, &["state", "pictures", "--json"]);
            assert_eq!(run.code, 0, "{}", run.err);
        };
        let pass = |word: &str| {
            let args = ["state", "move", "pass", "orders#182", word, "--by", "app"];
            assert_eq!(s.prw_with(&[("PRW_NOW", T0)], "", &args).code, 0);
        };
        let late = |now: &str| {
            health(&s, now)["problems"]
                .as_array()
                .unwrap()
                .iter()
                .any(|one| one["rule"] == "late")
        };
        picture(T0, "h1");
        pass("queue");
        picture("2026-11-02T09:01:00Z", "h2");
        assert!(!late("2026-11-02T09:30:00Z"), "the pass is queued");
        pass("drop");
        assert!(late("2026-11-02T09:30:00Z"), "no pass is coming");
    }

    #[test]
    fn in_review_with_a_beating_session_is_not_late() {
        let s = Sandbox::new(PRW);
        s.config(r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#);
        for (at, head) in [(T0, "h1"), ("2026-11-02T09:01:00Z", "h2")] {
            let one = json!({"key": "orders#182", "mine": true, "head": head, "base": "main", "reviews": []});
            let body = json!({"pictures": [one]}).to_string();
            let sent = s.prw_with(&[("PRW_NOW", at)], &body, &["state", "pictures", "--json"]);
            assert_eq!(sent.code, 0, "{}", sent.err);
        }
        let late = |now: &str| {
            health(&s, now)["problems"]
                .as_array()
                .unwrap()
                .iter()
                .any(|one| one["rule"] == "late")
        };
        assert!(late("2026-11-02T09:30:00Z"), "no session beats");
        // the session watch wrote a beat at 09:25
        let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
        let at = prw_core::clock::parse("2026-11-02T09:25:00Z").unwrap();
        db.execute(
            "INSERT INTO serve (name, value) VALUES ('note:ownerbeat:orders#182', ?1)",
            [at.to_string()],
        )
        .unwrap();
        assert!(
            !late("2026-11-02T09:30:00Z"),
            "the owner beat 5 minutes ago"
        );
    }

    #[test]
    fn an_old_state_folder_is_named_in_errors_until_it_is_gone() {
        let s = Sandbox::new(PRW);
        let old = s.home().join("Library/Application Support/PR Watch/state");
        std::fs::create_dir_all(&old).unwrap();
        s.config(r#"{"me": "me", "repos": []}"#);
        let errors = |now: &str| {
            s.prw_with(&[("PRW_NOW", now)], "", &["check", "--once"]);
            s.prw(&["errors", "--json"]).json()
        };
        let named = errors(T0);
        let record = named["errors"]
            .as_array()
            .unwrap()
            .iter()
            .find(|one| one["source"] == "state folder")
            .unwrap_or_else(|| panic!("{named}"))
            .clone();
        let folder = old.canonicalize().unwrap();
        assert_eq!(
            record["message"],
            format!(
                "{} is PR Watch's old folder and nothing uses it.",
                folder.display()
            )
        );
        assert_eq!(record["fixHint"], format!("rm -rf '{}'", folder.display()));
        // Gone: the record works again at the next look (15 minutes on).
        std::fs::remove_dir_all(&old).unwrap();
        let after = errors("2026-11-02T09:30:00Z");
        assert!(
            after["errors"]
                .as_array()
                .unwrap()
                .iter()
                .all(|one| one["source"] != "state folder" || one["recoveredAt"] != Value::Null),
            "{after}"
        );
    }
}

mod session_docker_images {
    //! A session's end removes the Docker images its builds left without a name, with the fake docker: unnamed images no
    //! container uses go, named ones and used ones stay; Docker missing or failing changes nothing; one log line names
    //! the count and the room.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::{wait, World, CONFIG, DOCKER};

    fn the_id() -> &'static str {
        session_id(Kind::Fix, "PRJ-1", "orders", "121")
    }

    /// Starts a session, ends it, and waits until `prw sessions` (run with `env`) has seen it end.
    fn session_ends(w: &World, env: &[(&str, &str)]) {
        let folder = w.folder("orders-121");
        let at = folder.to_str().unwrap();
        // the host keeps the env it was started with: its own end prunes with it
        let (args, log) = (w.log("prune-args"), w.log("prune"));
        let mut all = common::tag_env(&args, &log).to_vec();
        all.extend_from_slice(env);
        let flags = [
            "--repo", "orders", "--pr", "121", "--ticket", "PRJ-1", "--folder", at,
        ];
        let mut words = vec!["sessions", "start", "fix", "--json"];
        words.extend_from_slice(&flags);
        assert_eq!(w.run(&all, "", &words).code, 0);
        w.run(&all, "", &["send", the_id(), "quit"]);
        // `sessions tell` ends the records whose host is gone (it refuses once none holds the PR)
        let gone = || {
            let run = w.run(&all, "", &["sessions", "tell", "orders#121", "hi"]);
            run.err.contains("no session holds")
        };
        assert!(wait(gone), "the session ended");
    }

    fn images(w: &World, lines: &str) -> std::path::PathBuf {
        let file = w.log("images");
        std::fs::write(&file, lines).unwrap();
        file
    }

    fn actions(w: &World) -> String {
        std::fs::read_to_string(w.s.state().join("logs").join("actions.log")).unwrap_or_default()
    }

    #[test]
    fn a_session_that_ends_has_its_unnamed_unused_images_removed_and_the_log_says_how_many() {
        let w = World::new(CONFIG);
        let list = images(
            &w,
            "a <none> free\nb orders:build free\nc <none> used\nd <none> free\n",
        );
        let calls = w.log("calls");
        let env = [
            ("FAKE_DOCKER_IMAGES", list.to_str().unwrap()),
            ("FAKE_DOCKER_LOG", calls.to_str().unwrap()),
            ("FAKE_DOCKER_HOST", DOCKER),
        ];
        session_ends(&w, &env);
        assert_eq!(
            std::fs::read_to_string(&list).unwrap(),
            "b orders:build free\nc <none> used"
        );
        let made = std::fs::read_to_string(&calls).unwrap();
        let prunes: Vec<&str> = made
            .lines()
            .filter(|line| line.starts_with("image prune -f"))
            .collect();
        assert_eq!(prunes.len(), 1, "{made}");
        assert!(
            prunes[0].ends_with(&format!("host={DOCKER}")),
            "the session's Docker: {made}"
        );
        let log = actions(&w);
        assert!(
            log.contains("docker: removed 2 unnamed images, 3.0GB freed"),
            "{log}"
        );
    }

    #[test]
    fn no_unnamed_image_to_remove_logs_nothing() {
        let w = World::new(CONFIG);
        let list = images(&w, "b orders:build free\nc <none> used");
        session_ends(&w, &[("FAKE_DOCKER_IMAGES", list.to_str().unwrap())]);
        assert!(!actions(&w).contains("docker:"), "{}", actions(&w));
    }

    #[test]
    fn docker_that_fails_ends_the_session_with_no_error_and_no_line() {
        let w = World::new(CONFIG);
        let list = images(&w, "a <none> free");
        let env = [
            ("FAKE_DOCKER_IMAGES", list.to_str().unwrap()),
            ("FAKE_DOCKER_FAIL", "1"),
        ];
        session_ends(&w, &env);
        assert_eq!(std::fs::read_to_string(&list).unwrap(), "a <none> free");
        assert!(!actions(&w).contains("docker:"), "{}", actions(&w));
    }

    #[test]
    fn no_docker_on_the_path_ends_the_session_all_the_same() {
        let w = World::new(CONFIG);
        w.s.remove("docker");
        // the real PATH follows the sandbox's bin: a Docker the Mac has must not answer for the missing one
        let bin = w.s.bin();
        session_ends(&w, &[("PATH", bin.to_str().unwrap())]);
        assert!(!actions(&w).contains("docker:"), "{}", actions(&w));
    }
}

mod session_events {
    //! Sessions in prw, part 4 end to end: a session's hooks (`prw event`) move its state in pr-watch.db, a done closes
    //! it, a new finding resumes it with Claude's own id, a crash restarts it once, an idle one ends. The program in the
    //! host is the testkit's fake tty, installed as `claude`.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::{flag, wait, World, CONFIG};
    use rusqlite::params;
    use serde_json::Value;

    const T0: &str = "2026-11-02T10:00:00Z";
    const T1: &str = "2026-11-02T10:00:20Z";
    const T2: &str = "2026-11-02T10:00:40Z";
    const LATE: &str = "2026-11-02T10:31:00Z";
    fn the_id() -> &'static str {
        session_id(Kind::Fix, "PRJ-1", "orders", "121")
    }

    fn fix(w: &World, tag: &str, input: &str) -> Value {
        let folder = w.folder("orders-121");
        let mut flags = vec![
            "--repo",
            "orders",
            "--pr",
            "121",
            "--ticket",
            "PRJ-1",
            "--folder",
            folder.to_str().unwrap(),
        ];
        if !input.is_empty() {
            flags.extend(["--input", input]);
        }
        w.start(tag, "fix", &flags)
    }

    /// The program of the session ends, as when Claude exits.
    fn program_ends(w: &World) {
        w.s.prw(&["send", the_id(), "quit"]);
        assert!(wait(|| w.sessions().is_empty()), "the host ended");
    }

    #[test]
    fn a_session_held_before_its_first_prompt_is_starting_until_its_prompt_word() {
        let w = World::new(CONFIG);
        *w.now.borrow_mut() = T0.into();
        let folder = w.folder("orders-121");
        let (args, log) = (w.log("a-args"), w.log("a"));
        let env = [
            &common::tag_env(&args, &log)[..],
            &[("FAKE_TTY_HELD", the_id())],
        ]
        .concat();
        let started = w.run(
            &env,
            "",
            &[
                "sessions",
                "start",
                "fix",
                "--json",
                "--repo",
                "orders",
                "--pr",
                "121",
                "--ticket",
                "PRJ-1",
                "--folder",
                folder.to_str().unwrap(),
            ],
        );
        assert_eq!(started.code, 0, "{}", started.err);
        w.launches("a", 1);
        assert_eq!(
            w.state_of(the_id()),
            "starting",
            "a dialog holds it: no word yet"
        );
        assert_eq!(w.event("a", the_id(), "prompt", "").code, 0);
        assert_eq!(
            w.state_of(the_id()),
            "working",
            "its prompt word ends Starting"
        );
    }

    #[test]
    fn a_session_with_no_conversation_starts_again_under_its_own_id_never_resume() {
        let w = World::new(CONFIG);
        *w.now.borrow_mut() = T0.into();
        assert_eq!(fix(&w, "a", "")["id"], the_id());
        let claude = w.session(the_id()).unwrap()["claude"]
            .as_str()
            .unwrap()
            .to_string();
        program_ends(&w);
        let (args, log) = (w.log("a-args"), w.log("a"));
        let told = w.run(
            &common::tag_env(&args, &log),
            "",
            &["sessions", "restart", the_id(), "Go on."],
        );
        assert_eq!(told.code, 0, "{}", told.err);
        let second = w.launches("a", 2).remove(1);
        let args = second["args"].as_array().unwrap();
        assert!(!args.iter().any(|arg| arg == "--resume"), "{args:?}");
        assert_eq!(flag(args, "--session-id"), claude);
        assert_eq!(w.session(the_id()).unwrap()["claude"], claude.as_str());
    }

    #[test]
    fn a_session_with_no_folder_goes_on_with_resume_when_its_conversation_is_in_its_jobs_folder() {
        let w = World::new(crate::common::reviewsworld::CONFIG);
        *w.now.borrow_mut() = T0.into();
        let said = w.start("a", "watch", &["--ticket", "0a1b2c3d"]);
        let id = said["id"].as_str().expect("its id").to_string();
        let claude = w.session(&id).unwrap()["claude"]
            .as_str()
            .unwrap()
            .to_string();
        let jobs = w.s.state().join("jobs").join(&id);
        let name: String = jobs
            .to_string_lossy()
            .chars()
            .map(|sign| {
                if sign.is_ascii_alphanumeric() {
                    sign
                } else {
                    '-'
                }
            })
            .collect();
        let project = w.s.home().join(".claude/projects").join(name);
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(project.join(format!("{claude}.jsonl")), "").unwrap();
        w.s.prw(&["send", &id, "quit"]);
        assert!(wait(|| w.sessions().is_empty()), "the host ended");
        let (args, log) = (w.log("a-args"), w.log("a"));
        let told = w.run(
            &common::tag_env(&args, &log),
            "",
            &["sessions", "restart", &id, "Go on."],
        );
        assert_eq!(told.code, 0, "{}", told.err);
        let second = w.launches("a", 2).remove(1);
        let args = second["args"].as_array().unwrap();
        assert_eq!(flag(args, "--resume"), claude, "{args:?}");
    }

    #[test]
    fn a_conversation_kept_under_another_project_is_none_for_the_restart() {
        let w = World::new(CONFIG);
        *w.now.borrow_mut() = T0.into();
        assert_eq!(fix(&w, "a", "")["id"], the_id());
        let claude = w.session(the_id()).unwrap()["claude"]
            .as_str()
            .unwrap()
            .to_string();
        let other = w.s.home().join(".claude/projects/-elsewhere");
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(other.join(format!("{claude}.jsonl")), "").unwrap();
        program_ends(&w);
        let (args, log) = (w.log("a-args"), w.log("a"));
        let told = w.run(
            &common::tag_env(&args, &log),
            "",
            &["sessions", "restart", the_id(), "Go on."],
        );
        assert_eq!(told.code, 0, "{}", told.err);
        let second = w.launches("a", 2).remove(1);
        let args = second["args"].as_array().unwrap();
        assert!(!args.iter().any(|arg| arg == "--resume"), "{args:?}");
        assert_eq!(flag(args, "--session-id"), claude);
    }

    #[test]
    fn a_sessions_hooks_move_its_state_and_a_done_closes_it_and_a_finding_resumes_it() {
        let w = World::new(CONFIG);
        *w.now.borrow_mut() = T0.into();
        assert_eq!(fix(&w, "a", "")["id"], the_id());
        let claude = w.session(the_id()).unwrap()["claude"]
            .as_str()
            .unwrap()
            .to_string();
        w.plant_log(&claude, &[]);

        // Its Notification and Stop show as its state, with the line the card shows.
        assert_eq!(w.event("a", the_id(), "approval", "").code, 0);
        assert_eq!(w.session(the_id()).unwrap()["state"], "waits_for_approval");
        let stop = r#"{"last_assistant_message": "Staged two fixes.\nThe tests pass."}"#;
        assert_eq!(w.event("a", the_id(), "stop", stop).code, 0);
        let idle = w.session(the_id()).unwrap();
        assert_eq!(idle["state"], "idle");
        assert_eq!(idle["now"], "Staged two fixes. The tests pass.");
        let tool = r#"{"tool_name": "Bash", "tool_input": {"command": "cargo test", "description": "Run the tests"}}"#;
        assert_eq!(w.event("a", the_id(), "tool", tool).code, 0);
        let working = w.session(the_id()).unwrap();
        assert_eq!(working["state"], "working");
        assert_eq!(working["tool"], "Run the tests");
        assert!(working["tool_at"].as_str().unwrap().ends_with('Z'));
        assert!(
            w.event("a", the_id(), "bogus", "").code != 0,
            "a word it does not know"
        );

        // The launch carries the hooks.
        let args = &w.launched("a")["args"];
        let settings: Value =
            serde_json::from_str(flag(args.as_array().unwrap(), "--settings")).unwrap();
        for (hook, word) in [
            ("Stop", "stop"),
            ("SessionEnd", "end"),
            ("PostToolUse", "tool"),
        ] {
            let command = settings["hooks"][hook][0]["hooks"][0]["command"]
                .as_str()
                .unwrap();
            assert!(
                command.contains(&format!("event {} {word}", the_id())),
                "{hook}: {command}"
            );
        }
        let notes = settings["hooks"]["Notification"].to_string();
        assert!(
            notes.contains("permission_prompt")
                && notes.contains(&format!("event {} approval", the_id()))
        );
        assert!(
            notes.contains("idle_prompt") && notes.contains(&format!("event {} idle", the_id()))
        );

        // Its owner's done closes it: the host ends and the record is ended.
        *w.now.borrow_mut() = T1.into();
        done(&w, the_id(), T1);
        assert_eq!(w.event("a", the_id(), "stop", stop).code, 0);
        assert!(wait(|| w.sessions().is_empty()), "closed");
        assert_eq!(w.state_of(the_id()), "ended");

        // A new finding resumes it, with Claude's own id, in a new host.
        *w.now.borrow_mut() = T2.into();
        let again = fix(&w, "b", "A new finding: the name is wrong.");
        assert_eq!(
            (again["result"].as_str(), again["id"].as_str()),
            (Some("started"), Some(the_id()))
        );
        let second = w.launched("b");
        let args = second["args"].as_array().unwrap();
        assert_eq!(flag(args, "--resume"), claude);
        assert!(!args.iter().any(|arg| arg == "--session-id"), "{args:?}");
        assert_eq!(args.last().unwrap(), "A new finding: the name is wrong.");
        assert_eq!(w.session(the_id()).unwrap()["claude"], claude.as_str());
        assert_eq!(w.sheet().len(), 1, "one record for the session");
        // The done before the resume is not this run's done.
        assert_eq!(w.event("b", the_id(), "stop", stop).code, 0);
        assert_eq!(w.session(the_id()).unwrap()["state"], "idle");

        // A SessionEnd with no done starts it again once, then it is Stopped.
        program_ends(&w);
        assert_eq!(w.event("c", the_id(), "end", "").code, 0);
        assert!(wait(|| w.session(the_id()).is_some()), "started again");
        let args = w.launched("c")["args"].clone();
        assert_eq!(flag(args.as_array().unwrap(), "--resume"), claude);
        assert_eq!(w.session(the_id()).unwrap()["state"], "working");
        program_ends(&w);
        assert_eq!(w.event("c", the_id(), "end", "").code, 0);
        assert_eq!(w.state_of(the_id()), "ended");
        assert!(w.sessions().is_empty(), "not started a second time");
    }

    /// The owner reports its done: a row of `dones`, as `prw state done` writes it.
    fn done(w: &World, job: &str, at: &str) {
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        db.execute(
        "INSERT INTO dones (key, job, outcome, at, taken) VALUES ('orders#121', ?1, 'staged', ?2, 1)",
        params![job, prw_core::clock::parse(at).unwrap()],
    )
    .unwrap();
    }

    #[test]
    fn an_idle_session_ends_after_its_time_and_gives_its_place_back() {
        let w = World::new(CONFIG);
        *w.now.borrow_mut() = T0.into();
        fix(&w, "a", "");
        assert_eq!(w.event("a", the_id(), "stop", "").code, 0);

        // Not yet: another job starts and both run.
        *w.now.borrow_mut() = "2026-11-02T10:20:00Z".into();
        let folder = w.folder("orders-9");
        let flags = [
            "--repo",
            "orders",
            "--pr",
            "9",
            "--folder",
            folder.to_str().unwrap(),
        ];
        assert_eq!(w.start("b", "fix", &flags)["result"], "started");
        assert_eq!(w.sessions().len(), 2);

        // Past its time the idle one ends; the working one stays.
        *w.now.borrow_mut() = LATE.into();
        assert_eq!(
            w.event("b", session_id(Kind::Fix, "", "orders", "9"), "tool", "")
                .code,
            0
        );
        let flags = [
            "--repo",
            "orders",
            "--pr",
            "10",
            "--folder",
            folder.to_str().unwrap(),
        ];
        assert_eq!(w.start("c", "fix", &flags)["result"], "started");
        assert_eq!(w.state_of(the_id()), "ended");
        let live: Vec<String> = w
            .sessions()
            .iter()
            .map(|one| one["id"].as_str().unwrap().into())
            .collect();
        assert_eq!(live.len(), 2, "{live:?}");
        assert!(!live.contains(&the_id().to_string()), "{live:?}");
    }
}

mod session_now {
    //! A session's own line (`prw now`), its Stop hook, and the self-check's rules about them, end to end: a session
    //! says what it does and what it waits for; a turn that ends with a background run and no line is sent back once; a
    //! session that waits on PR Watch for over 30 minutes is a problem, and so is an error over an hour old that is
    //! still seen. The clock is `PRW_NOW`.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::guardworld::{bash, limits};
    use common::World;
    use serde_json::json;

    const T0: &str = "2026-11-02T10:00:00Z";
    const T1: &str = "2026-11-02T10:05:00Z";
    const CONFIG: &str = r#"{"repos": [{"repo": "acme/orders"}], "me": "me"}"#;
    fn the_id() -> &'static str {
        session_id(Kind::Fix, "PRJ-1", "orders", "121")
    }

    /// A session of `kind` on orders #121 (ticket PRJ-1), in its folder; its id.
    fn start(w: &World, kind: &str) -> String {
        let folder = w.folder("orders-121");
        let flags = [
            "--repo",
            "orders",
            "--pr",
            "121",
            "--ticket",
            "PRJ-1",
            "--folder",
            folder.to_str().unwrap(),
        ];
        w.start("a", kind, &flags)["id"].as_str().unwrap().into()
    }

    fn fix(w: &World) {
        assert_eq!(start(w, "fix"), the_id());
    }

    fn at(w: &World, now: &str) {
        *w.now.borrow_mut() = now.into();
    }

    /// A transcript whose latest turn began at T0 and started a run in the background.
    fn transcript(w: &World) -> String {
        let path = w.s.home().join("transcript.jsonl");
        let user = json!({"type": "user", "timestamp": T0, "message": {"content": "go on"}});
        let run = json!({"type": "assistant", "message": {"content": [
        {"type": "tool_use", "input": {"command": "cargo test", "run_in_background": true}}]}});
        std::fs::write(&path, format!("{user}\n{run}\n")).unwrap();
        path.to_str().unwrap().into()
    }

    fn stop_hook(w: &World) -> String {
        json!({"transcript_path": transcript(w), "session_id": "c1"}).to_string()
    }

    fn now(w: &World, words: &[&str]) -> testkit::Run {
        let mut all = vec!["now"];
        all.extend_from_slice(words);
        w.run(&[("PR_WATCH_BACKGROUND", the_id())], "", &all)
    }

    /// A chat's session with a thread of the given (who, kind) messages; its id.
    fn chat_with(w: &World, thread: &[(&str, &str)]) -> String {
        let folder = w.folder("chat-0a1b2c3d");
        let flags = ["--ticket", "0a1b2c3d", "--folder", folder.to_str().unwrap()];
        let id: String = w.start("a", "chat", &flags)["id"].as_str().unwrap().into();
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        for (n, (who, kind)) in thread.iter().enumerate() {
            db.execute(
                "INSERT INTO chat_messages (chat, n, at, who, kind, text, fields) VALUES ('0a1b2c3d', ?1, 0, ?2, ?3, 't', '{}')",
                rusqlite::params![n as i64 + 1, who, kind],
            )
            .unwrap();
        }
        id
    }

    #[test]
    fn a_chat_turn_that_ends_with_your_message_last_is_sent_back_once() {
        let w = World::new(CONFIG);
        at(&w, T0);
        let id = chat_with(&w, &[("you", "say")]);
        let sent_back = w.event("a", &id, "stop", "{}");
        assert_eq!(sent_back.code, 2, "{}", sent_back.err);
        assert!(
            sent_back.err.contains("prw chat 0a1b2c3d say"),
            "{}",
            sent_back.err
        );
        let active = json!({"stop_hook_active": true}).to_string();
        assert_eq!(w.event("a", &id, "stop", &active).code, 0);
    }

    #[test]
    fn a_chat_turn_after_any_message_of_the_session_ends() {
        for kind in ["say", "changed", "draft"] {
            let w = World::new(CONFIG);
            at(&w, T0);
            let id = chat_with(&w, &[("you", "say"), ("session", kind), ("app", "status")]);
            let stopped = w.event("a", &id, "stop", "{}");
            assert_eq!(stopped.code, 0, "{kind}: {}", stopped.err);
        }
    }

    #[test]
    fn a_session_keeps_its_line_and_a_turn_with_a_run_and_no_line_is_sent_back_once() {
        let w = World::new(CONFIG);
        at(&w, T0);
        fix(&w);

        // A wait names what and who together; no words, or half a wait, is a wrong call.
        assert_eq!(
            now(&w, &["PRJ-1", "Running the tests", "--waits", "the build"]).code,
            2
        );
        assert_eq!(now(&w, &["PRJ-1"]).code, 2);
        let outside = w.run(&[], "", &["now", "PRJ-1", "x"]);
        assert_eq!(outside.code, 1, "a call from outside a session of PR Watch");

        // The turn began at T0, runs a test in the background and sets no line: sent back, state unchanged.
        let path = transcript(&w);
        let hook = json!({"transcript_path": path, "session_id": "c1"}).to_string();
        let sent_back = w.event("a", the_id(), "stop", &hook);
        assert_eq!(sent_back.code, 2, "{}", sent_back.err);
        assert!(
            sent_back.err.contains("Say what you wait for"),
            "{}",
            sent_back.err
        );
        assert_ne!(w.session(the_id()).unwrap()["state"], "idle");

        // Sent back already (stop_hook_active): the turn ends.
        let active = json!({"transcript_path": path, "stop_hook_active": true}).to_string();
        assert_eq!(w.event("a", the_id(), "stop", &active).code, 0);

        // The session says what it waits for; the next stop lets the turn end.
        at(&w, T1);
        let said = now(
            &w,
            &[
                "PRJ-1",
                "Running the tests",
                "--waits",
                "the build",
                "--on",
                "PR Watch",
            ],
        );
        assert_eq!(said.code, 0, "{}", said.err);
        let line = w.session(the_id()).unwrap();
        assert_eq!(
            (
                line["doing"].clone(),
                line["waits"].clone(),
                line["on"].clone()
            ),
            (
                json!("Running the tests"),
                json!("the build"),
                json!("PR Watch")
            )
        );
        assert_eq!(w.event("a", the_id(), "stop", &hook).code, 0);
        assert_eq!(w.session(the_id()).unwrap()["state"], "idle");

        // The line shows on the session's card; by its PR a new line replaces the old; --clear drops it.
        assert_eq!(now(&w, &["orders", "121", "Back at it"]).code, 0);
        let line = w.session(the_id()).unwrap();
        assert_eq!(
            (line["doing"].clone(), line["waits"].clone()),
            (json!("Back at it"), json!(""))
        );
        assert_eq!(now(&w, &["PRJ-1", "--clear"]).code, 0);
        assert_eq!(w.session(the_id()).unwrap()["doing"], "");
    }

    #[test]
    fn a_check_or_conflict_session_with_a_run_and_no_line_is_asked_and_prw_now_passes_its_guard() {
        for kind in ["check", "conflict"] {
            let w = World::new(CONFIG);
            at(&w, T0);
            let id = start(&w, kind);
            let asked = w.event("a", &id, "stop", &stop_hook(&w));
            assert_eq!(asked.code, 2, "{kind}: {}", asked.err);
            assert!(asked.err.contains("Say what you wait for"), "{}", asked.err);

            // The word it is asked to run is one of its table.
            let folder = w.folder("orders-121");
            let (folder, limits) = (
                folder.to_str().unwrap(),
                limits(kind, folder.to_str().unwrap(), &["PRJ"]),
            );
            let call = r#"prw now PRJ-1 "Running the tests" --waits "the build" --on "PR Watch""#;
            let run = bash(&w.s, &limits, folder, call);
            assert_eq!(run.code, 0, "{kind}: {}", run.err);
        }
    }

    #[test]
    fn a_review_or_chat_session_with_a_run_and_no_line_is_not_asked() {
        for kind in ["review", "chat"] {
            let w = World::new(CONFIG);
            at(&w, T0);
            let id = start(&w, kind);
            let stop = w.event("a", &id, "stop", &stop_hook(&w));
            assert_eq!(stop.code, 0, "{kind}: {}", stop.err);
            assert_eq!(w.session(&id).unwrap()["state"], "idle", "{kind}");
        }
    }

    fn health(w: &World, when: &str) -> (i32, String) {
        at(w, when);
        let run = w.run(&[], "", &["health"]);
        (run.code, run.out)
    }

    const GREEN: &str = "PR Watch: green\n";

    #[test]
    fn a_session_waiting_on_pr_watch_over_30_minutes_is_a_problem() {
        let w = World::new(CONFIG);
        w.s.world(&crate::errors::errors_health::health_world(
            (0, "me\n"),
            (0, "acme/orders\n"),
        ));
        at(&w, T0);
        fix(&w);

        // Waiting on someone else is no problem, however long.
        now(
            &w,
            &[
                "PRJ-1",
                "Waiting",
                "--waits",
                "an answer",
                "--on",
                "the maintainer",
            ],
        );
        assert_eq!(health(&w, "2026-11-02T12:00:00Z"), (0, GREEN.into()));

        at(&w, T0);
        now(
            &w,
            &[
                "PRJ-1", "Pushing", "--waits", "the push", "--on", "PR Watch",
            ],
        );
        assert_eq!(
            health(&w, "2026-11-02T10:30:00Z"),
            (0, GREEN.into()),
            "30 minutes is not over"
        );
        let (code, out) = health(&w, "2026-11-02T10:31:00Z");
        assert_eq!(code, 1, "{out}");
        assert_eq!(
            out,
            format!(
                "session {} waits for PR Watch since 10:00 UTC: the push · app · waits\n",
                the_id()
            )
        );
    }

    #[test]
    fn an_error_shows_in_health_once_it_is_over_an_hour_old_and_seen_in_the_last_30_minutes() {
        let w = World::new(CONFIG);
        w.s.world(&crate::errors::errors_health::health_world(
            (0, "me\n"),
            (0, "acme/orders\n"),
        ));
        let report = |when: &str| {
            at(&w, when);
            assert_eq!(w.run(&[], "", &["report", "the push failed"]).code, 0);
        };
        report(T0);
        assert_eq!(
            health(&w, "2026-11-02T10:20:00Z"),
            (0, GREEN.into()),
            "first seen under an hour ago"
        );
        report("2026-11-02T11:30:00Z");
        let (code, out) = health(&w, "2026-11-02T11:40:00Z");
        assert_eq!(code, 1, "{out}");
        assert!(
            out.contains("the push failed")
                && out.ends_with(" · app · error\n")
                && out.contains("since 10:00 UTC"),
            "{out}"
        );
        assert_eq!(
            health(&w, "2026-11-02T12:10:00Z"),
            (0, GREEN.into()),
            "not seen for over 30 minutes"
        );
    }
}

pub(crate) mod session_page {
    //! Sessions in prw, part 4 end to end, on the page and in the sessions you open: prw serve lists the sessions and
    //! opens a session's terminal in the page (its keys reach the program), and `prw session-start` is the hook of a
    //! Claude you open yourself. The program in the host is the testkit's fake tty, installed as `claude`.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use std::path::Path;
    use std::process::Command;

    use common::server::Server;
    use common::{wait, World};
    use serde_json::{json, Value};

    pub(crate) const T0: &str = "2026-11-02T10:00:00Z";
    fn the_id() -> &'static str {
        session_id(Kind::Fix, "PRJ-1", "orders", "121")
    }
    pub(crate) const CONFIG: &str =
        r#"{"repos": [{"repo": "acme/orders"}], "me": "me", "session_list": true}"#;

    fn sessions(server: &Server) -> Vec<Value> {
        let answer = server.get(&format!("/api/sessions?t={}", server.token));
        assert_eq!(answer.code, 200, "{}", answer.body);
        answer.json()["rows"].as_array().unwrap().clone()
    }

    fn one(server: &Server, id: &str) -> Option<Value> {
        sessions(server).into_iter().find(|one| one["tmux"] == id)
    }

    fn action(server: &Server, what: &str, id: &str) -> u16 {
        server
            .api("POST", "/api/action", &json!({"action": what, "id": id}))
            .code
    }

    #[test]
    fn the_page_lists_the_sessions_and_opens_a_terminal_that_reaches_the_program() {
        let w = World::new(CONFIG);
        let folder = w.folder("orders-121");
        let flags = [
            "--repo",
            "orders",
            "--pr",
            "121",
            "--ticket",
            "PRJ-1",
            "--folder",
            folder.to_str().unwrap(),
        ];
        assert_eq!(w.start("a", "fix", &flags)["id"], the_id());

        // An event while prw serve is down is kept; serve takes it at its start.
        assert_eq!(w.event("a", the_id(), "approval", "").code, 0);
        let (args, log) = (w.log("page-args"), w.log("page"));
        let env = [
            ("FAKE_TTY_ARGS", args.to_str().unwrap()),
            ("FAKE_TTY_LOG", log.to_str().unwrap()),
        ];
        let server = Server::start(&w.s, &env);
        let mine = one(&server, the_id()).expect("the session is listed");
        assert_eq!(
            mine["state"], "running",
            "it waits for an approval, and its row runs"
        );
        assert_eq!(
            (mine["repo"].as_str(), mine["pr"].as_u64()),
            (Some("orders"), Some(121))
        );
        assert_eq!(mine["rogue"], "");
        // the window draws the words the sheet gives: its name, what it is now, and the tone of its dot
        assert_eq!(mine["name"], "orders #121 · fix session");
        assert_eq!(mine["tone"], "blue");
        assert!(
            mine["facts"]
                .as_str()
                .is_some_and(|facts| facts.starts_with("running · started ")),
            "{mine}"
        );

        // The terminal streams the host's screen at once; keys and the window's size reach the program.
        let open = json!({"repo": "orders", "pr": 121, "cols": 100, "rows": 30});
        let mut term = server.stream("/api/terminal/open", &open);
        assert!(term.head.starts_with("HTTP/1.1 200"), "{}", term.head);
        assert_eq!(term.header("x-terminal-session").as_deref(), Some(the_id()));
        assert_eq!(term.header("x-terminal-reopened").as_deref(), Some("0"));
        let id = term.header("x-terminal-id").expect("its id");
        assert!(term.sees("ready", 5), "the screen at open: {}", term.text());
        let input = |data: &str| {
            server.api(
                "POST",
                "/api/terminal/input",
                &json!({"id": id, "data": data}),
            )
        };
        assert_eq!(input("hello\r").code, 200);
        assert!(term.sees("got: hello", 5), "typed in: {}", term.text());
        let size = json!({"id": id, "cols": 120, "rows": 40});
        assert_eq!(server.api("POST", "/api/terminal/resize", &size).code, 200);
        std::thread::sleep(std::time::Duration::from_millis(600));
        input("size\r");
        assert!(term.sees("size 120x40", 5), "resized: {}", term.text());

        // Closing the terminal detaches; the program goes on. A closed terminal takes no more keys.
        let close = server.api("POST", "/api/terminal/close", &json!({"id": id}));
        assert_eq!(close.json()["ok"], true);
        assert!(wait(|| w
            .session(the_id())
            .is_some_and(|one| one["attached"] == false)));
        assert_eq!(input("late\r").code, 404);

        // A host no record knows is rogue; End it ends it. A host with a live record is never called rogue.
        assert_eq!(w.s.prw(&["host", "rogue1", "--", "claude"]).code, 0);
        assert_ne!(one(&server, "rogue1").unwrap()["rogue"], "");
        let rogue = one(&server, "rogue1").unwrap();
        assert_eq!(rogue["tone"], "red");
        assert!(
            rogue["name"].as_str().unwrap().contains("rogue1"),
            "{rogue}"
        );
        assert!(
            rogue["facts"].as_str().unwrap().starts_with("rogue: "),
            "{rogue}"
        );
        assert_eq!(one(&server, the_id()).unwrap()["rogue"], "");
        assert_eq!(action(&server, "end-rogue", the_id()), 409);
        assert_eq!(action(&server, "end-rogue", "rogue1"), 200);
        assert!(wait(|| one(&server, "rogue1").is_none()), "ended");

        // The Claude log as Markdown.
        w.plant_turns(the_id());
        let export = json!({"repo": "orders", "pr": 121, "session": the_id()});
        let exported = server.api("POST", "/api/terminal/export", &export);
        assert_eq!(exported.code, 200, "{}", exported.body);
        let text = std::fs::read_to_string(exported.json()["path"].as_str().unwrap()).unwrap();
        assert!(
            text.contains("Fix the thing") && text.contains("Done."),
            "{text}"
        );

        // A session whose host ended is resumed first.
        w.s.prw(&["send", the_id(), "quit"]);
        assert!(wait(|| w.sessions().is_empty()));
        assert_eq!(w.event("a", the_id(), "end", "").code, 0); // started again by the hook
        w.s.prw(&["send", the_id(), "quit"]);
        assert!(wait(|| w.sessions().is_empty()));
        assert_eq!(w.event("a", the_id(), "end", "").code, 0);
        assert_eq!(w.state_of(the_id()), "ended");
        let mut again = server.stream("/api/terminal/open", &open);
        assert_eq!(
            again.header("x-terminal-reopened").as_deref(),
            Some("1"),
            "{}",
            again.head
        );
        assert!(again.sees("ready", 5), "{}", again.text());
        let claude = w.session(the_id()).unwrap()["claude"]
            .as_str()
            .unwrap()
            .to_string();
        assert_eq!(
            common::flag(
                w.launches("page", 1)[0]["args"].as_array().unwrap(),
                "--resume"
            ),
            claude
        );
        server.stop();
    }

    pub(crate) fn git(folder: &Path, args: &[&str]) {
        let run = Command::new("git")
            .arg("-C")
            .arg(folder)
            .args(args)
            .output()
            .unwrap();
        assert!(
            run.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&run.stderr)
        );
    }

    pub(crate) fn clone_of(w: &World, name: &str, branch: &str) -> String {
        let folder = w.folder(name);
        git(&folder, &["init", "-q", "-b", branch]);
        git(
            &folder,
            &[
                "remote",
                "add",
                "origin",
                "https://github.com/acme/orders.git",
            ],
        );
        folder.to_str().unwrap().to_string()
    }

    pub(crate) fn hook(
        w: &World,
        event: &str,
        session: &str,
        folder: &str,
        flags: &[&str],
    ) -> String {
        let input =
            json!({"hook_event_name": event, "session_id": session, "cwd": folder}).to_string();
        let mut words = vec!["session-start"];
        words.extend_from_slice(flags);
        let run = w.run(&[], &input, &words);
        assert_eq!(run.code, 0, "{}", run.err);
        run.out
    }

    pub(crate) fn picture(w: &World, key: &str, facts: Value) {
        let mut one = json!({"key": key, "head": "h1", "base": "main", "title": "Fix the name", "author": "ann",
        "reviews": [{"by": "me", "state": "COMMENTED", "head": "h1", "mine": true}]});
        for (name, value) in facts.as_object().unwrap() {
            one[name] = value.clone();
        }
        let body = json!({"pictures": [one]}).to_string();
        let run = w.run(&[], &body, &["state", "pictures", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    #[test]
    fn the_hook_of_a_session_you_open_tells_what_waits_and_the_findings_once_per_head() {
        let w = World::new(CONFIG);
        *w.now.borrow_mut() = T0.into();
        let mine = clone_of(&w, "orders", "feat-x");
        let elsewhere = w.folder("notes").to_str().unwrap().to_string();
        picture(
            &w,
            "orders#12",
            json!({"mine": true, "draft": true, "reviews": []}),
        );

        // In a clone of a watched repo, it lists the PRs whose move is yours; anywhere else, nothing.
        let said = hook(&w, "SessionStart", "s1", &mine, &["--watched-only"]);
        assert!(
            said.contains("orders#12") && said.contains("Draft"),
            "{said}"
        );
        assert_eq!(
            hook(&w, "SessionStart", "s1", &elsewhere, &["--watched-only"]),
            ""
        );
        // A session PR Watch started needs none of it.
        let run = w.run(
            &[(
                "PR_WATCH_BACKGROUND",
                session_id(Kind::Fix, "", "orders", "1"),
            )],
            &json!({"hook_event_name": "SessionStart", "cwd": mine}).to_string(),
            &["session-start"],
        );
        assert_eq!(run.out, "");

        // At each prompt: the open findings of the PR on this branch, once per head.
        picture(
            &w,
            "orders#13",
            json!({"mine": true, "branch": "feat-x", "title": "Rename it", "findings": 1}),
        );
        let found = w.s.prw(&[
            "state",
            "item",
            "orders#13",
            "f1",
            "found",
            "--by",
            "session:review",
            "--kind",
            "finding",
            "--job",
            "fix-orders#13-2",
        ]);
        assert_eq!(found.code, 0, "{}", found.err);
        let told = hook(&w, "UserPromptSubmit", "s1", &mine, &[]);
        assert!(told.contains("orders#13") && told.contains("f1"), "{told}");
        assert_eq!(
            hook(&w, "UserPromptSubmit", "s1", &mine, &[]),
            "",
            "told already"
        );
        assert!(
            hook(&w, "UserPromptSubmit", "s2", &mine, &[]).contains("f1"),
            "another session"
        );
        picture(
            &w,
            "orders#13",
            json!({"mine": true, "branch": "feat-x", "title": "Rename it", "findings": 1, "head": "h2"}),
        );
        assert!(
            hook(&w, "UserPromptSubmit", "s1", &mine, &[]).contains("f1"),
            "a new head"
        );
        assert_eq!(hook(&w, "UserPromptSubmit", "s1", &elsewhere, &[]), "");

        // Setting it up writes the hook into the settings of Claude, once.
        for _ in 0..2 {
            assert_eq!(w.s.prw(&["session-start", "--install"]).code, 0);
        }
        let settings: Value = serde_json::from_str(
            &std::fs::read_to_string(w.s.home().join(".claude/settings.json")).unwrap(),
        )
        .unwrap();
        for name in ["SessionStart", "UserPromptSubmit"] {
            let hooks = settings["hooks"][name].as_array().unwrap();
            assert_eq!(hooks.len(), 1, "{name}: {hooks:?}");
            let command = hooks[0]["hooks"][0]["command"].as_str().unwrap();
            assert!(
                command.contains("session-start") && command.contains("--watched-only"),
                "{command}"
            );
        }
    }

    #[test]
    fn a_session_host_starts_claude_with_telemetry_off() {
        let w = World::new(CONFIG);
        let folder = w.folder("orders-121");
        let flags = [
            "--repo",
            "orders",
            "--pr",
            "121",
            "--ticket",
            "PRJ-1",
            "--folder",
            folder.to_str().unwrap(),
        ];
        assert_eq!(w.start("a", "fix", &flags)["id"], the_id());
        let seen = wait(|| common::quiet_starts(&w.s) >= 1);
        assert!(seen, "the host started claude");
    }
}

mod session_screen {
    //! The page watches a session, part 1: `prw serve` answers a session's screen card, and the phone's address gets the
    //! card and no way to type. The program in the host is the testkit's fake tty.
    use crate::common::server::{request, Reply, Server};
    use crate::common::wait;

    use serde_json::json;
    use testkit::Sandbox;

    const ID: &str = "t1";

    fn host(s: &Sandbox, id: &str) {
        let tty = s.fake("fake-tty");
        let started = s.prw(&["host", id, "--job", "fix", "--", tty.to_str().unwrap()]);
        assert_eq!(started.code, 0, "{}", started.err);
    }

    /// The card as htmx asks for it (the developing server adds its reload script to anything else).
    fn card(server: &Server, id: &str) -> Reply {
        let path = format!("/session/{id}/screen?t={}", server.token);
        server.ask("GET", &path, &[("HX-Request", "true")], "")
    }

    /// The card once its screen shows `word`.
    fn card_with(server: &Server, id: &str, word: &str) -> String {
        let mut last = String::new();
        assert!(
            wait(|| {
                last = card(server, id).body;
                last.contains(word)
            }),
            "no {word:?} in the card: {last}"
        );
        last
    }

    /// Ends the session's program when a failing test leaves it behind.
    struct Cleanup<'a>(&'a Sandbox);

    impl Drop for Cleanup<'_> {
        fn drop(&mut self) {
            self.0.prw(&["send", ID, "quit"]);
        }
    }

    #[test]
    fn the_card_shows_the_screens_text_as_text_never_markup() {
        let s = Sandbox::new(env!("CARGO_BIN_EXE_prw"));
        host(&s, ID);
        let _cleanup = Cleanup(&s);
        let server = Server::start(&s, &[]);
        card_with(&server, ID, "ready");
        // text is text, never markup
        s.prw(&["send", ID, "<b>&</b>"]);
        let html = card_with(&server, ID, "got: ");
        assert!(
            html.contains("got: &lt;b&gt;&amp;&lt;&#x2f;b&gt;"),
            "escaped: {html}"
        );
    }

    /// The window's screen, as rows of runs, once it shows `word`.
    fn runs_with(server: &Server, id: &str, word: &str) -> serde_json::Value {
        let path = format!("/api/sessions/screen?id={id}&t={}", server.token);
        let mut last = String::new();
        assert!(
            wait(|| {
                last = server.get(&path).body;
                last.contains(word)
            }),
            "no {word:?} in the screen: {last}"
        );
        serde_json::from_str(&last).unwrap()
    }

    #[test]
    fn the_window_gets_the_screen_as_runs() {
        let s = Sandbox::new(env!("CARGO_BIN_EXE_prw"));
        host(&s, ID);
        let _cleanup = Cleanup(&s);
        let server = Server::start(&s, &[]);
        let answer = runs_with(&server, ID, "ready");
        assert_eq!(
            (&answer["ok"], &answer["live"]),
            (&json!(true), &json!(true))
        );
        let first = &answer["rows"][0][0];
        assert!(
            first["text"].as_str().unwrap().contains("ready"),
            "{answer}"
        );
        assert_eq!(first["fg"], "text", "{answer}");
        // text is text, never markup
        s.prw(&["send", ID, "<b>&</b>"]);
        let typed = runs_with(&server, ID, "got: ");
        assert!(typed.to_string().contains("got: <b>&</b>"), "{typed}");
    }

    #[test]
    fn a_session_nothing_knows_has_no_screen() {
        let s = Sandbox::new(env!("CARGO_BIN_EXE_prw"));
        let server = Server::start(&s, &[]);
        let answer = card(&server, "nobody");
        assert_eq!(answer.code, 404, "{}", answer.body);
        assert!(answer.body.contains("No screen for this session."));
        // an id that is not a session's name never reaches the sockets
        assert_eq!(card(&server, "a..b%2Fc").code, 404);
        // the window's address says the same, as JSON
        let path = |id: &str| format!("/api/sessions/screen?id={id}&t={}", server.token);
        let window = server.get(&path("nobody"));
        assert_eq!(window.code, 404, "{}", window.body);
        assert_eq!(
            window.json(),
            json!({"ok": false, "message": "No screen for this session."})
        );
        assert_eq!(server.get(&path("a..b%2Fc")).code, 404);
        assert_eq!(server.get(&path("")).code, 404);
    }

    #[test]
    fn the_phone_gets_the_card_and_no_way_to_type() {
        let s = Sandbox::new(env!("CARGO_BIN_EXE_prw"));
        host(&s, ID);
        let _cleanup = Cleanup(&s);
        let network = s.state().join("network.json");
        std::fs::write(
            &network,
            r#"{"ip": "::1", "cidr": "::1/128", "kind": "Wi-Fi", "local_name": ""}"#,
        )
        .unwrap();
        let net = network.to_string_lossy().into_owned();
        let env = [
            ("PRW_NETWORK", net.as_str()),
            ("PRW_PHONE_CLIENTS", "::1/128"),
            ("PRW_PHONE_EVERY", "0.2"),
        ];
        let server = Server::start(&s, &env);
        let on = server.api("POST", "/api/phone", &json!({"on": true}));
        assert_eq!(on.code, 200, "{}", on.body);

        let to = format!("[::1]:{}", server.port);
        let path = format!("/session/{ID}/screen?t={}", server.token);
        let phone = |method: &str, path: &str| {
            request(&to, &to, method, path, &[("HX-Request", "true")], "")
        };
        card_with(&server, ID, "ready");
        let seen = phone("GET", &path);
        assert_eq!(seen.code, 200, "{}", seen.body);
        assert!(seen.body.contains("ready"), "the screen: {}", seen.body);

        // nothing in it takes a key, and no address takes one from the phone
        for typing in [
            "<input",
            "<textarea",
            "contenteditable",
            "hx-post",
            "tabindex",
        ] {
            assert!(!seen.body.contains(typing), "{typing} in the card");
        }
        let post = phone("POST", &path);
        assert_eq!(post.code, 403, "the phone posts nothing: {}", post.body);
        let own = server.api("POST", &format!("/session/{ID}/screen"), &json!({}));
        assert_eq!(own.code, 405, "the card takes no post, even here");
        let open = format!("/api/terminal/open?t={}", server.token);
        assert_eq!(phone("POST", &open).code, 403, "no terminal from the phone");
    }
}

mod session_skills {
    //! The session-only skills (pr-check, pr-conflict, pr-fix, pr-implement) load only in the sessions PR Watch starts: a
    //! session of a kind that uses one gets the plugin folder of them on its command line, a review gets none.
    use crate::common;

    use common::{World, CONFIG};

    fn plugin_dir(w: &World, tag: &str) -> Option<String> {
        let launched = w.launched(tag);
        let args = launched["args"].as_array().unwrap();
        args.iter()
            .position(|arg| arg == "--plugin-dir")
            .map(|at| args[at + 1].as_str().unwrap().to_string())
    }

    #[test]
    fn a_session_of_a_kind_that_uses_a_session_only_skill_gets_the_plugin_folder() {
        let w = World::new(CONFIG);
        let folder = w.folder("orders-121");
        let at = folder.to_str().unwrap();
        let plugin = w.s.state().join("session-skills");

        // not installed yet: the launch fails loud and starts no session
        std::fs::remove_dir_all(&plugin).unwrap();
        let run = w.run(
            &[],
            "",
            &[
                "sessions", "start", "fix", "--repo", "orders", "--pr", "121", "--folder", at,
            ],
        );
        assert_ne!(run.code, 0);
        assert!(
            run.err.contains("unknown skill prw:prw-pr-fix"),
            "{}",
            run.err
        );
        assert!(!w.log("fix-none").exists(), "no session started");

        w.install_session_skills();
        for (tag, kind, id) in [("fix", "fix", "125"), ("conflict", "conflict", "122")] {
            w.start(tag, kind, &["--repo", "orders", "--pr", id, "--folder", at]);
            assert_eq!(
                plugin_dir(&w, tag).as_deref(),
                Some(plugin.to_str().unwrap()),
                "{kind}"
            );
            let args = w.launched(tag)["args"].clone();
            let prompt = args.as_array().unwrap().last().unwrap().to_string();
            assert!(
                prompt.contains(&format!("Use the prw:prw-pr-{kind} skill")),
                "{prompt}"
            );
        }
        w.start(
            "review",
            "review",
            &["--repo", "orders", "--pr", "123", "--folder", at],
        );
        assert_eq!(
            plugin_dir(&w, "review"),
            None,
            "a review uses none of the four"
        );
    }
}

mod session_surface {
    //! The command surface running sessions call. An update installs while sessions work, and they go on calling the new
    //! `prw`; so a word or a flag a session was told to use never goes away and never changes its form unnoticed.
    //! `shapes/session_surface.txt` records, one line each, every word `prw guard words <kind>` lists for a kind (with the
    //! flags its text names) and every `prw ...` form the shipped prompts and skills name. A line whose word is gone, or
    //! whose word or flag no longer parses, fails the test. A new word is fine: add it to the fixture with
    //! `PRW_SURFACE_WRITE=1 cargo nextest run -p prw -E 'test(session_surface)'`. Taking one away is a decision: edit the
    //! fixture by hand, and the sessions that still call it get the answer "not a word of prw".
    use std::fs;
    use std::path::{Path, PathBuf};

    use serde_json::json;
    use testkit::Sandbox;

    use crate::common::PRW;

    const KINDS: [&str; 8] = [
        "review", "fix", "conflict", "check", "plan", "build", "chat", "watch",
    ];
    const FIXTURE: &str = "tests/testsuite/shapes/session_surface.txt";
    const SOURCES: &str = "prompts and skills";

    /// One line of the fixture: where it was named, the words after `prw`, the flags they carry.
    #[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
    struct Entry {
        source: String,
        words: Vec<String>,
        flags: Vec<String>,
    }

    impl Entry {
        fn line(&self) -> String {
            let mut parts = vec![self.source.replace(' ', "-"), "prw".to_string()];
            parts.extend(self.words.iter().cloned());
            parts.extend(self.flags.iter().cloned());
            parts.join(" ")
        }

        fn parse(line: &str) -> Entry {
            let mut tokens = line.split_whitespace();
            let source = tokens.next().unwrap_or_default().to_string();
            assert_eq!(tokens.next(), Some("prw"), "a fixture line: {line}");
            let (flags, words): (Vec<&str>, Vec<&str>) =
                tokens.partition(|token| token.starts_with("--"));
            Entry {
                source,
                words: words.into_iter().map(String::from).collect(),
                flags: flags.into_iter().map(String::from).collect(),
            }
        }
    }

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn flags_in(text: &str) -> Vec<String> {
        let mut found: Vec<String> = text
            .split(|c: char| !(c.is_ascii_lowercase() || c == '-'))
            .filter(|token| token.starts_with("--") && token.len() > 2 && !token.ends_with('-'))
            .map(String::from)
            .collect();
        found.sort();
        found.dedup();
        found
    }

    /// Every word of every kind's table, with the flags its text names.
    fn tables(s: &Sandbox) -> Vec<Entry> {
        let mut found = Vec::new();
        for kind in KINDS {
            let table = s.prw(&["guard", "words", kind, "--json"]).json();
            for word in table["words"].as_array().expect("words") {
                let name = word["name"].as_str().expect("a name");
                let says = word["says"].as_str().unwrap_or_default();
                for form in word["forms"].as_array().expect("forms") {
                    let mut words = vec![name.to_string()];
                    words.extend(
                        form.as_str()
                            .filter(|form| !form.is_empty())
                            .map(String::from),
                    );
                    found.push(Entry {
                        source: kind.into(),
                        words,
                        flags: flags_in(says),
                    });
                }
            }
        }
        found
    }

    /// The `prw ...` forms in the backticks of `text`: up to two plain words, and every flag of the form.
    fn forms_in(text: &str) -> Vec<Entry> {
        let joined = text
            .split("\\\n")
            .enumerate()
            .map(|(at, piece)| if at == 0 { piece } else { piece.trim_start() })
            .collect::<String>()
            .replace("\\\"", "\"");
        joined
            .split('`')
            .skip(1)
            .step_by(2)
            .filter_map(|span| span.strip_prefix("prw "))
            .filter_map(|rest| {
                let plain = |token: &&str| {
                    token.starts_with(|c: char| c.is_ascii_lowercase())
                        && token.chars().all(|c| c.is_ascii_lowercase() || c == '-')
                };
                let words: Vec<String> = rest
                    .split_whitespace()
                    .take_while(plain)
                    .take(2)
                    .map(String::from)
                    .collect();
                (!words.is_empty()).then(|| Entry {
                    source: SOURCES.into(),
                    words,
                    flags: flags_in(rest),
                })
            })
            .collect()
    }

    fn files(dir: &Path, extension: &str, into: &mut Vec<PathBuf>) {
        let Ok(read) = fs::read_dir(dir) else { return };
        for entry in read.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if path.file_name().is_some_and(|name| name != "tests") {
                    files(&path, extension, into);
                }
            } else if path.extension().is_some_and(|got| got == extension) {
                into.push(path);
            }
        }
    }

    /// The forms the shipped skills and the prompts built in the Rust sources name.
    fn named(s: &Sandbox) -> Vec<Entry> {
        let (mut skills, mut sources) = (Vec::new(), Vec::new());
        files(&root().join("skills-prw"), "md", &mut skills);
        files(&root().join("crates/features"), "rs", &mut sources);
        files(&root().join("crates/core"), "rs", &mut sources);
        let mut found = Vec::new();
        for path in skills.iter().chain(&sources) {
            let text = fs::read_to_string(path).unwrap_or_default();
            let shipped = text.split("#[cfg(test)]").next().unwrap_or_default();
            let code: String = shipped
                .lines()
                .filter(|line| !line.trim_start().starts_with("//"))
                .collect::<Vec<_>>()
                .join("\n");
            found.extend(forms_in(&code));
        }
        // a form in a message about something else (`prw serve`) is no word a session was told to call
        found.retain(|entry| s.prw(&[entry.words[0].as_str(), "--help"]).code == 0);
        found
    }

    fn current(s: &Sandbox) -> Vec<Entry> {
        let mut all = tables(s);
        all.extend(named(s));
        all.sort();
        all.dedup();
        all
    }

    /// What a word needs after it for the guard to judge it as a session would call it.
    fn operand(words: &[String]) -> &'static str {
        match words.iter().map(String::as_str).collect::<Vec<_>>()[..] {
            ["jira", ..] => " PRJ-1",
            ["sessions", ..] => " 0123abcd list",
            ["read", "job"] => " orders 1 /tmp/claude-1/-p/s1/scratchpad/x.log",
            _ => "",
        }
    }

    /// What no longer holds of `entries`: the line, and why.
    fn broken(s: &Sandbox, entries: &[Entry]) -> Vec<String> {
        let work = s.home().join("work");
        fs::create_dir_all(&work).expect("a worktree");
        let folder = work.to_string_lossy().into_owned();
        let mut gone = Vec::new();
        for entry in entries {
            let mut call: Vec<&str> = entry.words.iter().map(String::as_str).collect();
            for flag in &entry.flags {
                call.extend([flag.as_str(), "x"]);
            }
            call.push("--help");
            let help = s.prw(&call);
            if help.code != 0 {
                gone.push(format!("{}: {}", entry.line(), help.err.trim()));
            }
            if KINDS.contains(&entry.source.as_str()) {
                let limits =
                    json!({"kind": entry.source, "folders": [folder], "jira_keys": ["PRJ-1"]})
                        .to_string();
                let command = format!("prw {}{}", entry.words.join(" "), operand(&entry.words));
                let hook = json!({"tool_name": "Bash", "tool_input": {"command": command}, "cwd": folder, "session_id": "s1"});
                let run = s.prw_with(&[], &hook.to_string(), &["guard", &limits]);
                if run.code != 0 {
                    gone.push(format!(
                        "{}: the guard of a {} session refuses it: {}",
                        entry.line(),
                        entry.source,
                        run.err.trim()
                    ));
                }
            }
        }
        gone
    }

    const HOW: &str = "Running sessions still call the word they were told, also after an update. If taking it away is meant, \
delete its line from tests/testsuite/shapes/session_surface.txt and say so in the commit.";

    fn fixture() -> Vec<Entry> {
        let text = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURE))
            .unwrap_or_default();
        text.lines()
            .filter(|line| !line.trim().is_empty())
            .map(Entry::parse)
            .collect()
    }

    #[test]
    fn session_surface_keeps_every_word_and_flag_a_running_session_may_call() {
        let s = Sandbox::new(PRW);
        if std::env::var("PRW_SURFACE_WRITE").is_ok() {
            // only a form that holds now is recorded: one that does not (a skill naming a flag prw lacks) is a bug to fix
            let holds: Vec<Entry> = current(&s)
                .into_iter()
                .filter(|entry| broken(&s, std::slice::from_ref(entry)).is_empty())
                .collect();
            let mut lines: Vec<String> = fixture().iter().chain(&holds).map(Entry::line).collect();
            lines.sort();
            lines.dedup();
            fs::write(
                Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURE),
                lines.join("\n") + "\n",
            )
            .expect("the fixture");
        }
        let recorded = fixture();
        assert!(
            recorded.len() > 100,
            "the fixture holds the surface: {} lines",
            recorded.len()
        );
        let gone = broken(&s, &recorded);
        assert!(gone.is_empty(), "{HOW}\n{}", gone.join("\n"));
    }

    #[test]
    fn session_surface_fails_on_a_word_removed_from_a_scratch_copy() {
        let s = Sandbox::new(PRW);
        let mut scratch = fixture();
        scratch.push(Entry::parse("fix prw a-word-the-release-removed"));
        scratch.push(Entry::parse("fix prw ack --a-flag-the-release-removed"));
        let gone = broken(&s, &scratch);
        assert_eq!(
            gone.len(),
            3,
            "the removed word (twice: no word, no guard entry) and the removed flag: {gone:?}"
        );
        assert!(
            gone.iter()
                .any(|line| line.contains("a-word-the-release-removed")),
            "{gone:?}"
        );
        assert!(
            gone.iter()
                .any(|line| line.contains("--a-flag-the-release-removed")),
            "{gone:?}"
        );
    }
}

mod session_ticket_folder {
    //! A session on a ticket (plan or build) gets the ticket's `$WORK` folder with `--add-dir`: Claude Code refuses a
    //! command on a path outside the session's folders in don't-ask mode, and the first step lists `$WORK`. A launch with
    //! no ticket gets none. A plan or build prompt also says a refused command is one command, not a shut shell.
    use crate::common;

    use common::{World, CONFIG};

    fn add_dirs(w: &World, tag: &str) -> Vec<String> {
        let launched = w.launched(tag);
        let args = launched["args"].as_array().unwrap();
        args.iter()
            .enumerate()
            .filter(|(_, arg)| *arg == "--add-dir")
            .map(|(at, _)| args[at + 1].as_str().unwrap().to_string())
            .collect()
    }

    fn prompt(w: &World, tag: &str) -> String {
        let launched = w.launched(tag);
        let last = launched["args"].as_array().unwrap().last().unwrap().clone();
        last.as_str().unwrap().to_string()
    }

    const REFUSED: &str = "A refused shell command is one command, not a shut shell.";

    #[test]
    fn a_plan_or_build_session_gets_its_tickets_work_folder_and_a_review_or_a_launch_without_a_ticket_none(
    ) {
        let w = World::new(CONFIG);
        let folder = w.folder("job");
        let at = folder.to_str().unwrap();
        for (kind, ticket) in [("plan", "PRJ-7"), ("build", "PRJ-8")] {
            let work = w.s.state().join("tickets").join(ticket);
            let flags = ["--repo", "orders", "--ticket", ticket, "--folder", at];
            w.start(kind, kind, &flags);
            assert_eq!(add_dirs(&w, kind), [work.display().to_string()], "{kind}");
            assert!(work.is_dir(), "{kind}: the folder is made at launch");
            // Claude Code asks "Adding a new directory" for each `--add-dir` folder, so it is trusted too.
            let json = std::fs::read_to_string(w.s.home().join(".claude.json")).unwrap();
            let json: serde_json::Value = serde_json::from_str(&json).unwrap();
            let real = work.canonicalize().unwrap();
            for path in [&work, &real] {
                let at = path.to_str().unwrap();
                assert_eq!(
                    json["projects"][at]["hasTrustDialogAccepted"], true,
                    "{kind}: {at}"
                );
            }
            assert!(prompt(&w, kind).contains(REFUSED), "{kind}");
        }

        w.start(
            "review",
            "review",
            &["--repo", "orders", "--pr", "5", "--folder", at],
        );
        assert!(add_dirs(&w, "review").is_empty());
        assert!(!prompt(&w, "review").contains(REFUSED));

        w.start("plan-none", "plan", &["--repo", "orders", "--folder", at]);
        assert!(add_dirs(&w, "plan-none").is_empty());
    }
}

mod session_tool_words {
    //! What a card says a session does right now, end to end: a tool call is shown as the old app's short words ("editing
    //! OutboxPurgeJob.java", "reading the code", "running tests"), never as a path or a command, and a live line that is
    //! too long for a row is cut. `prw` runs as a program with the fake claude; the hook is the one Claude Code runs.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::server::Server;
    use common::World;
    use serde_json::{json, Value};

    const CONFIG: &str = r#"{"repos": [{"repo": "acme/orders", "name": "orders", "auto_review": false}], "me": "me"}"#;
    fn the_id() -> &'static str {
        session_id(Kind::Fix, "PRJ-1", "orders", "121")
    }
    const JAVA: &str = "/Users/me/.pr-watch/checkouts/accounts-171/src/OutboxPurgeJob.java";

    fn fix(w: &World) {
        let folder = w.folder("orders-121");
        let flags = ["--repo", "orders", "--pr", "121", "--ticket", "PRJ-1"];
        let flags = [&flags[..], &["--folder", folder.to_str().unwrap()]].concat();
        assert_eq!(w.start("a", "fix", &flags)["id"], the_id());
    }

    /// The words the card shows for the call `tool` with `input`.
    fn shown(w: &World, tool: &str, input: Value) -> String {
        let hook = json!({"tool_name": tool, "tool_input": input}).to_string();
        let run = w.event("a", the_id(), "tool", &hook);
        assert_eq!(run.code, 0, "{tool} {hook}: {}", run.err);
        w.session(the_id()).unwrap()["tool"]
            .as_str()
            .unwrap()
            .into()
    }

    #[test]
    fn a_tool_call_shows_as_the_old_apps_short_words_and_one_no_row_knows_shows_nothing() {
        let w = World::new(CONFIG);
        fix(&w);
        let cases = [
            // each row of the old table, one case: the first row that holds speaks
            (
                "Bash",
                json!({"command": "python3 bin/buildwait.py --limit 600"}),
                "waits for a build slot",
            ),
            (
                "Bash",
                json!({"command": "git push origin HEAD"}),
                "pushing",
            ),
            (
                "Bash",
                json!({"command": "git -C /x -c a=b rebase main"}),
                "rebasing",
            ),
            (
                "Bash",
                json!({"command": "cargo test -p prw"}),
                "running tests",
            ),
            (
                "Edit",
                json!({"file_path": JAVA}),
                "editing OutboxPurgeJob.java",
            ),
            (
                "Write",
                json!({"file_path": "/a/b/notes.md"}),
                "editing notes.md",
            ),
            (
                "MultiEdit",
                json!({"file_path": "/a/b/lib.rs"}),
                "editing lib.rs",
            ),
            (
                "NotebookEdit",
                json!({"notebook_path": "/a/b/c.ipynb"}),
                "editing c.ipynb",
            ),
            ("Read", json!({"file_path": JAVA}), "reading the code"),
            ("Grep", json!({"pattern": "Outbox"}), "reading the code"),
            ("Glob", json!({"pattern": "**/*.java"}), "reading the code"),
            (
                "Agent",
                json!({"prompt": "Find where the card is drawn"}),
                "waiting for a helper: Find where the card is drawn",
            ),
            // the parts of a command line, and the variables set before a command
            (
                "Bash",
                json!({"command": "echo go && A=1 B=x mvn -q test"}),
                "running tests",
            ),
            (
                "Bash",
                json!({"command": "ls | cargo build"}),
                "running tests",
            ),
            ("Edit", json!({}), "editing a file"),
            // the call's own description comes first; a call no row knows shows nothing, not its command or its path
            (
                "Bash",
                json!({"command": "cargo test", "description": "Run the tests"}),
                "Run the tests",
            ),
            ("Bash", json!({"command": "cat /etc/hosts"}), ""),
            ("Bash", json!({"command": "git status"}), ""),
            ("Agent", json!({}), ""),
            ("WebFetch", json!({"url": "https://example.com/a"}), ""),
        ];
        for (tool, input, words) in cases {
            assert_eq!(shown(&w, tool, input.clone()), words, "{tool} {input}");
        }
    }

    #[test]
    fn a_live_line_longer_than_a_row_is_cut_at_about_60_characters_with_dots() {
        let w = World::new(CONFIG);
        fix(&w);
        let long = "x".repeat(160);
        let said = json!({"last_assistant_message": long}).to_string();
        assert_eq!(w.event("a", the_id(), "stop", &said).code, 0);
        shown(&w, "Bash", json!({"command": "ls", "description": long}));
        // the card of the PR: a live line for the session working on it
        w.run(
            &[],
            &json!({"pictures": [{"key": "orders#121", "mine": true, "head": "h1", "base": "main",
            "title": "Fix the name", "author": "me"}]})
            .to_string(),
            &["state", "pictures", "--json"],
        );
        let server = Server::start(&w.s, &[]);
        let state = server.api("GET", "/api/status", &json!({})).json();
        let card = state["myPrs"][0]["live"][0].clone();
        for field in ["doing", "now"] {
            let text = card[field].as_str().unwrap();
            assert!(
                text.ends_with('…') && (60..=61).contains(&text.chars().count()),
                "{field}: {text}"
            );
        }
        // a line that fits stays whole
        shown(&w, "Edit", json!({"file_path": JAVA}));
        let state = server.api("GET", "/api/status", &json!({})).json();
        assert_eq!(
            state["myPrs"][0]["live"][0]["now"],
            "editing OutboxPurgeJob.java"
        );
        server.stop();
    }
}

mod session_watch {
    //! The words of the judge PR Watch wakes for a stuck session (`prw watch`), end to end with the fake claude: `log` prints
    //! the watch log and the last calls, `note` leaves the session and says why in the log, `close` ends it.
    use crate::common;

    use common::reviewsworld::{card, check, github, serve, status, CONFIG, T1};
    use common::World;

    fn fix_session(w: &World) -> String {
        let at = w.folder("fix");
        let said = w.start(
            "fix",
            "fix",
            &[
                "--repo",
                "orders",
                "--folder",
                at.to_str().unwrap(),
                "--pr",
                "201",
            ],
        );
        assert_eq!(said["result"], "started", "{said}");
        said["id"].as_str().unwrap().to_string()
    }

    #[test]
    fn the_judge_reads_the_log_leaves_the_session_with_a_why_and_closes_one() {
        let w = World::new(CONFIG);
        let id = fix_session(&w);

        let note = w.run(&[], "", &["watch", "note", &id, "a", "long", "build"]);
        assert_eq!(note.code, 0, "{}", note.err);
        let log = w.run(&[], "", &["watch", "log", &id]);
        assert_eq!(log.code, 0, "{}", log.err);
        assert!(log.out.contains("Watch log:"), "{}", log.out);
        assert!(log.out.contains("left alone: a long build"), "{}", log.out);
        assert!(log.out.contains("Last calls:"), "{}", log.out);

        let close = w.run(&[], "", &["watch", "close", &id, "nothing", "moves"]);
        assert_eq!(close.code, 0, "{}", close.err);
        assert_eq!(w.state_of(&id), "ended");
        let again = w.run(&[], "", &["watch", "note", &id, "x"]);
        assert_ne!(again.code, 0, "an ended session is no one to look at");
    }

    /// A build resumes its plan's conversation: the file holds the plan's calls, made before the build's start.
    #[test]
    fn the_watch_log_lists_only_the_calls_since_the_start() {
        let w = World::new(CONFIG);
        *w.now.borrow_mut() = "2026-11-02T09:00:00Z".into();
        let id = fix_session(&w);
        let claude = w.session(&id).unwrap()["claude"]
            .as_str()
            .unwrap()
            .to_string();
        let hour_before = "2026-11-02T08:00:00Z";
        w.plant_log(
            &claude,
            &[
                serde_json::json!({"type": "assistant", "timestamp": hour_before, "message": {"content": [
                    {"type": "tool_use", "id": "p", "name": "Bash", "input": {"command": "prw step PRJ-1 planned"}}]}}),
                serde_json::json!({"type": "user", "timestamp": hour_before, "message": {"content": [
                    {"type": "tool_result", "tool_use_id": "p", "is_error": false, "content": "planned"}]}}),
            ],
        );

        let log = w.run(&[], "", &["watch", "log", &id]);
        assert_eq!(log.code, 0, "{}", log.err);
        assert!(
            log.out.contains("no call since its start at"),
            "{}",
            log.out
        );
        assert!(!log.out.contains("prw step PRJ-1 planned"), "{}", log.out);
    }

    #[test]
    fn a_watch_session_may_run_only_the_watch_word() {
        let w = World::new(CONFIG);
        let table = w.s.prw(&["guard", "words", "watch", "--json"]).json();
        let names: Vec<&str> = table["words"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|word| word["name"].as_str())
            .collect();
        assert_eq!(names, ["watch"]);
    }

    /// The newest line shows grey under the session's row on its card (dashboard/ui/minemove/minemove.js reads `watch` of
    /// the card's live line) and all its lines in the Sessions sheet (dashboard/ui/sessions/sessions.js reads `watchlog`).
    #[test]
    fn the_card_and_the_sessions_sheet_carry_the_watch_log() {
        let w = World::new(CONFIG);
        github(&w);
        check(&w, T1);
        let id = fix_session(&w);
        let said = w.run(&[], "", &["watch", "note", &id, "a", "long", "build"]);
        assert_eq!(said.code, 0, "{}", said.err);

        let server = serve(&w, T1);
        let live = card(&status(&server), 201)["live"].clone();
        let sheet = server
            .api("GET", "/api/sessions", &serde_json::json!({}))
            .json();
        server.stop();
        let watch = live[0]["watch"].as_str().unwrap_or_default();
        assert!(watch.contains("left alone: a long build"), "{live}");
        let row = sheet["rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["id"] == id.as_str());
        let lines = row.map_or(&serde_json::Value::Null, |row| &row["watchlog"]);
        assert_eq!(lines.as_array().map(Vec::len), Some(1), "{sheet}");
    }
}

mod jobs {
    //! Sessions in prw, part 3 end to end: `prw sessions start` starts a session for an owner's job, in a host, with its
    //! kind's prompt, model, guard and environment; one record per session in pr-watch.db keeps who owns it. The program
    //! in the host is the testkit's fake tty, installed as `claude`; the fake docker answers the current context.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use std::path::Path;

    use common::{flag, wait, World, CONFIG, DOCKER};
    use serde_json::Value;

    #[test]
    fn a_prs_job_starts_one_session_with_its_kinds_setup_and_messages_reach_its_pr() {
        let w = World::new(CONFIG);
        let folder = w.folder("orders-121");
        let at = folder.to_str().unwrap();

        // A fix job on #121: one session in a host, named by its job, its record naming the PR.
        let fix = w.start(
            "fix121",
            "fix",
            &[
                "--repo", "orders", "--pr", "121", "--ticket", "PRJ-1", "--folder", at,
            ],
        );
        assert_eq!(fix["version"], 1);
        assert_eq!(fix["result"], "started");
        assert_eq!(fix["id"], session_id(Kind::Fix, "PRJ-1", "orders", "121"));
        let listed = w
            .session(session_id(Kind::Fix, "PRJ-1", "orders", "121"))
            .expect("it runs in a host");
        assert_eq!(listed["pr"], "orders#121");
        assert_eq!(listed["job"], "fix");
        assert_eq!(listed["kind"], "fix");
        assert_eq!(listed["key"], "PRJ-1");
        assert_eq!(listed["state"], "working");
        let claude_id = listed["claude"].as_str().unwrap();
        assert_eq!(claude_id.len(), 36, "Claude's own session id");

        // Its program: the kind's model and effort, its prompt with the kind's words, the guard as PreToolUse, the
        // attribution off, in its folder, with the current docker context.
        let launched = w.launched("fix121");
        let args = launched["args"].as_array().unwrap();
        assert_eq!(flag(args, "--session-id"), claude_id);
        assert_eq!(flag(args, "--model"), "sonnet");
        assert_eq!(flag(args, "--effort"), "high");
        let prompt = args.last().unwrap().as_str().unwrap();
        assert!(prompt.contains("pr-fix"), "the skill it uses: {prompt}");
        assert!(prompt.contains("orders#121"), "{prompt}");
        let words = w.s.prw(&["guard", "words", "fix"]).out;
        assert!(prompt.contains(&words), "the kind's whole words block");
        let settings: Value = serde_json::from_str(flag(args, "--settings")).unwrap();
        let hook = settings["hooks"]["PreToolUse"][0]["hooks"][0]["command"]
            .as_str()
            .unwrap();
        assert!(hook.contains(" guard '{"), "the guard: {hook}");
        assert!(hook.contains(r#""kind":"fix""#), "{hook}");
        assert!(hook.contains(at), "its folder is in the limits: {hook}");
        assert_eq!(settings["attribution"]["commit"], "");
        assert_eq!(settings["attribution"]["pr"], "");
        let allowed = settings["permissions"]["allow"].to_string();
        assert!(allowed.contains("Bash(prw fixes-staged:*)"), "{allowed}");
        assert_eq!(
            Path::new(launched["cwd"].as_str().unwrap())
                .canonicalize()
                .unwrap(),
            folder.canonicalize().unwrap()
        );
        assert_eq!(launched["env"]["DOCKER_HOST"], DOCKER);
        let own = launched["env"]["DOCKER_CONFIG"].as_str().unwrap();
        assert!(
            own.starts_with(w.s.state().to_str().unwrap()),
            "its own docker config: {own}"
        );
        let made = std::fs::read_to_string(Path::new(own).join("config.json")).unwrap();
        assert!(
            !made.contains("currentContext") && !made.contains("desktop"),
            "{made}"
        );
        assert_eq!(
            launched["env"]["PR_WATCH_BACKGROUND"],
            session_id(Kind::Fix, "PRJ-1", "orders", "121")
        );

        // The folder is trusted, so no dialog waits.
        let claude_json = std::fs::read_to_string(w.s.home().join(".claude.json")).unwrap();
        let claude_json: Value = serde_json::from_str(&claude_json).unwrap();
        assert_eq!(claude_json["projects"][at]["hasTrustDialogAccepted"], true);

        // A second job on the same PR starts none.
        let again = w.start(
            "check121",
            "check",
            &["--repo", "orders", "--pr", "121", "--folder", at],
        );
        assert_eq!(again["result"], "has");
        assert_eq!(again["id"], session_id(Kind::Fix, "PRJ-1", "orders", "121"));
        assert_eq!(w.sessions().len(), 1);

        // A message for #121 reaches the session whose record holds #121, not the one of #120.
        let other = w.folder("orders-120");
        let first = w.start(
            "fix120",
            "fix",
            &[
                "--repo",
                "orders",
                "--pr",
                "120",
                "--ticket",
                "PRJ-1",
                "--folder",
                other.to_str().unwrap(),
            ],
        );
        assert_eq!(
            first["id"],
            session_id(Kind::Fix, "PRJ-1", "orders", "120"),
            "the same ticket, another PR: its own session"
        );
        let told = w.s.prw(&["sessions", "tell", "orders#121", "go on"]);
        assert_eq!(told.code, 0, "{}", told.err);
        assert!(wait(
            || std::fs::read_to_string(w.log("fix121")).is_ok_and(|text| text.contains("go on"))
        ));
        assert!(
            !w.log("fix120").exists()
                || !std::fs::read_to_string(w.log("fix120"))
                    .unwrap()
                    .contains("go on")
        );
        let nobody = w.s.prw(&["sessions", "tell", "orders#999", "hello"]);
        assert_eq!(nobody.code, 1);

        // A subtask's start leaves its story's record as it is; a second start on the story starts none.
        let story = w.start(
            "plan10",
            "plan",
            &["--repo", "orders", "--ticket", "PRJ-10", "--folder", at],
        );
        assert_eq!(story["result"], "started");
        let before = w
            .session(session_id(Kind::Plan, "PRJ-10", "orders", ""))
            .unwrap();
        let subtask = w.start(
            "plan11",
            "plan",
            &["--repo", "orders", "--ticket", "PRJ-11", "--folder", at],
        );
        assert_eq!(subtask["result"], "started");
        assert_eq!(
            subtask["id"],
            session_id(Kind::Plan, "PRJ-11", "orders", "")
        );
        assert_eq!(
            w.session(session_id(Kind::Plan, "PRJ-10", "orders", ""))
                .unwrap(),
            before
        );
        let twice = w.start(
            "plan10b",
            "plan",
            &["--repo", "orders", "--ticket", "PRJ-10", "--folder", at],
        );
        assert_eq!(twice["result"], "has");
        assert_eq!(twice["id"], session_id(Kind::Plan, "PRJ-10", "orders", ""));
    }

    #[test]
    fn no_number_of_live_sessions_holds_a_job_back() {
        // an old config that still says `max_sessions` limits nothing
        let w = World::new(&CONFIG.replacen('{', r#"{"max_sessions": 2,"#, 1));
        let at = w.folder("any");
        let at = at.to_str().unwrap();
        for pr in 1..=6 {
            let one = w.start(
                &format!("c{pr}"),
                "fix",
                &["--repo", "orders", "--pr", &pr.to_string(), "--folder", at],
            );
            assert_eq!(one["result"], "started", "job {pr}");
        }
        assert_eq!(w.sessions().len(), 6);
    }
}

mod word_checks_first {
    //! A word of a ticket's session, of a review session or of the judge is parsed in prw-core, and its owner still runs
    //! its own checks first: the db opens, a ticket you are on stops `step`, a review word names a repo it does not
    //! watch, a PR that is none and a missing session, and the judge looks only at its own session. Only then comes the
    //! line of a wrong shape. A word of the review's plan is a review word, and says its line last too. The working
    //! hours, the reference repos and the ticket board have no check of their own, so they say it at once. A word of a
    //! chat's session checks that its chat is open and its own, and a Ticket chat is asked about a word of the draft, before
    //! the line of a wrong shape. `prw` runs as a program.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::chatworld::{open, open_started, serve_at};
    use common::reviewsworld;
    use common::ticketworld::{say, setup, ticket, T0};
    use common::{wait, World};
    use serde_json::json;
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
    fn session_name() -> (&'static str, &'static str) {
        (
            "PR_WATCH_BACKGROUND",
            session_id(Kind::Review, "ORD-5", "orders", "168"),
        )
    }

    #[test]
    fn a_ticket_you_are_on_stops_a_step_before_the_line_of_its_wrong_shape() {
        let s = Sandbox::new(common::PRW);
        s.config(CONFIG);
        let wrong = [&["step", "ORD-5"][..], &["question", "ORD-5", "more"]];
        for words in wrong {
            let run = s.prw(words);
            assert_eq!(run.code, 2, "{words:?}: {}", run.err);
            assert!(run.err.contains("usage: prw claim-ticket"), "{}", run.err);
        }
        let claim = s.prw(&["claim-ticket", "ORD-5"]);
        assert_eq!(claim.code, 0, "{}", claim.err);
        for words in wrong {
            let run = s.prw(words);
            assert_eq!(run.code, 3, "{words:?}: {}", run.err);
            assert!(!run.err.contains("usage:"), "{words:?}: {}", run.err);
        }
        // a word with no ticket to check says its line at once
        let run = s.prw(&["step"]);
        assert_eq!(run.code, 2, "{}", run.err);
    }

    #[test]
    fn a_review_word_checks_its_repo_its_pr_and_its_session_before_the_line_of_its_wrong_shape() {
        let s = Sandbox::new(common::PRW);
        s.config(CONFIG);
        for (words, code, line) in [
            (
                &["review", "claim", "billing", "x", "more"][..],
                1,
                "billing is not a repo prw watches",
            ),
            (
                &["review", "claim", "orders", "x", "more"],
                1,
                "x is not a PR number",
            ),
            (
                &["review", "claim", "orders", "7", "more"],
                2,
                "this word runs inside a review session",
            ),
            (
                &["review", "claim"],
                2,
                "that is not how prw review is written",
            ),
        ] {
            let run = s.prw(words);
            assert_eq!(run.code, code, "{words:?}: {}", run.err);
            assert!(run.err.contains(line), "{words:?}: {}", run.err);
        }
        let run = s.prw_with(
            &[session_name()],
            "",
            &["review", "claim", "orders", "7", "more"],
        );
        assert_eq!(run.code, 2, "{}", run.err);
        assert!(
            run.err
                .contains("that is not how prw review claim is written"),
            "{}",
            run.err
        );
    }

    #[test]
    fn the_judge_is_checked_against_its_session_before_the_line_of_a_wrong_shape() {
        let w = World::new(reviewsworld::CONFIG);
        let said = w.start("judge", "watch", &["--ticket", "0a1b2c3d"]);
        let judge = said["id"].as_str().expect("the judge's id").to_string();
        let as_judge = |words: &[&str]| w.run(&[("PR_WATCH_BACKGROUND", &judge)], "", words);
        let other = as_judge(&["watch", "stop", "9f8e7d6c"]);
        assert_eq!(other.code, 2, "{}", other.err);
        assert!(
            other
                .err
                .contains("was started to look at 0a1b2c3d, not 9f8e7d6c"),
            "{}",
            other.err
        );
        let own = as_judge(&["watch", "stop", "0a1b2c3d"]);
        assert_eq!(own.code, 2, "{}", own.err);
        assert!(
            own.err.contains("prw watch log <session or key>"),
            "{}",
            own.err
        );
    }

    #[test]
    fn a_db_that_does_not_open_is_said_before_the_line_of_a_wrong_shape() {
        let s = Sandbox::new(common::PRW);
        s.config(CONFIG);
        std::fs::create_dir_all(s.state().join("pr-watch.db")).expect("a folder where the db goes");
        for words in [
            &["step"][..],
            &["review", "claim"],
            &["watch"],
            &["state", "move"],
            &["state", "done"],
        ] {
            let run = s.prw(words);
            assert_eq!(run.code, 2, "{words:?}: {}", run.err);
            assert!(
                !run.err.contains("usage:") && !run.err.contains("prw watch log"),
                "{words:?}: {}",
                run.err
            );
            assert!(!run.err.contains("is written"), "{words:?}: {}", run.err);
        }
    }

    #[test]
    fn a_word_of_the_plan_checks_its_repo_its_pr_and_its_session_before_the_line_of_its_wrong_shape(
    ) {
        let s = Sandbox::new(common::PRW);
        s.config(CONFIG);
        for (words, code, line) in [
            (
                &["review", "limit", "billing", "x"][..],
                1,
                "billing is not a repo prw watches",
            ),
            (
                &["review", "limit", "orders", "x"],
                1,
                "x is not a PR number",
            ),
            (
                &["review", "limit", "orders", "7"],
                2,
                "this word runs inside a review session",
            ),
        ] {
            let run = s.prw(words);
            assert_eq!(run.code, code, "{words:?}: {}", run.err);
            assert!(run.err.contains(line), "{words:?}: {}", run.err);
        }
        for (words, line) in [
        (
            &["review", "limit", "orders", "7"][..],
            "that is not how prw review limit is written: prw review ask <repo> <pr> <source> <question>",
        ),
        (
            &["review", "answer", "orders", "7", "one", "yes", "It does."],
            "one is not a number: prw review ask",
        ),
        (
            &["review", "answer", "orders", "7", "4", "yes", "It does."],
            "no question 4: prw review ask",
        ),
    ] {
        let run = s.prw_with(&[session_name()], "", words);
        assert_eq!(run.code, 2, "{words:?}: {}", run.err);
        assert!(run.err.contains(line), "{words:?}: {}", run.err);
    }
    }

    #[test]
    fn the_hours_and_the_reference_repos_say_the_line_of_a_wrong_shape_at_once() {
        let s = Sandbox::new(common::PRW);
        s.config(CONFIG);
        std::fs::create_dir_all(s.state().join("pr-watch.db")).expect("a folder where the db goes");
        for (words, line) in [
            (
                &["auto-review-hours"][..],
                "usage: auto-review-hours <from> <to> | on | off",
            ),
            (
                &["auto-review-hours", "08:00", "19:00", "on"],
                "usage: auto-review-hours <from> <to> | on | off",
            ),
            (
                &["read", "refs"],
                "usage: prw read refs sync | status | ls <repo> [<dir>]",
            ),
            (
                &["read", "refs", "diff", "arch", "abc1234", "docs"],
                "usage: prw read refs sync | status | ls <repo> [<dir>]",
            ),
        ] {
            let run = s.prw(words);
            assert_eq!(run.code, 2, "{words:?}: {}", run.err);
            assert!(run.err.contains(line), "{words:?}: {}", run.err);
        }
        // a time that is none is refused by the settings, not a wrong shape
        let run = s.prw(&["auto-review-hours", "on", "19:00"]);
        assert_eq!(run.code, 1, "{}", run.err);
    }

    const DRAFT_USAGE: &str = "usage: prw ticket-draft <chat> set <field>=<value>...";

    #[test]
    fn a_chat_word_checks_that_its_chat_is_open_before_the_line_of_a_wrong_shape() {
        let s = Sandbox::new(common::PRW);
        s.config(CONFIG);
        for (words, line) in [
            // a call in a count of words its word does not take says its line at once
            (
                &["chat"][..],
                "usage: prw chat <id> say|ask|changed|working",
            ),
            (
                &["chat", "0a1b2c3d", "say", "one", "two"],
                "usage: prw chat <id> say|ask|changed|working",
            ),
            (&["ticket-draft", "0a1b2c3d"], DRAFT_USAGE),
            // a chat that is not open is said before a kind that is no tool and before a word in a wrong shape
            (
                &["chat", "0a1b2c3d", "plan", "the plan"],
                "chat 0a1b2c3d is not open",
            ),
            (
                &["sessions", "0a1b2c3d", "stop"],
                "chat 0a1b2c3d is not open",
            ),
            (
                &["ticket-draft", "0a1b2c3d", "create"],
                "chat 0a1b2c3d is not an open New ticket or Ticket chat",
            ),
        ] {
            let run = s.prw(words);
            assert_eq!(run.code, 2, "{words:?}: {}", run.err);
            assert!(run.err.contains(line), "{words:?}: {}", run.err);
        }
    }

    #[test]
    fn an_open_chat_says_the_line_of_a_wrong_shape_after_its_own_checks() {
        const ONLY: &str = "the Ticket chat may only edit its own ticket and its subtasks";
        const BODY: &str = "body takes the markdown in one quoted argument, or one file";
        let (w, _jira) = setup(&[ticket("PRJ-2131", "Add the void flag to orders")]);
        let server = serve_at(&w, "chatwords", T0);
        let own = open_started(&server, "Ticket", json!({"key": "PRJ-2131"}));
        assert!(
            wait(|| w.session(session_id(Kind::Chat, &own, "", "")).is_some()),
            "the chat's session"
        );
        let new = open(&server, "New ticket", json!({"about": "retry"}));
        let (mine, drafts, other) = (
            session_id(Kind::Chat, &own, "", ""),
            session_id(Kind::Chat, &new, "", ""),
            session_id(Kind::Plan, "PRJ-2131", "orders", ""),
        );
        let refused = |session: &str, words: &[&str], line: &str| {
            let run = say(&w, (session, "chatwords"), words);
            assert_eq!(run.code, 2, "{words:?}: {}", run.err);
            assert!(run.err.contains(line), "{words:?}: {}", run.err);
        };
        for (session, words, line) in [
            (
                mine,
                &["chat", &own, "plan", "the plan"][..],
                "plan is not a tool of this chat; its tools: say, ask, changed, working",
            ),
            (
                mine,
                &["sessions", &own, "stop"],
                "usage: prw sessions <chat> list",
            ),
            (
                mine,
                &["sessions", &own, "read", "story", "--last", "many"],
                "usage: prw sessions <chat> list",
            ),
            // a Ticket chat is asked about the word first: a ticket that is not its own, nothing being edited, a word
            // it never says
            (mine, &["ticket-draft", &own, "edit", "PRJ-9", "more"], ONLY),
            (mine, &["ticket-draft", &own, "show", "more"], ONLY),
            (mine, &["ticket-draft", &own, "body"], ONLY),
            (mine, &["ticket-draft", &own, "needs", "more"], ONLY),
            // its own ticket with more words after it is the line of the wrong shape
            (
                mine,
                &["ticket-draft", &own, "edit", "PRJ-2131", "more"],
                DRAFT_USAGE,
            ),
            // a New ticket chat says the line of each wrong shape
            (drafts, &["ticket-draft", &new, "show", "more"], DRAFT_USAGE),
            (
                drafts,
                &["ticket-draft", &new, "edit", "prj-2131"],
                DRAFT_USAGE,
            ),
            (drafts, &["ticket-draft", &new, "set"], DRAFT_USAGE),
            (drafts, &["ticket-draft", &new, "create"], DRAFT_USAGE),
            (drafts, &["ticket-draft", &new, "body"], BODY),
            // a session that is not the chat's own is refused before the line of a wrong shape
            (
                other,
                &["sessions", &own, "stop"],
                "own session runs `prw sessions`",
            ),
            (
                other,
                &["ticket-draft", &new, "create"],
                "own session runs `prw ticket-draft`",
            ),
        ] {
            refused(session, words, line);
        }
        server.stop();
    }
}

mod sessions_error_words {
    #[test]
    fn the_sessions_errors_keep_their_words() {
        use prw_sessions::{Error, MessengerError};
        fn said(error: impl ToString) -> String {
            error.to_string()
        }
        assert_eq!(
            said(Error::from(rusqlite::Error::InvalidQuery)),
            format!("pr-watch.db: {}", rusqlite::Error::InvalidQuery)
        );
        assert_eq!(
            said(Error::Io {
                step: "the prw program is not found",
                why: std::io::Error::other("gone")
            }),
            "the prw program is not found: gone"
        );
        assert_eq!(
            said(Error::NotMade {
                folder: "/some/folder".into(),
                why: std::io::Error::other("no room"),
            }),
            "/some/folder cannot be made: no room"
        );
        assert_eq!(said(Error::from(prw_core::wire::refused("kept"))), "kept");
        assert_eq!(
            said(Error::Start(prw_core::session::StartError::Io {
                step: "the host is not copied",
                why: std::io::Error::other("it said")
            })),
            "the host is not copied: it said"
        );
        assert_eq!(
            said(Error::NotAnEvent("nap".into())),
            "nap is not an event: stop, approval, idle, end, tool, status, prompt"
        );
        assert_eq!(said(Error::SayFirst), prw_sessions::now::SAY);
        assert_eq!(said(Error::NoSession("s1".into())), "no session s1 is kept");
        assert_eq!(said(Error::NotKept("s1".into())), "s1 is not kept");
        assert_eq!(
            said(Error::NotLive("s1".into())),
            "s1 is not a live session"
        );
        assert_eq!(said(Error::MineIsNoKind), "mine is no kind of session");
        assert_eq!(
            said(Error::StillRunning("s1".into())),
            "session s1 is still running"
        );
        assert_eq!(said(Error::MineRuns), "your session on it runs already");
        assert_eq!(said(Error::Held("limit".into())), "limit");
        assert_eq!(
            said(MessengerError::NoMessages("s1".into())),
            "s1 takes no session messages"
        );
        assert_eq!(
            said(MessengerError::TimedOut(90)),
            "the send took more than 90 s"
        );
        assert_eq!(said(MessengerError::Said("it said".into())), "it said");
        assert_eq!(
            said(MessengerError::NoVerdict),
            "the messenger said neither SENT nor FAILED"
        );
        assert_eq!(
            String::from(Error::MineRuns),
            "your session on it runs already"
        );
    }
}

mod session_row {
    //! The plain tests of `session_row` that `chrome.rs` held: no browser runs here.
    use crate::common;
    use crate::common::session_id;
    use common::server::Server;
    use common::World;
    use prw_core::session::Kind;
    use serde_json::json;

    const CONFIG: &str =
        r#"{"repos": [{"repo": "acme/orders"}], "me": "me", "session_list": true}"#;

    fn review_id() -> &'static str {
        session_id(Kind::Review, "", "orders", "121")
    }

    fn fix_id() -> &'static str {
        session_id(Kind::Fix, "PRJ-1", "orders", "121")
    }

    #[test]
    fn a_row_opens_and_exports_its_own_session_by_its_id() {
        let w = World::new(CONFIG);
        let (review_folder, fix_folder) = (w.folder("review"), w.folder("fix"));
        let start = |tag: &str, kind: &str, folder: &std::path::Path, ticket: &[&str]| {
            let mut flags = vec![
                "--repo",
                "orders",
                "--pr",
                "121",
                "--folder",
                folder.to_str().unwrap(),
            ];
            flags.extend_from_slice(ticket);
            w.start(tag, kind, &flags)["id"]
                .as_str()
                .unwrap()
                .to_string()
        };
        *w.now.borrow_mut() = "2026-11-05T01:00:00Z".into();
        assert_eq!(start("r", "review", &review_folder, &[]), review_id());
        *w.now.borrow_mut() = "2026-11-05T02:00:00Z".into();
        assert_eq!(
            start("f", "fix", &fix_folder, &["--ticket", "PRJ-1"]),
            fix_id(),
            "the fix began last"
        );
        let claude = w.session(review_id()).unwrap()["claude"]
            .as_str()
            .unwrap()
            .to_string();

        w.plant_turns(review_id());
        let (args, log) = (w.log("row-args"), w.log("row"));
        let server = Server::start(&w.s, &common::tag_env(&args, &log));
        let ask = |session: &str| json!({"repo": "orders", "pr": 121, "session": session});
        let export = |session: &str| server.api("POST", "/api/terminal/export", &ask(session));

        // the review's row: its own id picks the review, though the fix is newer on the same PR
        let exported = export(review_id());
        assert_eq!(exported.code, 200, "{}", exported.body);
        let path = exported.json()["path"].as_str().unwrap().to_string();
        assert!(
            path.contains(&format!("{}-", review_id())) && path.ends_with(".md"),
            "{path}"
        );
        let term = server.stream("/api/terminal/open", &ask(review_id()));
        assert_eq!(
            term.header("x-terminal-session").as_deref(),
            Some(review_id()),
            "{}",
            term.head
        );
        let term = server.stream("/api/terminal/open", &ask(fix_id()));
        assert_eq!(
            term.header("x-terminal-session").as_deref(),
            Some(fix_id()),
            "{}",
            term.head
        );

        // the Claude id (a PR card's closed-session Export, the terminal panel's Export) finds that exact record too, though
        // the fix is newer on the same PR
        let by_claude = export(&claude);
        assert_eq!(by_claude.code, 200, "{}", by_claude.body);
        let path = by_claude.json()["path"].as_str().unwrap().to_string();
        assert!(
            path.contains(&format!("{}-", review_id())) && path.ends_with(".md"),
            "{path}"
        );
        let none = export("no-such-session");
        assert_eq!(none.code, 404, "{}", none.body);
        server.stop();
    }
}

mod session_view {
    //! The plain tests of `session_view` that `chrome.rs` held: no browser runs here.
    use crate::common::server::Server;
    use serde_json::json;
    use testkit::Sandbox;

    #[test]
    fn the_page_loads_htmx_from_its_own_address_for_the_viewer() {
        let s = Sandbox::new(env!("CARGO_BIN_EXE_prw"));
        let server = Server::start(&s, &[]);
        let page = server.page("/");
        assert!(page.body.contains("/vendor/htmx.js"), "the page names htmx");
        let script = server.api("GET", "/vendor/htmx.js", &json!({}));
        assert_eq!(script.code, 200);
        assert!(
            script
                .head
                .to_ascii_lowercase()
                .contains("content-type: text/javascript"),
            "{}",
            script.head
        );
        assert!(script.body.contains("htmx"), "the vendored file");
    }
}
