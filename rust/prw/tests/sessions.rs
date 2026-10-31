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
    let ends = Instant::now() + Duration::from_secs(10);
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
            "API-1",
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
    assert_eq!(session["ticket"], "API-1");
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
    std::thread::sleep(Duration::from_millis(600));
    term.type_in("size\r");
    assert!(term.sees("size 100x30"), "resized: {}", term.text());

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
