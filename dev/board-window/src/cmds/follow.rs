// `follow <pid> [<label>]`: a runner's Claude session followed live in the terminal it runs in (a Ghostty window that
// session-window opens). Its transcript is found from the pid (<claude>/sessions/<pid>.json names it); what is there is
// shown first, then each step as it comes, until the session's process is gone; Enter closes the window. It only reads
// the transcript: Ctrl+C or ⌘W close the window alone, the session goes on. Twin of the node tool it replaced; the
// lines are followlines.rs's.
//
// It blocks until Enter, so it runs only by the door (`prw-dev run follow`), never from a press of the devboard: a press
// would freeze the window.
use super::files::{alive, claude_dir};
use super::followlines::{lines_of, title, BOLD, DIM, END, IDLE};
use crate::reader::transcripts::{logs_of, record_of};
use regex::Regex;
use serde_json::Value;
use std::io::{BufRead, IsTerminal, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::LazyLock;
use std::time::Duration;

/// The session's transcript (<claude>/projects/<folder>/<session id>.jsonl); none while it has none
pub fn transcript_of(claude: &Path, pid: &str) -> Option<PathBuf> {
    let (sid, cwd) = record_of(claude, pid).ok()?;
    logs_of(claude, &sid, &cwd).into_iter().next()
}

/// What `path` holds from byte `seen` on
fn read_from(path: &Path, seen: u64) -> Vec<u8> {
    let mut got = Vec::new();
    if let Ok(mut file) = std::fs::File::open(path) {
        if file.seek(SeekFrom::Start(seen)).is_ok() {
            let _ = file.read_to_end(&mut got);
        }
    }
    got
}

/// What `path` holds, then each line as it comes, until `alive()` is false and nothing came for `idle` seconds. `wait`
/// is half a second. Bytes, not text: a line cut mid-letter waits whole for its end
pub fn follow(path: &Path, alive: impl Fn() -> bool, write: &mut impl FnMut(&str), mut wait: impl FnMut(), idle: f64) {
    let (mut seen, mut rest, mut quiet) = (0u64, Vec::<u8>::new(), 0.0);
    loop {
        let got = read_from(path, seen);
        seen += got.len() as u64;
        rest.extend(got);
        let mut whole = 0;
        while let Some(end) = rest.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = rest.drain(..=end).collect();
            whole += 1;
            if let Ok(entry) = serde_json::from_slice::<Value>(&line[..end]) {
                if entry.is_object() {
                    lines_of(&entry).iter().for_each(|l| write(l));
                }
            }
        }
        quiet = if whole > 0 { 0.0 } else { quiet + 0.5 };
        if !alive() && quiet >= idle {
            write("");
            write(&format!("{BOLD}— the session ended —{END}"));
            return;
        }
        wait();
    }
}

static AGY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^/?(?:\S*/)?agy -p ").expect("a regex"));

/// Whether `pid` is an `agy -p` session (the command starts with agy: a runner's session of Antigravity's)
fn is_agy(pid: &str) -> bool {
    let out = Command::new("/bin/ps").args(["-o", "command=", "-p", pid]).output();
    out.is_ok_and(|o| AGY.is_match(String::from_utf8_lossy(&o.stdout).trim()))
}

/// A line on stdout; a window that is gone takes no error
fn say(line: &str) {
    let _ = writeln!(std::io::stdout(), "{line}");
}

/// The window's whole life: the header, the session followed, then Enter closes it. Ctrl+C ends the program and the
/// window with it
pub fn run(args: &[String]) -> Result<String, String> {
    let at = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
    let (pid, label) = (at(0), at(1));
    let numbered = !pid.is_empty() && pid.chars().all(|c| c.is_ascii_digit());
    let running = || numbered && pid.parse::<i32>().is_ok_and(|p| p > 0 && alive(p));
    if std::io::stdout().is_terminal() {
        print!("{}", title(pid, label));
    }
    say(&format!("{BOLD}Session · pid {pid}{END}{DIM} · read only: this window only shows it; Ctrl+C or ⌘W close it, the session goes on{END}\n"));
    if numbered && is_agy(pid) {
        say("Antigravity keeps no transcript here: Watch shows this session's steps"); // it keeps no transcript
    } else {
        let claude = claude_dir();
        let mut path = transcript_of(&claude, pid);
        while path.is_none() && running() {
            std::thread::sleep(Duration::from_secs(1));
            path = transcript_of(&claude, pid);
        }
        match path {
            None => say(&format!("No transcript for pid {pid}: the session ended, or it is no Claude session.")),
            Some(path) => follow(&path, running, &mut |l| say(l), || std::thread::sleep(Duration::from_millis(500)), IDLE),
        }
    }
    print!("\n{DIM}Enter closes this window.{END}");
    let _ = std::io::stdout().flush();
    let _ = std::io::stdin().lock().read_line(&mut String::new());
    Ok(String::new())
}
