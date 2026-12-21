use std::io::{Read, Write};
use std::num::NonZeroU16;
use std::path::Path;
#[cfg(unix)]
use std::process::Command;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use serde_json::Value;
use testkit::Sandbox;

const PRW: &str = env!("CARGO_BIN_EXE_ticket-workflow");

struct Term {
    master: Box<dyn MasterPty + Send>,
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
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
        command.env_clear();
        let overrides: std::collections::HashSet<String> = from
            .get_envs()
            .map(|(k, _)| {
                let s = k.to_string_lossy();
                if cfg!(windows) {
                    s.to_ascii_lowercase()
                } else {
                    s.into_owned()
                }
            })
            .collect();
        for (key, value) in std::env::vars_os() {
            let k = key.to_string_lossy();
            let norm = if cfg!(windows) {
                k.to_ascii_lowercase()
            } else {
                k.into_owned()
            };
            if !overrides.contains(&norm) {
                command.env(key, value);
            }
        }
        for (key, value) in from.get_envs() {
            if let Some(value) = value {
                command.env(key, value);
            }
        }
        let child = pair.slave.spawn_command(command).expect("prw attach runs");
        drop(pair.slave);
        let screen = Arc::new(Mutex::new(vt100::Parser::new(nz(24), nz(80), 0)));
        let writer = Arc::new(Mutex::new(pair.master.take_writer().expect("a writer")));
        let reply_writer = Arc::clone(&writer);
        let mut reader = pair.master.try_clone_reader().expect("a reader");
        let drawn = Arc::clone(&screen);
        std::thread::spawn(move || {
            let mut chunk = [0u8; 4096];
            let mut tail = [0u8; 3];
            let mut tail_len = 0usize;
            while let Ok(n) = reader.read(&mut chunk) {
                if n == 0 {
                    break;
                }
                if cfg!(windows) {
                    let mut buf = Vec::with_capacity(tail_len + n);
                    buf.extend_from_slice(&tail[..tail_len]);
                    buf.extend_from_slice(&chunk[..n]);
                    let mut pos = 0;
                    while let Some(off) = buf[pos..].windows(4).position(|w| w == b"\x1b[6n") {
                        if let Ok(mut out) = reply_writer.lock() {
                            let _ = out.write_all(b"\x1b[1;1R");
                            let _ = out.flush();
                        }
                        pos += off + 4;
                    }
                    let keep = buf.len().saturating_sub(3).max(pos);
                    tail_len = buf.len() - keep;
                    tail[..tail_len].copy_from_slice(&buf[keep..]);
                }
                drawn.lock().unwrap().process(&chunk[..n]);
            }
        });
        Term {
            writer,
            master: pair.master,
            screen,
            child,
        }
    }

    fn type_in(&mut self, text: &str) {
        let mut writer = self.writer.lock().unwrap();
        writer.write_all(text.as_bytes()).expect("typing");
        writer.flush().expect("typing");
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

    let listed = sessions(&s);
    assert_eq!(listed["version"], 1);
    let session = &listed["sessions"][0];
    assert_eq!(session["id"], "t1");
    assert_eq!(session["job"], "fix");
    assert_eq!(session["ticket"], "PRJ-1");
    assert_eq!(session["pr"], "121");
    assert_eq!(session["attached"], false);
    assert!(session["since"].as_str().unwrap().ends_with('Z'));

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
            String::from_utf8_lossy(&name.stdout).contains("pr-watch-sessio"),
            "the process is named PR Watch Session"
        );
    }

    let mut term = Term::open(&s, &["attach", "t1"]);
    assert!(term.sees("ready"), "the screen at attach: {}", term.text());
    assert_eq!(attached(&s, "t1"), Some(true));
    term.type_in("hello\r");
    assert!(term.sees("got: hello"), "typed in: {}", term.text());

    term.resize(100, 30);
    let resized = wait(|| {
        term.type_in("size\r");
        std::thread::sleep(Duration::from_millis(300));
        term.text().contains("size 100x30")
    });
    assert!(resized, "resized: {}", term.text());

    term.close();
    assert!(wait(|| attached(&s, "t1") == Some(false)), "detached");

    let sent = s.prw(&["send", "t1", "from prw"]);
    assert_eq!(sent.code, 0, "{}", sent.err);
    let seen = wait(|| s.prw(&["screen", "t1"]).out.contains("got: from prw"));
    assert!(seen, "{}", s.prw(&["screen", "t1"]).out);
    let lines = std::fs::read_to_string(&log).unwrap();
    assert_eq!(lines.matches("from prw").count(), 1, "sent once: {lines}");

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

    again.type_in("quit\r");
    assert!(wait(|| attached(&s, "t1").is_none()), "the session ended");
    assert_eq!(
        *sessions(&s)["sessions"].as_array().unwrap(),
        Vec::<Value>::new()
    );
}

mod sessions_end_and_flow {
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
        check(&w, "2026-11-02T09:30:00Z");
        assert!(running(&w), "a young session stays");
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
        let picture = json!({"key": "orders#182", "mine": true, "behind_main": true, "head": "a000001", "base": "main", "reviews": []});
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
        assert!(late(&health(&s, "2026-11-02T09:10:00Z")).is_none());
        let found = late(&health(&s, "2026-11-02T09:30:00Z")).expect("late");
        assert_eq!(
        found["line"],
        "pr orders#182 in Behind main since 09:00 UTC: 30 min, limit 25 min, owner app · app · late"
    );
        assert!(late(&health(&s, "2026-11-03T10:00:00Z")).is_some());
    }

    #[test]
    fn in_review_with_its_pass_coming_is_late_past_its_limit() {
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
        picture(T0, "a000001");
        pass("queue");
        picture("2026-11-02T09:01:00Z", "a000002");
        assert!(!late("2026-11-02T09:05:00Z"), "inside its 10 minutes");
        assert!(
            late("2026-11-02T09:30:00Z"),
            "the queued pass holds no limit"
        );
    }

    #[test]
    fn in_review_with_a_beating_session_is_not_late() {
        let s = Sandbox::new(PRW);
        s.config(r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#);
        for (at, head) in [(T0, "a000001"), ("2026-11-02T09:01:00Z", "a000002")] {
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
        let db = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
        let at = prw_types::clock::parse("2026-11-02T09:25:00Z").unwrap();
        db.write(|tx| {
            tx.exec(
                "INSERT INTO serve (name, value) VALUES ('note:ownerbeat:orders#182', ?1)",
                [at.to_string()],
            )
        })
        .unwrap();
        assert!(
            !late("2026-11-02T09:30:00Z"),
            "the owner beat 5 minutes ago"
        );
    }

    #[cfg(unix)]
    #[test]
    fn an_old_state_folder_is_named_in_errors_until_it_is_gone() {
        use std::os::unix::fs::PermissionsExt;
        let s = Sandbox::new(PRW);
        let old = s.home().join("Library/Application Support/PR Watch/state");
        std::fs::create_dir_all(&old).unwrap();
        s.config(r#"{"me": "me", "repos": []}"#);
        let ps = s.bin().join("ps");
        std::fs::write(&ps, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&ps, std::fs::Permissions::from_mode(0o755)).unwrap();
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
        let folder = prw_types::hostpath::HostPath::canonical(&old).unwrap();
        assert_eq!(
            record["message"],
            format!(
                "{} is PR Watch's old folder and nothing uses it.",
                folder.display()
            )
        );
        assert_eq!(record["fixHint"], format!("rm -rf '{}'", folder.display()));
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
    use crate::common::{wait, World, CONFIG};

    #[test]
    fn a_held_prune_ends_when_the_hold_files_folder_is_gone() {
        let w = World::new(CONFIG);
        let hold = w.s.home().join("gone").join("hold");
        let mut command = w.s.command(&w.s.bin().join("docker"));
        let mut docker = command
            .args(["image", "prune", "-f"])
            .env("FAKE_DOCKER_HOLD", &hold)
            .spawn()
            .unwrap();
        let ended = wait(|| docker.try_wait().unwrap().is_some());
        let _ = docker.kill();
        let _ = docker.wait();
        assert!(
            ended,
            "the held prune still waits for a file that cannot come"
        );
    }
}

mod session_events {
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::{flag, wait, World, CONFIG};
    use prw_store::store::params;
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
    fn a_conversation_kept_under_another_project_is_resumed_by_its_id_for_the_restart() {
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
        assert_eq!(flag(args, "--resume"), claude);
        assert!(!args.iter().any(|arg| arg == "--session-id"), "{args:?}");
    }

    #[test]
    fn a_word_sent_to_a_session_at_a_prompt_is_refused_and_types_nothing_until_the_prompt_ends() {
        let w = World::new(CONFIG);
        *w.now.borrow_mut() = T0.into();
        assert_eq!(fix(&w, "a", "")["id"], the_id());
        assert_eq!(w.event("a", the_id(), "approval", "").code, 0);

        let held = w.s.prw(&["send", the_id(), "go on"]);
        let told = w.s.prw(&["sessions", "tell", "orders#121", "go on"]);

        assert_ne!(held.code, 0);
        assert!(held.err.contains("waits for your approval"), "{}", held.err);
        assert_ne!(told.code, 0);
        assert!(told.err.contains("waits for your approval"), "{}", told.err);
        assert!(!std::fs::read_to_string(w.log("a")).is_ok_and(|text| text.contains("go on")));
        let stop = r#"{"last_assistant_message": "Done."}"#;
        assert_eq!(w.event("a", the_id(), "stop", stop).code, 0);
        let sent = w.s.prw(&["send", the_id(), "go on"]);
        assert_eq!(sent.code, 0, "{}", sent.err);
        assert!(wait(
            || std::fs::read_to_string(w.log("a")).is_ok_and(|text| text.contains("go on"))
        ));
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

        *w.now.borrow_mut() = T1.into();
        done(&w, the_id(), T1);
        assert_eq!(w.event("a", the_id(), "stop", stop).code, 0);
        assert!(wait(|| w.sessions().is_empty()), "closed");
        assert_eq!(w.state_of(the_id()), "ended");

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
        assert_eq!(w.event("b", the_id(), "stop", stop).code, 0);
        assert_eq!(w.session(the_id()).unwrap()["state"], "idle");

        assert_eq!(w.event("c", the_id(), "end", "").code, 0);
        assert_eq!(w.state_of(the_id()), "idle");
        assert!(
            w.session(the_id()).is_some(),
            "end hook does not close or restart"
        );

        program_ends(&w);
        w.reap("c");
        assert!(wait(|| w.session(the_id()).is_some()), "started again");
        let args = w.launched("c")["args"].clone();
        assert_eq!(flag(args.as_array().unwrap(), "--resume"), claude);
        assert_eq!(
            args.as_array().unwrap().last().unwrap(),
            "Go on where you stopped."
        );
        assert_eq!(w.session(the_id()).unwrap()["state"], "working");

        program_ends(&w);
        w.reap_at("c", "2026-11-02T10:15:00Z");
        assert_eq!(w.state_of(the_id()), "ended");
        assert!(w.sessions().is_empty(), "not started a second time");
    }

    fn done(w: &World, job: &str, at: &str) {
        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        db.write(|tx| tx.exec(
        "INSERT INTO dones (key, job, outcome, at, taken) VALUES ('orders#121', ?1, 'staged', ?2, 1)",
        params![job, prw_types::clock::parse(at).unwrap()],
    ))
    .unwrap();
    }

    #[test]
    fn an_idle_session_ends_after_its_time_and_gives_its_place_back() {
        let w = World::new(CONFIG);
        *w.now.borrow_mut() = T0.into();
        fix(&w, "a", "");
        assert_eq!(w.event("a", the_id(), "stop", "").code, 0);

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

mod session_netstop {
    use crate::common::fixworld::{at, fix_id, told};
    use crate::common::gitworld::kept;
    use crate::common::{wait, World};
    use serde_json::{json, Value};
    use std::io::{Read, Write};
    use std::net::TcpListener;

    const ERROR: &str =
        "API Error: Can't reach the API server, check your internet or DNS (ENOTFOUND)";
    const C: &str = "2026-11-02T10:02:00Z";
    const D: &str = "2026-11-02T10:03:00Z";
    const E: &str = "2026-11-02T10:04:00Z";
    const PAST_FIXING: &str = "2026-11-02T11:20:00Z";

    fn url_of(listener: &TcpListener) -> String {
        format!(
            "http://127.0.0.1:{}/",
            listener.local_addr().unwrap().port()
        )
    }

    fn silent() -> &'static str {
        "http://127.0.0.1:1/"
    }

    fn answering() -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = url_of(&listener);
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let _ = stream.read(&mut [0; 1024]);
                let _ = stream.write_all(
                    b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                );
            }
        });
        url
    }

    fn event(w: &World, now: &str, word: &str, input: &Value) {
        *w.now.borrow_mut() = now.into();
        let run = w.event("fix", fix_id(), word, &input.to_string());
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn idle_after(w: &World, now: &str, answer: &str) {
        let transcript = w.s.home().join("answers.jsonl");
        let entry = json!({"type": "assistant", "message": {"content": [{"type": "text", "text": answer}]}});
        std::fs::write(&transcript, format!("{entry}\n")).unwrap();
        event(w, now, "idle", &json!({"transcript_path": transcript}));
    }

    fn check(w: &World, now: &str, url: &str) {
        *w.now.borrow_mut() = now.into();
        let run = w.run(&[("PRW_CLAUDE_URL", url)], "", &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn go_ons(w: &World) -> usize {
        std::fs::read_to_string(w.log("fix"))
            .unwrap_or_default()
            .lines()
            .filter(|line| line.contains("go on"))
            .count()
    }

    fn heard(w: &World, count: usize) -> bool {
        wait(|| go_ons(w) >= count)
    }

    fn notes(w: &World) -> i64 {
        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        db.rx()
            .query_row(
                "SELECT count(*) FROM serve WHERE name LIKE '%netstop%'",
                [],
                |row| row.get(0),
            )
            .unwrap()
    }

    fn note(w: &World) -> Option<String> {
        let conn = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        prw_store::keep::Keep::on(&conn)
            .note_get(prw_sessions::netstop::NetStop::NOTE, fix_id())
            .unwrap()
    }

    fn stopped_once() -> World {
        let w = told();
        idle_after(&w, C, ERROR);
        check(&w, C, &answering());
        assert!(heard(&w, 1), "no go on");
        w
    }

    fn stopped_twice() -> World {
        let w = stopped_once();
        idle_after(&w, D, ERROR);
        check(&w, D, &answering());
        w
    }

    #[test]
    fn a_network_stop_gets_one_go_on_once_claude_answers() {
        let w = told();
        idle_after(&w, C, ERROR);
        check(&w, C, silent());
        assert_eq!(go_ons(&w), 0, "nothing while Claude is away");
        check(&w, D, &answering());
        assert!(heard(&w, 1), "no go on");
        check(&w, E, &answering());
        assert_eq!(go_ons(&w), 1);
    }

    #[test]
    fn a_session_already_working_again_gets_no_go_on() {
        let w = told();
        idle_after(&w, C, ERROR);
        event(&w, D, "prompt", &json!({}));
        check(&w, D, &answering());
        assert_eq!(go_ons(&w), 0);
    }

    #[test]
    fn a_session_the_maintainer_stopped_telling_gets_no_go_on() {
        let w = told();
        let mut conn = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        prw_sessions::tell::Tell::of(fix_id(), "orders#167")
            .stop(&mut conn)
            .unwrap();
        idle_after(&w, C, ERROR);
        check(&w, C, &answering());
        assert_eq!(note(&w).as_deref(), Some("due"), "told after Stop telling");
        assert_eq!(go_ons(&w), 0);
    }

    #[test]
    fn a_session_that_does_not_hear_gets_no_go_on() {
        let w = told();
        idle_after(&w, C, ERROR);
        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        let changed = db
            .write(|tx| {
                tx.exec(
                    "UPDATE sessions SET kind = 'check' WHERE id = ?1",
                    [fix_id()],
                )
            })
            .unwrap();
        assert_eq!(changed, 1);
        check(&w, C, &answering());
        assert_eq!(note(&w).as_deref(), Some("due"), "a check session was told");
        assert_eq!(go_ons(&w), 0);
    }

    #[test]
    fn a_second_network_stop_turns_the_pr_to_your_call_waits_for_the_network() {
        let w = stopped_twice();
        assert_eq!(go_ons(&w), 1, "once");
        let card = kept(&w.s, "orders#167");
        assert_eq!(card["state"], "your_call", "{card}");
        assert!(card["why"]
            .as_str()
            .unwrap()
            .contains("waits for the network"));
    }

    #[test]
    fn an_idle_on_another_answer_records_nothing_and_sends_nothing() {
        let w = told();
        for answer in ["Claude usage limit reached", "Staged the fix."] {
            idle_after(&w, C, answer);
            assert_eq!(notes(&w), 0, "{answer}");
            check(&w, C, &answering());
            assert_eq!(go_ons(&w), 0, "{answer}");
        }
        idle_after(&w, C, ERROR);
        assert_eq!(notes(&w), 1, "the error is noted");
    }

    #[test]
    fn a_turn_that_ends_on_another_answer_resets_the_count() {
        let w = stopped_once();
        let said = json!({"last_assistant_message": "Staged the fix."});
        event(&w, D, "stop", &said);
        idle_after(&w, D, ERROR);
        check(&w, D, &answering());
        assert!(heard(&w, 2), "a later stop is a first one");
        assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
    }

    #[test]
    fn a_pr_waiting_for_the_network_is_no_late_move() {
        let w = stopped_twice();
        let found = at(&w, PAST_FIXING, &["health", "--json"]).json();
        let late: Vec<&Value> = found["problems"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|one| {
                one["rule"] == "late" && one["line"].as_str().unwrap().contains("orders#167")
            })
            .collect();
        assert!(late.is_empty(), "{late:?}");
    }

    #[test]
    fn an_answered_turn_that_ends_before_the_check_still_lifts_the_amber() {
        let w = stopped_twice();
        let said = json!({"last_assistant_message": "Staged the fix."});
        event(&w, E, "prompt", &json!({}));
        event(&w, E, "stop", &said);
        check(&w, E, &answering());
        assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
        assert_eq!(notes(&w), 0);
    }

    #[test]
    fn the_pr_goes_back_to_fixing_when_the_session_works_again() {
        let w = stopped_twice();
        assert_eq!(kept(&w.s, "orders#167")["state"], "your_call");
        event(&w, E, "prompt", &json!({}));
        check(&w, E, &answering());
        assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
    }
}

mod session_ownstop {
    use crate::common::fixworld::{fix_id, told};
    use crate::common::gitworld::kept;
    use crate::common::{wait, World};
    use serde_json::{json, Value};

    const DB_ERROR: &str = "prw: pr-watch.db: no such column: status";
    const C: &str = "2026-11-02T10:02:00Z";
    const D: &str = "2026-11-02T10:03:00Z";
    const E: &str = "2026-11-02T10:04:00Z";
    const F: &str = "2026-11-02T10:20:00Z";
    const AFTER_COOLDOWN: &str = "2026-11-02T10:34:00Z";

    fn event(w: &World, now: &str, word: &str, input: &Value) {
        *w.now.borrow_mut() = now.into();
        let run = w.event("fix", fix_id(), word, &input.to_string());
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn idle_after_db_error(w: &World, now: &str) {
        let transcript = w.s.home().join("ownstop.jsonl");
        let call = json!({
            "type": "assistant",
            "timestamp": now,
            "message": {"content": [{
                "type": "tool_use",
                "id": "call-1",
                "name": "Bash",
                "input": {"command": "prw settled orders#167 f1 fixed"}
            }]}
        });
        let result = json!({
            "type": "user",
            "timestamp": now,
            "message": {"content": [{
                "type": "tool_result",
                "tool_use_id": "call-1",
                "is_error": true,
                "content": DB_ERROR
            }]}
        });
        std::fs::write(&transcript, format!("{call}\n{result}\n")).unwrap();
        event(w, now, "idle", &json!({"transcript_path": transcript}));
    }

    fn check(w: &World, now: &str) {
        *w.now.borrow_mut() = now.into();
        let run = w.run(&[], "", &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn go_ons(w: &World) -> usize {
        std::fs::read_to_string(w.log("fix"))
            .unwrap_or_default()
            .lines()
            .filter(|line| line.contains("go on"))
            .count()
    }

    fn heard(w: &World, count: usize) -> bool {
        wait(|| go_ons(w) >= count)
    }

    fn session_state(w: &World) -> String {
        let conn = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        prw_sessions::record::Record::get(&conn, &fix_id().parse().unwrap())
            .unwrap()
            .unwrap()
            .state
    }

    fn mark_for(w: &World, id: &str) -> Option<String> {
        let conn = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        prw_store::keep::Keep::on(&conn)
            .note_get(prw_sessions::ownstop::OwnStop::NOTE, id)
            .unwrap()
    }

    fn mark(w: &World) -> Option<String> {
        mark_for(w, fix_id())
    }

    fn write_transcript(
        w: &World,
        name: &str,
        now: &str,
        error: bool,
        result_text: &str,
    ) -> std::path::PathBuf {
        let transcript = w.s.home().join(name);
        let call = json!({
            "type": "assistant",
            "timestamp": now,
            "message": {"content": [{
                "type": "tool_use",
                "id": "call-1",
                "name": "Bash",
                "input": {"command": "prw settled orders#167 f1 fixed"}
            }]}
        });
        let result = json!({
            "type": "user",
            "timestamp": now,
            "message": {"content": [{
                "type": "tool_result",
                "tool_use_id": "call-1",
                "is_error": error,
                "content": result_text
            }]}
        });
        std::fs::write(&transcript, format!("{call}\n{result}\n")).unwrap();
        transcript
    }

    #[test]
    fn own_error_moves_pr_to_your_call_and_keeps_session() {
        let w = told();
        idle_after_db_error(&w, C);
        check(&w, C);
        let card = kept(&w.s, "orders#167");
        assert_eq!(card["state"], "your_call", "{card}");
        assert_eq!(card["why"], "waits for PR Watch's fix", "{card}");
        assert_ne!(session_state(&w), "ended");
        assert_eq!(go_ons(&w), 0);
    }

    #[test]
    fn next_check_resumes_pr_and_sends_go_on_once() {
        let w = told();
        idle_after_db_error(&w, C);
        check(&w, C);
        check(&w, D);
        assert!(heard(&w, 1), "no go on");
        let card = kept(&w.s, "orders#167");
        assert_eq!(card["state"], "fixing", "{card}");
        check(&w, E);
        assert_eq!(go_ons(&w), 1);
    }

    #[test]
    fn repeat_stop_waits_thirty_awake_minutes() {
        let w = told();
        idle_after_db_error(&w, C);
        check(&w, C);
        check(&w, D);
        assert!(heard(&w, 1), "first go on");
        idle_after_db_error(&w, E);
        check(&w, E);
        assert_eq!(kept(&w.s, "orders#167")["state"], "your_call");
        check(&w, F);
        assert_eq!(go_ons(&w), 1, "still inside cooldown");
        assert_eq!(kept(&w.s, "orders#167")["state"], "your_call");
        check(&w, AFTER_COOLDOWN);
        assert!(heard(&w, 2), "second go on after cooldown");
        assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
    }

    #[test]
    fn ended_session_clears_ownstop_mark() {
        let w = told();
        idle_after_db_error(&w, C);
        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        db.write(|tx| {
            tx.exec(
                "UPDATE sessions SET state = 'ended' WHERE id = ?1",
                [fix_id()],
            )
        })
        .unwrap();
        check(&w, C);
        assert_eq!(mark(&w), None);
        assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
    }

    #[test]
    fn clean_turn_between_checks_lifts_your_call() {
        let w = told();
        idle_after_db_error(&w, C);
        check(&w, C);
        assert_eq!(kept(&w.s, "orders#167")["state"], "your_call");
        let ok = write_transcript(&w, "ownstop-ok.jsonl", D, false, "settled");
        event(&w, D, "idle", &json!({"transcript_path": ok}));
        check(&w, E);
        assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
        assert_eq!(mark(&w), None);
        assert_eq!(go_ons(&w), 0);
    }

    #[test]
    fn hook_without_transcript_keeps_ownstop_mark() {
        let w = told();
        idle_after_db_error(&w, C);
        assert!(mark(&w).is_some());
        event(&w, D, "idle", &json!({}));
        assert!(mark(&w).is_some());
    }

    #[test]
    fn non_fix_session_is_not_marked_ownstop() {
        let w = told();
        let folder = w.folder("orders-168-review");
        let flags = [
            "--repo",
            "orders",
            "--pr",
            "168",
            "--folder",
            folder.to_str().unwrap(),
        ];
        let review_id = w.start("rev", "review", &flags)["id"]
            .as_str()
            .unwrap()
            .to_string();
        assert_ne!(review_id, fix_id());
        let transcript = write_transcript(&w, "ownstop-rev.jsonl", C, true, DB_ERROR);
        *w.now.borrow_mut() = C.into();
        let run = w.event(
            "rev",
            &review_id,
            "idle",
            &json!({"transcript_path": transcript}).to_string(),
        );
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(mark_for(&w, &review_id), None);
    }
}

mod session_now {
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

    fn chat_with(w: &World, thread: &[(&str, &str)]) -> String {
        let folder = w.folder("chat-0a1b2c3d");
        let flags = ["--ticket", "0a1b2c3d", "--folder", folder.to_str().unwrap()];
        let id: String = w.start("a", "chat", &flags)["id"].as_str().unwrap().into();
        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        db.write(|tx| tx.exec(
            "INSERT INTO chats (id, spec, args, session, state, at, last) VALUES ('0a1b2c3d', 'Chat', '{}', ?1, 'started', 0, 0)",
            [&id],
        ))
        .unwrap();
        for (n, (who, kind)) in thread.iter().enumerate() {
            db.write(|tx| tx.exec(
                "INSERT INTO chat_messages (chat, n, at, who, kind, text, fields) VALUES ('0a1b2c3d', ?1, 0, ?2, ?3, 't', '{}')",
                prw_store::store::params![i64::try_from(n).unwrap() + 1, who, kind],
            ))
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
            sent_back.err.contains("ticket-workflow chat 0a1b2c3d say"),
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

        assert_eq!(
            now(&w, &["PRJ-1", "Running the tests", "--waits", "the build"]).code,
            2
        );
        assert_eq!(now(&w, &["PRJ-1"]).code, 2);
        let outside = w.run(&[], "", &["now", "PRJ-1", "x"]);
        assert_eq!(outside.code, 1, "a call from outside a session of PR Watch");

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

        let active = json!({"transcript_path": path, "stop_hook_active": true}).to_string();
        assert_eq!(w.event("a", the_id(), "stop", &active).code, 0);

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

            let folder = w.folder("orders-121");
            let (folder, limits) = (
                folder.to_str().unwrap(),
                limits(kind, folder.to_str().unwrap(), &["PRJ"]),
            );
            let call = r#"ticket-workflow now PRJ-1 "Running the tests" --waits "the build" --on "PR Watch""#;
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
        let answer = server.get("/api/sessions");
        assert_eq!(answer.code, 200, "{}", answer.body);
        answer.json()["rows"].as_array().unwrap().clone()
    }

    fn one(server: &Server, id: &str) -> Option<Value> {
        sessions(server).into_iter().find(|one| one["tmux"] == id)
    }

    fn action(server: &Server, what: &str, id: &str) -> u16 {
        let button = match what {
            "end-rogue" => prw_action::action::Button::EndRogue(id),
            "session-end" => prw_action::action::Button::SessionEnd(id),
            other => panic!("unexpected session action {other}"),
        };
        server.press_button(button).code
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
        assert_eq!(mine["name"], "orders #121 · fix session");
        assert_eq!(mine["tone"], "blue");
        assert!(
            mine["facts"]
                .as_str()
                .is_some_and(|facts| facts.starts_with("running · started ")),
            "{mine}"
        );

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

        w.plant_turns(the_id());
        let export = prw_answers::sessions::ExportTarget {
            repo: "orders".into(),
            pr: Some(121),
            session: the_id().to_string(),
            ..Default::default()
        };
        let exported = server.terminal_export(&export);
        assert_eq!(exported.code, 200, "{}", exported.body);
        let text = std::fs::read_to_string(exported.json()["path"].as_str().unwrap()).unwrap();
        assert!(
            text.contains("Fix the thing") && text.contains("Done."),
            "{text}"
        );

        assert_eq!(w.event("a", the_id(), "stop", "{}").code, 0);
        w.crash_end("a", the_id());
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

    pub(crate) fn picture(w: &World, key: &str, facts: &Value) {
        let mut one = json!({"key": key, "head": "a000001", "base": "main", "title": "Fix the name", "author": "ann",
        "reviews": [{"by": "me", "state": "COMMENTED", "head": "a000001", "mine": true}]});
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
            &json!({"mine": true, "draft": true, "reviews": []}),
        );

        let said = hook(&w, "SessionStart", "s1", &mine, &["--watched-only"]);
        assert!(
            said.contains("orders#12") && said.contains("Draft"),
            "{said}"
        );
        assert_eq!(
            hook(&w, "SessionStart", "s1", &elsewhere, &["--watched-only"]),
            ""
        );
        let run = w.run(
            &[(
                "PR_WATCH_BACKGROUND",
                session_id(Kind::Fix, "", "orders", "1"),
            )],
            &json!({"hook_event_name": "SessionStart", "cwd": mine}).to_string(),
            &["session-start"],
        );
        assert_eq!(run.out, "");

        picture(
            &w,
            "orders#13",
            &json!({"mine": true, "branch": "feat-x", "title": "Rename it", "findings": 1}),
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
            &json!({"mine": true, "branch": "feat-x", "title": "Rename it", "findings": 1, "head": "a000002"}),
        );
        assert!(
            hook(&w, "UserPromptSubmit", "s1", &mine, &[]).contains("f1"),
            "a new head"
        );
        assert_eq!(hook(&w, "UserPromptSubmit", "s1", &elsewhere, &[]), "");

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
    use crate::common::server::Server;
    use crate::common::wait;

    use serde_json::json;
    use testkit::Sandbox;

    const ID: &str = "t1";

    fn host(s: &Sandbox, id: &str) {
        let tty = s.fake("fake-tty");
        let started = s.prw(&["host", id, "--job", "fix", "--", tty.to_str().unwrap()]);
        assert_eq!(started.code, 0, "{}", started.err);
    }

    struct Cleanup<'a>(&'a Sandbox);

    impl Drop for Cleanup<'_> {
        fn drop(&mut self) {
            self.0.prw(&["send", ID, "quit"]);
        }
    }

    fn runs_with(server: &Server, id: &str, word: &str) -> serde_json::Value {
        let path = format!("/api/sessions/screen?id={id}");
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
    fn only_the_windows_screen_read_carries_the_history() {
        let s = Sandbox::new(env!("CARGO_BIN_EXE_ticket-workflow"));
        host(&s, ID);
        let _cleanup = Cleanup(&s);
        let server = Server::start(&s, &[]);
        runs_with(&server, ID, "ready");
        for n in 0..30 {
            s.prw(&["send", ID, &format!("line {n}")]);
        }
        let viewer = runs_with(&server, ID, "got: line 29");
        assert!(viewer["history"].as_u64().unwrap() > 0, "{viewer}");
        let since = viewer["cursor"].as_str().unwrap();
        let path = format!("/api/sessions/screen?id={ID}&since={since}");
        let again: serde_json::Value = serde_json::from_str(&server.get(&path).body).unwrap();
        assert_eq!(again["adds"], true, "{again}");
        assert!(
            again["history"].as_u64() < viewer["history"].as_u64(),
            "{again}"
        );
        let other = s.prw(&["screen", ID, "--json"]).json();
        assert!(other.get("history").is_none(), "{other}");
    }

    #[test]
    fn the_window_gets_the_screen_as_runs() {
        let s = Sandbox::new(env!("CARGO_BIN_EXE_ticket-workflow"));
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
        s.prw(&["send", ID, "<b>&</b>"]);
        let typed = runs_with(&server, ID, "got: ");
        assert!(typed.to_string().contains("got: <b>&</b>"), "{typed}");
    }

    #[test]
    fn the_window_sizes_the_session_to_its_dialog_and_gives_the_size_back() {
        let s = Sandbox::new(env!("CARGO_BIN_EXE_ticket-workflow"));
        host(&s, ID);
        let _cleanup = Cleanup(&s);
        let server = Server::start(&s, &[]);
        runs_with(&server, ID, "ready");
        let size = |cols: u16, rows: u16| server.session_size(ID, Some(cols), Some(rows));
        let sized = size(120, 40);
        assert_eq!(sized.code, 200, "{}", sized.body);
        assert_eq!(
            sized.json(),
            json!({"ok": true, "was": {"cols": 80, "rows": 24}})
        );
        s.prw(&["send", ID, "size"]);
        runs_with(&server, ID, "size 120x40");
        let given_back = size(80, 24);
        assert_eq!(given_back.json()["was"], json!({"cols": 120, "rows": 40}));
        s.prw(&["send", ID, "size"]);
        runs_with(&server, ID, "size 80x24");
    }

    #[test]
    fn the_window_types_keys_into_the_session_only_with_the_token_and_its_own_origin() {
        let s = Sandbox::new(env!("CARGO_BIN_EXE_ticket-workflow"));
        host(&s, ID);
        let _cleanup = Cleanup(&s);
        let server = Server::start(&s, &[]);
        runs_with(&server, ID, "ready");
        let typed = server.session_keys(ID, "typed\t\u{1b}\r");
        assert_eq!(typed.code, 200, "{}", typed.body);
        assert_eq!(typed.json(), json!({"ok": true}));
        runs_with(&server, ID, "got: typed");
        let nobody = server.session_keys("nobody", "x");
        assert_eq!(nobody.code, 404, "{}", nobody.body);
    }

    #[test]
    fn a_session_nothing_knows_cannot_be_sized() {
        let s = Sandbox::new(env!("CARGO_BIN_EXE_ticket-workflow"));
        let server = Server::start(&s, &[]);
        let sized = server.session_size("nobody", Some(100), Some(30));
        assert_eq!(sized.code, 404, "{}", sized.body);
        assert_eq!(sized.json()["ok"], false);
        let log = s.state().join("logs").join("actions.log");
        let read = || std::fs::read_to_string(&log).unwrap_or_default();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !read().contains("not sized") && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let lines: Vec<String> = read()
            .lines()
            .filter(|line| line.contains("not sized"))
            .map(str::to_string)
            .collect();
        assert_eq!(lines.len(), 1, "one line for one failed size: {lines:?}");
        assert!(
            lines[0].contains("app: session nobody not sized: no session nobody is running"),
            "{lines:?}"
        );
    }

    #[test]
    fn a_session_nothing_knows_has_no_screen() {
        let s = Sandbox::new(env!("CARGO_BIN_EXE_ticket-workflow"));
        let server = Server::start(&s, &[]);
        let path = |id: &str| format!("/api/sessions/screen?id={id}");
        let window = server.get(&path("nobody"));
        assert_eq!(window.code, 404, "{}", window.body);
        assert_eq!(
            window.json(),
            json!({"ok": false, "message": "No screen for this session."})
        );
        assert_eq!(server.get(&path("a..b%2Fc")).code, 404);
        assert_eq!(server.get(&path("")).code, 404);
    }
}

mod session_skills {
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

        std::fs::remove_dir_all(&plugin).unwrap();
        let run = w.run(
            &[("PRW_RELEASE_DIR", "/prw-no-such-release-folder")],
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
            let page = common::flag(args.as_array().unwrap(), "--append-system-prompt-file");
            let page = std::fs::read_to_string(page).unwrap_or_default();
            assert!(
                page.contains(&format!("## Skill: prw-pr-{kind}")),
                "{kind}: {page}"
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
    use std::collections::HashMap;
    use std::fs;
    use std::path::{Path, PathBuf};

    use prw_core::session::Kind;
    use serde_json::json;
    use testkit::Sandbox;

    use crate::common::guardworld::review_sandbox;
    use crate::common::PRW;

    const KINDS: [&str; 7] = [
        "review", "fix", "conflict", "check", "plan", "build", "watch",
    ];
    const FIXTURE: &str = "tests/testsuite/shapes/session_surface.txt";
    const SOURCES: &str = "prompts and skills";

    #[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
    struct Entry {
        source: String,
        binary: String,
        words: Vec<String>,
        flags: Vec<String>,
    }

    impl Entry {
        fn line(&self) -> String {
            let mut parts = vec![self.source.replace(' ', "-"), self.binary.clone()];
            parts.extend(self.words.iter().cloned());
            parts.extend(self.flags.iter().cloned());
            parts.join(" ")
        }

        fn parse(line: &str) -> Entry {
            let mut tokens = line.split_whitespace();
            let source = tokens.next().unwrap_or_default().to_string();
            let binary = tokens.next().unwrap_or_default().to_string();
            assert!(
                binary == "pr-watch" || binary == "ticket-workflow",
                "a fixture line: {line}"
            );
            let (flags, words): (Vec<&str>, Vec<&str>) =
                tokens.partition(|token| token.starts_with("--"));
            Entry {
                source,
                binary,
                words: words.into_iter().map(String::from).collect(),
                flags: flags.into_iter().map(String::from).collect(),
            }
        }
    }

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn sandbox_for<'a>(review: &'a Sandbox, delivery: &'a Sandbox, binary: &str) -> &'a Sandbox {
        if binary == "pr-watch" {
            review
        } else {
            delivery
        }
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

    fn tables(review: &Sandbox, delivery: &Sandbox) -> Vec<Entry> {
        let mut found = Vec::new();
        for kind in KINDS {
            let binary = Kind::parse(kind).unwrap().binary().to_string();
            let table = sandbox_for(review, delivery, &binary)
                .prw(&["guard", "words", kind, "--json"])
                .json();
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
                        binary: binary.clone(),
                        words,
                        flags: flags_in(says),
                    });
                }
            }
        }
        found
    }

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
            .filter_map(|span| {
                span.strip_prefix("pr-watch ")
                    .map(|rest| ("pr-watch", rest))
                    .or_else(|| {
                        span.strip_prefix("ticket-workflow ")
                            .map(|rest| ("ticket-workflow", rest))
                    })
            })
            .filter_map(|(binary, rest)| {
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
                    binary: binary.into(),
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

    fn named(review: &Sandbox, delivery: &Sandbox) -> Vec<Entry> {
        let (mut skills, mut sources) = (Vec::new(), Vec::new());
        files(&root().join("skills-prw"), "md", &mut skills);
        for folder in [
            "crates/features",
            "crates/core",
            "crates/store",
            "crates/adapters",
            "crates/cli",
            "crates/pr-watch",
            "crates/ticket-workflow",
        ] {
            files(&root().join(folder), "rs", &mut sources);
        }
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
        found.retain(|entry| {
            sandbox_for(review, delivery, &entry.binary)
                .prw(&[entry.words[0].as_str(), "--help"])
                .code
                == 0
        });
        found
    }

    fn current(review: &Sandbox, delivery: &Sandbox) -> Vec<Entry> {
        let mut all = tables(review, delivery);
        all.extend(named(review, delivery));
        all.sort();
        all.dedup();
        all
    }

    fn operand(words: &[String]) -> String {
        match words.iter().map(String::as_str).collect::<Vec<_>>()[..] {
            ["jira", ..] => " PRJ-1".into(),
            ["sessions", ..] => " 0123abcd list".into(),
            ["read", "job" | "run-log"] => {
                let path = prw_core::cli::claude::Claude::own_temp_root()
                    .join("-p")
                    .join("s1")
                    .join("scratchpad")
                    .join("x.log");
                format!(
                    " orders 1 {}",
                    prw_types::hostpath::HostPath::to_slashes(&path.to_string_lossy())
                )
            }
            _ => String::new(),
        }
    }

    fn broken(review: &Sandbox, delivery: &Sandbox, entries: &[Entry]) -> Vec<String> {
        let work = delivery.home().join("work");
        fs::create_dir_all(&work).expect("a worktree");
        let folder = work.to_string_lossy().into_owned();
        let review_work = review.home().join("work");
        fs::create_dir_all(&review_work).expect("a worktree");
        let review_folder = review_work.to_string_lossy().into_owned();
        let mut gone = Vec::new();
        let mut helps = HashMap::new();
        let mut guards = HashMap::new();
        for entry in entries {
            let sb = sandbox_for(review, delivery, &entry.binary);
            let mut call: Vec<&str> = entry.words.iter().map(String::as_str).collect();
            for flag in &entry.flags {
                call.extend([flag.as_str(), "x"]);
            }
            call.push("--help");
            let (code, err) = helps
                .entry((&entry.binary, &entry.words, &entry.flags))
                .or_insert_with(|| {
                    let help = sb.prw(&call);
                    (help.code, help.err)
                });
            if *code != 0 {
                gone.push(format!("{}: {}", entry.line(), err.trim()));
            }
            if KINDS.contains(&entry.source.as_str()) {
                let kind_folder = if entry.binary == "pr-watch" {
                    &review_folder
                } else {
                    &folder
                };
                let limits =
                    json!({"kind": entry.source, "folders": [kind_folder], "jira_keys": ["PRJ-1"]})
                        .to_string();
                let command = format!(
                    "{} {}{}",
                    entry.binary,
                    entry.words.join(" "),
                    operand(&entry.words)
                );
                let hook = json!({"tool_name": "Bash", "tool_input": {"command": command}, "cwd": kind_folder, "session_id": "s1"});
                let (code, err) = guards
                    .entry((&entry.source, &entry.binary, &entry.words))
                    .or_insert_with(|| {
                        let run = sb.prw_with(&[], &hook.to_string(), &["guard", &limits]);
                        (run.code, run.err)
                    });
                if *code != 0 {
                    gone.push(format!(
                        "{}: the guard of a {} session refuses it: {}",
                        entry.line(),
                        entry.source,
                        err.trim()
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
        let review = review_sandbox();
        if std::env::var("PRW_SURFACE_WRITE").is_ok() {
            let holds: Vec<Entry> = current(&review, &s)
                .into_iter()
                .filter(|entry| broken(&review, &s, std::slice::from_ref(entry)).is_empty())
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
        let gone = broken(&review, &s, &recorded);
        assert!(gone.is_empty(), "{HOW}\n{}", gone.join("\n"));
    }

    #[test]
    fn session_surface_fails_on_a_word_removed_from_a_scratch_copy() {
        let s = Sandbox::new(PRW);
        let review = review_sandbox();
        let scratch = [
            Entry::parse("fix ticket-workflow a-word-the-release-removed"),
            Entry::parse("fix ticket-workflow ack --a-flag-the-release-removed"),
        ];
        let gone = broken(&review, &s, &scratch);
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
            let json = std::fs::read_to_string(w.s.home().join(".claude.json")).unwrap();
            let json: serde_json::Value = serde_json::from_str(&json).unwrap();
            let real = prw_types::hostpath::HostPath::canonical(&work).unwrap();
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
        assert_eq!(add_dirs(&w, "review"), Vec::<String>::new());
        assert!(!prompt(&w, "review").contains(REFUSED));

        w.start("plan-none", "plan", &["--repo", "orders", "--folder", at]);
        assert_eq!(add_dirs(&w, "plan-none"), Vec::<String>::new());
    }
}

mod session_tool_words {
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
    const JAVA: &str = "/Users/me/.pr-watch/checkouts/accounts-171/src/BasketSweepJob.java";

    fn fix(w: &World) {
        let folder = w.folder("orders-121");
        let flags = ["--repo", "orders", "--pr", "121", "--ticket", "PRJ-1"];
        let flags = [&flags[..], &["--folder", folder.to_str().unwrap()]].concat();
        assert_eq!(w.start("a", "fix", &flags)["id"], the_id());
    }

    fn shown(w: &World, tool: &str, input: &Value) -> String {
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
                "editing BasketSweepJob.java",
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
            assert_eq!(shown(&w, tool, &input.clone()), words, "{tool} {input}");
        }
    }

    #[test]
    fn a_live_line_longer_than_a_row_is_cut_at_about_60_characters_with_dots() {
        let w = World::new(CONFIG);
        fix(&w);
        let long = "x".repeat(160);
        let said = json!({"last_assistant_message": long}).to_string();
        assert_eq!(w.event("a", the_id(), "stop", &said).code, 0);
        shown(&w, "Bash", &json!({"command": "ls", "description": long}));
        w.run(
            &[],
            &json!({"pictures": [{"key": "orders#121", "mine": true, "head": "a000001", "base": "main",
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
        shown(&w, "Edit", &json!({"file_path": JAVA}));
        let state = server.api("GET", "/api/status", &json!({})).json();
        assert_eq!(
            state["myPrs"][0]["live"][0]["now"],
            "editing BasketSweepJob.java"
        );
        server.stop();
    }
}

mod session_watch {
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
        assert_eq!(lines.as_array().map(Vec::len), Some(2), "{sheet}");
        let first = lines[0].as_str().unwrap_or_default();
        assert!(first.ends_with(" started"), "{sheet}");
    }
}

mod jobs {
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

        let launched = w.launched("fix121");
        let args = launched["args"].as_array().unwrap();
        assert_eq!(flag(args, "--session-id"), claude_id);
        assert_eq!(flag(args, "--model"), "sonnet");
        assert_eq!(flag(args, "--effort"), "high");
        let prompt = args.last().unwrap().as_str().unwrap();
        let page = std::fs::read_to_string(flag(args, "--append-system-prompt-file")).unwrap();
        assert!(
            page.contains("## Skill: prw-pr-fix"),
            "the skill it uses: {page}"
        );
        assert!(prompt.contains("orders#121"), "{prompt}");
        let words = w.s.prw(&["guard", "words", "fix"]).out;
        let block = &words[words.find("Your words:").expect("the words block")..];
        assert!(prompt.contains(block), "the kind's whole words block");
        let settings: Value = serde_json::from_str(flag(args, "--settings")).unwrap();
        let hook = settings["hooks"]["PreToolUse"][0]["hooks"][0]["command"]
            .as_str()
            .unwrap();
        let (_, rest) = hook
            .split_once(" guard '")
            .unwrap_or_else(|| panic!("the guard: {hook}"));
        let raw = rest
            .strip_suffix('\'')
            .unwrap_or_else(|| panic!("the guard: {hook}"));
        let limits: Value =
            serde_json::from_str(raw).unwrap_or_else(|why| panic!("guard json ({why}): {hook}"));
        assert_eq!(limits["kind"], "fix", "{hook}");
        let folders: Vec<&str> = limits["folders"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        assert!(
            folders.contains(&at),
            "its folder is in the limits: {at} not in {folders:?} ({hook})"
        );
        assert_eq!(settings["attribution"]["commit"], "");
        assert_eq!(settings["attribution"]["pr"], "");
        let allowed: Vec<&str> = settings["permissions"]["allow"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        for expected in [
            "Skill(prw:prw-pr-fix)",
            "Read",
            "Write",
            "Edit",
            "Glob",
            "Grep",
        ] {
            assert!(allowed.contains(&expected), "{expected}: {allowed:?}");
        }
        assert!(
            allowed
                .iter()
                .all(|rule| *rule != "Bash" && !rule.starts_with("Bash(")),
            "{allowed:?}"
        );
        assert_eq!(
            prw_types::hostpath::HostPath::canonical(Path::new(launched["cwd"].as_str().unwrap()))
                .unwrap(),
            prw_types::hostpath::HostPath::canonical(&folder).unwrap()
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

        let claude_json = std::fs::read_to_string(w.s.home().join(".claude.json")).unwrap();
        let claude_json: Value = serde_json::from_str(&claude_json).unwrap();
        assert_eq!(claude_json["projects"][at]["hasTrustDialogAccepted"], true);

        let again = w.start(
            "check121",
            "check",
            &["--repo", "orders", "--pr", "121", "--folder", at],
        );
        assert_eq!(again["result"], "has");
        assert_eq!(again["id"], session_id(Kind::Fix, "PRJ-1", "orders", "121"));
        assert_eq!(w.sessions().len(), 1);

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
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::chatworld::{open_started, serve_at};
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
            assert!(
                run.err.contains("usage: ticket-workflow claim-ticket"),
                "{}",
                run.err
            );
        }
        let claim = s.prw(&["claim-ticket", "ORD-5"]);
        assert_eq!(claim.code, 0, "{}", claim.err);
        for words in wrong {
            let run = s.prw(words);
            assert_eq!(run.code, 3, "{words:?}: {}", run.err);
            assert!(!run.err.contains("usage:"), "{words:?}: {}", run.err);
        }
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
                "that is not how ticket-workflow review is written",
            ),
        ] {
            let run = s.prw(words);
            assert_eq!(run.code, code, "{words:?}: {}", run.err);
            assert!(run.err.contains(line), "{words:?}: {}", run.err);
        }
        common::ghworld::review_session(&s, session_name().1, "orders#7");
        let run = s.prw_with(
            &[session_name()],
            "",
            &["review", "claim", "orders", "7", "more"],
        );
        assert_eq!(run.code, 2, "{}", run.err);
        assert!(
            run.err
                .contains("that is not how ticket-workflow review claim is written"),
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
            own.err
                .contains("ticket-workflow watch log <session or key>"),
            "{}",
            own.err
        );
    }

    #[test]
    fn a_db_that_does_not_open_is_said_before_the_line_of_a_wrong_shape() {
        let s = Sandbox::without_db(common::PRW);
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
                !run.err.contains("usage:") && !run.err.contains("ticket-workflow watch log"),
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
        common::ghworld::review_session(&s, session_name().1, "orders#7");
        for (words, line) in [
        (
            &["review", "limit", "orders", "7"][..],
            "that is not how ticket-workflow review limit is written: ticket-workflow review ask <repo> <pr> <source> <question>",
        ),
        (
            &["review", "answer", "orders", "7", "one", "yes", "It does."],
            "one is not a number: ticket-workflow review ask",
        ),
        (
            &["review", "answer", "orders", "7", "4", "yes", "It does."],
            "no question 4: ticket-workflow review ask",
        ),
    ] {
        let run = s.prw_with(&[session_name()], "", words);
        assert_eq!(run.code, 2, "{words:?}: {}", run.err);
        assert!(run.err.contains(line), "{words:?}: {}", run.err);
    }
    }

    #[test]
    fn the_hours_and_the_reference_repos_say_the_line_of_a_wrong_shape_at_once() {
        let s = Sandbox::without_db(common::PRW);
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
                "usage: ticket-workflow read refs sync | status | ls <repo> [<dir>]",
            ),
            (
                &["read", "refs", "diff", "arch", "abc1234", "docs"],
                "usage: ticket-workflow read refs sync | status | ls <repo> [<dir>]",
            ),
        ] {
            let run = s.prw(words);
            assert_eq!(run.code, 2, "{words:?}: {}", run.err);
            assert!(run.err.contains(line), "{words:?}: {}", run.err);
        }
        let run = s.prw(&["auto-review-hours", "on", "19:00"]);
        assert_eq!(run.code, 1, "{}", run.err);
    }

    const DRAFT_USAGE: &str = "usage: ticket-workflow ticket-draft <chat> set <field>=<value>...";

    #[test]
    fn a_chat_word_checks_that_its_chat_is_open_before_the_line_of_a_wrong_shape() {
        let s = Sandbox::new(common::PRW);
        s.config(CONFIG);
        for (words, line) in [
            (
                &["chat"][..],
                "usage: ticket-workflow chat <id> say|ask|changed|working",
            ),
            (
                &["chat", "0a1b2c3d", "say", "one", "two"],
                "usage: ticket-workflow chat <id> say|ask|changed|working",
            ),
            (&["ticket-draft", "0a1b2c3d"], DRAFT_USAGE),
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
                "chat 0a1b2c3d is not open",
            ),
        ] {
            let run = s.prw(words);
            assert_eq!(run.code, 2, "{words:?}: {}", run.err);
            assert!(run.err.contains(line), "{words:?}: {}", run.err);
        }
    }

    #[test]
    fn an_open_chat_says_the_line_of_a_wrong_shape_after_its_own_checks() {
        const BODY: &str = "body takes the markdown in one quoted argument, or one file";
        let (w, _jira) = setup(&[ticket("PRJ-2131", "Add the gift flag to orders")]);
        let server = serve_at(&w, "chatwords", T0);
        let own = open_started(&server, "Chat", &json!({"key": "PRJ-2131"}));
        common::chatworld::starts(&server, &own);
        assert!(
            wait(|| w
                .session(session_id(Kind::Chat, "PRJ-2131", "", ""))
                .is_some()),
            "the chat's session"
        );
        let new = open_started(&server, "Chat", &json!({"about": "retry"}));
        common::chatworld::starts(&server, &new);
        let (mine, drafts, other) = (
            session_id(Kind::Chat, "PRJ-2131", "", ""),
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
                "usage: ticket-workflow sessions <chat> list",
            ),
            (
                mine,
                &["sessions", &own, "read", "story", "--last", "many"],
                "usage: ticket-workflow sessions <chat> list",
            ),
            (
                mine,
                &["ticket-draft", &own, "edit", "PRJ-9", "more"],
                DRAFT_USAGE,
            ),
            (mine, &["ticket-draft", &own, "show", "more"], DRAFT_USAGE),
            (mine, &["ticket-draft", &own, "body"], BODY),
            (mine, &["ticket-draft", &own, "needs", "more"], DRAFT_USAGE),
            (drafts, &["ticket-draft", &new, "show", "more"], DRAFT_USAGE),
            (
                drafts,
                &["ticket-draft", &new, "edit", "prj-2131"],
                DRAFT_USAGE,
            ),
            (drafts, &["ticket-draft", &new, "set"], DRAFT_USAGE),
            (
                drafts,
                &["ticket-draft", &new, "create", "more"],
                DRAFT_USAGE,
            ),
            (drafts, &["ticket-draft", &new, "body"], BODY),
            (
                other,
                &["sessions", &own, "stop"],
                "own session runs `ticket-workflow sessions`",
            ),
            (
                other,
                &["ticket-draft", &new, "create"],
                "own session runs `ticket-workflow ticket-draft`",
            ),
        ] {
            refused(session, words, line);
        }
        server.stop();
    }
}

mod session_row {
    use crate::common;
    use crate::common::session_id;
    use common::server::Server;
    use common::World;
    use prw_core::session::Kind;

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
        let export = |session: &str| {
            server.terminal_export(&prw_answers::sessions::ExportTarget {
                repo: "orders".into(),
                pr: Some(121),
                session: session.to_string(),
                ..Default::default()
            })
        };

        let exported = export(review_id());
        assert_eq!(exported.code, 200, "{}", exported.body);
        let path = exported.json()["path"].as_str().unwrap().to_string();
        assert!(
            path.contains(&format!("{}-", review_id()))
                && std::path::Path::new(&path)
                    .extension()
                    .is_some_and(|e| e == "md"),
            "{path}"
        );
        let by_claude = export(&claude);
        assert_eq!(by_claude.code, 200, "{}", by_claude.body);
        let path = by_claude.json()["path"].as_str().unwrap().to_string();
        assert!(
            path.contains(&format!("{}-", review_id()))
                && std::path::Path::new(&path)
                    .extension()
                    .is_some_and(|e| e == "md"),
            "{path}"
        );
        let none = export("no-such-session");
        assert_eq!(none.code, 404, "{}", none.body);
        server.stop();
    }
}

#[cfg(unix)]
mod session_host_reaped {
    use super::{wait, PRW};
    use prw_adapters::session::client::Client;
    use prw_adapters::session::launch::Launch;
    use prw_core::session::start::{use_program, Job, Setup};
    use prw_types::sessionid::SessionId;
    use prw_types::statedir::StateDir;
    use std::process::Command;
    use testkit::Sandbox;

    fn dead_children() -> Vec<String> {
        let own = std::process::id().to_string();
        let listed = Command::new("ps")
            .args(["-A", "-o", "ppid=,stat="])
            .output()
            .unwrap();
        String::from_utf8_lossy(&listed.stdout)
            .lines()
            .map(str::split_whitespace)
            .filter_map(|mut words| Some((words.next()?.to_string(), words.next()?.to_string())))
            .filter(|(parent, stat)| *parent == own && stat.starts_with('Z'))
            .map(|(parent, stat)| format!("{parent} {stat}"))
            .collect()
    }

    #[test]
    fn an_ended_session_leaves_no_dead_host_behind() {
        let s = Sandbox::new(PRW);
        use_program(PRW.into());
        let state = StateDir::new(s.state());
        let id: SessionId = "t1".parse().unwrap();
        let tty = s.fake("fake-tty");
        Launch::new(&state)
            .start(
                &id,
                &Job {
                    job: "fix",
                    ticket: "PRJ-1",
                    pr: "121",
                },
                &Setup::default(),
                &[tty.display().to_string()],
            )
            .unwrap();

        Client::new(&state).end(&id).unwrap();
        assert!(
            wait(|| Client::new(&state).info(&id).is_err()),
            "the session ended"
        );
        assert!(
            wait(|| dead_children().is_empty()),
            "dead hosts: {:?}",
            dead_children()
        );
    }
}

#[test]
fn a_piped_caller_that_starts_a_session_ends_while_the_session_runs_on() {
    struct PipeCleanup<'a>(&'a Sandbox);
    impl Drop for PipeCleanup<'_> {
        fn drop(&mut self) {
            let _ = self.0.prw(&["end", "pipe-stay"]);
        }
    }

    let s = Sandbox::new(PRW);
    let _cleanup = PipeCleanup(&s);
    let tty = s.fake("fake-tty");
    let mut command = s.command(Path::new(PRW));
    command
        .args(["host", "pipe-stay", "--", tty.to_str().unwrap()])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let child = command.spawn().expect("piped caller spawns");
    let (done_tx, done_rx) = std::sync::mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let _ = done_tx.send(child.wait_with_output());
    });
    let output = done_rx
        .recv_timeout(Duration::from_secs(10))
        .expect("piped caller must finish within 10 s while session runs")
        .expect("wait_with_output");
    assert!(
        output.status.success(),
        "status={} stderr={}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    let list = sessions(&s);
    let has_session = list["sessions"]
        .as_array()
        .is_some_and(|items| items.iter().any(|item| item["id"] == "pipe-stay"));
    assert!(has_session, "expected pipe-stay in sessions: {list}");
}

#[test]
fn a_test_run_never_has_the_real_home_as_its_home() {
    testkit::RealHome::refuse_as_home();
}
