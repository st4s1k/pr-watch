use std::io::{Read, Write};
use std::process::Child;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use crate::Error;
use portable_pty::{native_pty_system, CommandBuilder, PtySize};
use prw_core::cli::providers::Providers;
use prw_core::cli::Cli;
use prw_core::programs::Programs;
use prw_core::session::TermScreen;
use serde_json::{json, Value};

const TIMEOUT: Duration = Duration::from_secs(300);
const POLL: Duration = Duration::from_millis(50);
const READER_GRACE: Duration = Duration::from_millis(500);
const PTY_COLS: u16 = 120;
const PTY_ROWS: u16 = 24;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Claude,
    Agy,
}

impl Target {
    pub fn parse(raw: &str) -> Option<Target> {
        match raw.trim() {
            "claude" => Some(Target::Claude),
            "agy" => Some(Target::Agy),
            _ => None,
        }
    }

    pub fn key(&self) -> String {
        match self {
            Target::Claude => "claude".to_string(),
            Target::Agy => "agy".to_string(),
        }
    }

    fn program(&self) -> &'static str {
        match self {
            Target::Claude => Cli::Claude.word(),
            Target::Agy => Cli::Agy.word(),
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Outcome {
    #[default]
    Running,
    Ok,
    Failed,
    Cancelled,
}

#[derive(Default)]
struct Inner {
    link: Option<String>,
    asks_code: bool,
    asks_enter: bool,
    outcome: Outcome,
    error: Option<String>,
    said: Vec<String>,
}

type SharedWriter = Arc<Mutex<Option<Box<dyn Write + Send>>>>;
type SharedKiller = Arc<Mutex<Option<Box<dyn FnOnce() + Send>>>>;

pub struct CliLogin {
    target: Target,
    inner: Arc<Mutex<Inner>>,
    writer: SharedWriter,
    killer: SharedKiller,
    is_pty: bool,
}

fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn strip_ansi(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            match chars.peek().copied() {
                Some('[') => {
                    chars.next();
                    for ch in chars.by_ref() {
                        if ('@'..='~').contains(&ch) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    chars.next();
                    while let Some(ch) = chars.next() {
                        if ch == '\x07' || (ch == '\x1b' && chars.peek() == Some(&'\\')) {
                            if ch == '\x1b' {
                                chars.next();
                            }
                            break;
                        }
                    }
                }
                Some(_) => {
                    chars.next();
                }
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn trim_url_word(word: &str) -> Option<String> {
    let trimmed = word.trim_end_matches(['.', ',', ';', ':', ')', ']', '>', '\'', '"']);
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

fn extract_url(line: &str) -> Option<String> {
    let at = line.find("https://").or_else(|| line.find("http://"))?;
    let word = line[at..].split_whitespace().next()?;
    trim_url_word(word)
}

fn extract_url_from_screen(lines: &[String]) -> Option<String> {
    for (idx, line) in lines.iter().enumerate() {
        let Some(at) = line.find("https://").or_else(|| line.find("http://")) else {
            continue;
        };
        let tail = &line[at..];
        if let Some(space) = tail.find(char::is_whitespace) {
            return trim_url_word(&tail[..space]);
        }
        let mut url = tail.to_string();
        let mut prev_len = line.chars().count();
        let mut next = idx + 1;
        while prev_len >= usize::from(PTY_COLS) {
            let Some(cont) = lines.get(next) else {
                break;
            };
            if cont.is_empty() || cont.starts_with(char::is_whitespace) {
                break;
            }
            if let Some(space) = cont.find(char::is_whitespace) {
                url.push_str(&cont[..space]);
                break;
            }
            url.push_str(cont);
            prev_len = cont.chars().count();
            next += 1;
        }
        return trim_url_word(&url);
    }
    None
}

fn line_asks_code(line: &str) -> bool {
    let cleaned: String = line
        .split_whitespace()
        .filter(|word| !word.contains("://"))
        .collect::<Vec<_>>()
        .join(" ");
    let lower = cleaned.trim().to_lowercase();
    [
        "paste code",
        "paste the code",
        "enter code",
        "enter the code",
        "authorization code",
        "verification code",
        "auth code",
        "code here",
        "paste verification",
        "paste authorization",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
        || matches!(lower.as_str(), "code:" | "code>" | "code >")
}

fn is_code_prompt(text: &str) -> bool {
    text.lines().any(line_asks_code)
}

fn is_enter_prompt(lines: &[String], text: &str) -> bool {
    let lower = text.to_lowercase();
    ["press enter", "hit enter", "use arrow keys"]
        .iter()
        .any(|needle| lower.contains(needle))
        || ((lower.contains("choose") || lower.contains("select"))
            && lines
                .iter()
                .any(|line| line.trim_start().starts_with(['❯', '>'])))
}

fn observe_screen(lines: &[String], now: &mut Inner) {
    if let Some(url) = extract_url_from_screen(lines) {
        now.link = Some(url);
    }
    let joined = lines.join("\n");
    let asks_code = is_code_prompt(&joined);
    now.asks_code = asks_code;
    now.asks_enter = !asks_code && is_enter_prompt(lines, &joined);
    now.said = lines
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(200).collect())
        .collect();
}

fn observe_fragment(target: &Target, fragment: &str, now: &mut Inner) {
    match target {
        Target::Claude => {
            if let Some(url) = extract_url(fragment) {
                now.link = Some(url);
            }
            if is_code_prompt(fragment) {
                now.asks_code = true;
            }
        }
        Target::Agy => {}
    }
}

fn read_pty(
    mut from: impl Read + Send + 'static,
    inner: Arc<Mutex<Inner>>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut screen = TermScreen::new(PTY_COLS, PTY_ROWS);
        let mut buf = [0u8; 4096];
        loop {
            match from.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    screen.process(&buf[..n]);
                    let lines = screen.lines();
                    let mut now = held(&inner);
                    observe_screen(&lines, &mut now);
                }
            }
        }
    })
}

fn decode_utf8_chunk(carry: &mut Vec<u8>, bytes: &[u8]) -> String {
    carry.extend_from_slice(bytes);
    let mut out = String::new();
    let mut offset = 0;
    while offset < carry.len() {
        match std::str::from_utf8(&carry[offset..]) {
            Ok(valid) => {
                out.push_str(valid);
                offset = carry.len();
            }
            Err(err) => {
                let good = err.valid_up_to();
                if good > 0 {
                    if let Ok(prefix) = std::str::from_utf8(&carry[offset..offset + good]) {
                        out.push_str(prefix);
                    }
                    offset += good;
                }
                match err.error_len() {
                    Some(bad) => {
                        out.push('\u{FFFD}');
                        offset += bad;
                    }
                    None => break,
                }
            }
        }
    }
    carry.drain(..offset);
    out
}

fn flush_utf8_carry(carry: &mut Vec<u8>) -> &'static str {
    if carry.is_empty() {
        ""
    } else {
        carry.clear();
        "\u{FFFD}"
    }
}

fn read_stream(
    target: Target,
    mut from: impl Read + Send + 'static,
    inner: Arc<Mutex<Inner>>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut buf = [0u8; 2048];
        let mut pending = String::new();
        let mut carry = Vec::new();
        loop {
            match from.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    let chunk = decode_utf8_chunk(&mut carry, &buf[..n]);
                    pending.push_str(&strip_ansi(&chunk));
                    while let Some(pos) = pending.find(['\n', '\r']) {
                        let line = pending[..pos].trim_end().to_string();
                        pending = pending[pos + 1..].to_string();
                        let mut now = held(&inner);
                        if !line.is_empty() {
                            now.said.push(line.chars().take(200).collect());
                        }
                        observe_fragment(&target, &line, &mut now);
                    }
                    if !pending.trim().is_empty() {
                        let mut now = held(&inner);
                        observe_fragment(&target, &pending, &mut now);
                    }
                }
            }
        }
        pending.push_str(flush_utf8_carry(&mut carry));
        let rest = pending.trim();
        if !rest.is_empty() {
            let mut now = held(&inner);
            now.said.push(rest.chars().take(200).collect());
            observe_fragment(&target, rest, &mut now);
        }
    })
}

fn spawn_child(programs: &dyn Programs, target: &Target) -> Result<Child, Error> {
    match target {
        Target::Claude => {
            let command = Cli::Claude.sign_in_command();
            let program = command[0];
            programs
                .find(program)
                .ok_or_else(|| Error::NotInstalled(program.into()))?;
            let args: Vec<String> = command[1..].iter().map(|s| (*s).to_string()).collect();
            programs
                .spawn_piped(program, &args, &[])
                .map_err(|why| Error::CannotRun {
                    cli: program.into(),
                    why: why.to_string(),
                })
        }
        Target::Agy => unreachable!("agy spawns through pty"),
    }
}

fn finish_wait(
    ended: &Arc<Mutex<Inner>>,
    clear_killer: &SharedKiller,
    target: &Target,
    readers: &[thread::JoinHandle<()>],
    ok: bool,
    timed_out: bool,
) {
    *held(clear_killer) = None;
    let mut waited = Duration::ZERO;
    while waited < READER_GRACE && !readers.iter().all(thread::JoinHandle::is_finished) {
        thread::sleep(POLL);
        waited += POLL;
    }
    let mut now = held(ended);
    if now.outcome == Outcome::Cancelled {
        return;
    }
    if timed_out {
        now.outcome = Outcome::Failed;
        now.error = Some("Timed out: the browser did not finish the sign-in in 5 minutes.".into());
        return;
    }
    if ok {
        now.outcome = Outcome::Ok;
        if matches!(target, Target::Claude | Target::Agy) {
            Providers::clear_cache();
        }
    } else {
        now.outcome = Outcome::Failed;
        let last = now
            .said
            .iter()
            .rev()
            .find(|line| !line.trim().is_empty())
            .cloned();
        now.error = Some(last.unwrap_or_else(|| format!("{} sign-in failed.", target.program())));
    }
}

fn start_pty(
    programs: &dyn Programs,
    target: Target,
    timeout: Duration,
) -> Result<CliLogin, Error> {
    let command = Cli::Agy.sign_in_command();
    let program = command[0];
    let bin = programs
        .find(program)
        .ok_or_else(|| Error::NotInstalled(program.into()))?;
    let pair = native_pty_system()
        .openpty(PtySize {
            rows: PTY_ROWS,
            cols: PTY_COLS,
            pixel_width: 0,
            pixel_height: 0,
        })
        .map_err(|why| Error::CannotRun {
            cli: program.into(),
            why: why.to_string(),
        })?;
    let mut cmd = CommandBuilder::new(&bin);
    cmd.args(&command[1..]);
    cmd.env("TERM", "xterm-256color");
    let mut child = pair
        .slave
        .spawn_command(cmd)
        .map_err(|why| Error::CannotRun {
            cli: program.into(),
            why: why.to_string(),
        })?;
    drop(pair.slave);
    let reader = pair
        .master
        .try_clone_reader()
        .map_err(|why| Error::CannotRun {
            cli: program.into(),
            why: why.to_string(),
        })?;
    let writer_box = pair.master.take_writer().map_err(|why| Error::CannotRun {
        cli: program.into(),
        why: why.to_string(),
    })?;
    let mut child_killer = Some(child.clone_killer());
    let inner = Arc::new(Mutex::new(Inner::default()));
    let writer: SharedWriter = Arc::new(Mutex::new(Some(writer_box)));
    let reader_handle = read_pty(reader, Arc::clone(&inner));
    let killer: SharedKiller = Arc::new(Mutex::new(Some(Box::new(move || {
        if let Some(mut k) = child_killer.take() {
            let _ = k.kill();
        }
    }))));
    let ended = Arc::clone(&inner);
    let clear_killer = Arc::clone(&killer);
    let done_target = target.clone();
    let master = pair.master;
    thread::spawn(move || {
        let mut waited = Duration::ZERO;
        let mut timed_out = false;
        let status = loop {
            if held(&ended).outcome == Outcome::Cancelled {
                break child.wait();
            }
            match child.try_wait() {
                Ok(Some(status)) => break Ok(status),
                Ok(None) => {
                    if waited >= timeout {
                        timed_out = true;
                        let _ = child.kill();
                        break child.wait();
                    }
                    thread::sleep(POLL);
                    waited += POLL;
                }
                Err(err) => break Err(err),
            }
        };
        let ok = status.is_ok_and(|s| s.success());
        finish_wait(
            &ended,
            &clear_killer,
            &done_target,
            &[reader_handle],
            ok,
            timed_out,
        );
        drop(master);
    });
    Ok(CliLogin {
        target,
        inner,
        writer,
        killer,
        is_pty: true,
    })
}

impl CliLogin {
    pub fn start(programs: &dyn Programs, target: Target) -> Result<CliLogin, Error> {
        Self::start_with_timeout(programs, target, TIMEOUT)
    }

    pub fn start_with_timeout(
        programs: &dyn Programs,
        target: Target,
        timeout: Duration,
    ) -> Result<CliLogin, Error> {
        if matches!(target, Target::Agy) {
            return start_pty(programs, target, timeout);
        }
        let mut child = spawn_child(programs, &target)?;
        let inner = Arc::new(Mutex::new(Inner::default()));
        let stdin_box = child
            .stdin
            .take()
            .map(|s| Box::new(s) as Box<dyn Write + Send>);
        let writer: SharedWriter = Arc::new(Mutex::new(stdin_box));
        let readers: Vec<_> = [
            child
                .stdout
                .take()
                .map(|out| read_stream(target.clone(), out, Arc::clone(&inner))),
            child
                .stderr
                .take()
                .map(|err| read_stream(target.clone(), err, Arc::clone(&inner))),
        ]
        .into_iter()
        .flatten()
        .collect();
        let killer: SharedKiller = Arc::new(Mutex::new(None));
        let ended = Arc::clone(&inner);
        let clear_killer = Arc::clone(&killer);
        let done_target = target.clone();
        thread::spawn(move || {
            let mut waited = Duration::ZERO;
            let mut timed_out = false;
            let status = loop {
                if held(&ended).outcome == Outcome::Cancelled {
                    let _ = child.kill();
                    break child.wait();
                }
                match child.try_wait() {
                    Ok(Some(status)) => break Ok(status),
                    Ok(None) => {
                        if waited >= timeout {
                            timed_out = true;
                            let _ = child.kill();
                            break child.wait();
                        }
                        thread::sleep(POLL);
                        waited += POLL;
                    }
                    Err(err) => break Err(err),
                }
            };
            finish_wait(
                &ended,
                &clear_killer,
                &done_target,
                &readers,
                status.is_ok_and(|s| s.success()),
                timed_out,
            );
        });
        Ok(CliLogin {
            target,
            inner,
            writer,
            killer,
            is_pty: false,
        })
    }

    pub fn target(&self) -> &Target {
        &self.target
    }

    pub fn send_code(&self, code: &str) -> Result<(), Error> {
        let trimmed = code.trim();
        let line_end = if self.is_pty { "\r" } else { "\n" };
        let mut writer = held(&self.writer);
        let Some(pipe) = writer.as_mut() else {
            return Err(Error::NotRunning(self.target.key()));
        };
        pipe.write_all(format!("{trimmed}{line_end}").as_bytes())
            .and_then(|()| pipe.flush())
            .map_err(|why| Error::CannotRun {
                cli: self.target.program().into(),
                why: why.to_string(),
            })
    }

    pub fn send_enter(&self) -> Result<(), Error> {
        let line_end = if self.is_pty { b"\r" } else { b"\n" };
        let mut writer = held(&self.writer);
        let Some(pipe) = writer.as_mut() else {
            return Err(Error::NotRunning(self.target.key()));
        };
        pipe.write_all(line_end)
            .and_then(|()| pipe.flush())
            .map_err(|why| Error::CannotRun {
                cli: self.target.program().into(),
                why: why.to_string(),
            })
    }

    pub fn cancel(&self) {
        {
            let mut now = held(&self.inner);
            if now.outcome != Outcome::Running {
                return;
            }
            now.outcome = Outcome::Cancelled;
        }
        if let Some(kill) = held(&self.killer).take() {
            kill();
        }
    }

    pub fn state(&self) -> Value {
        let now = held(&self.inner);
        json!({
            "target": self.target.key(),
            "link": now.link.clone().unwrap_or_default(),
            "asksCode": now.asks_code,
            "asksEnter": now.asks_enter,
            "done": now.outcome != Outcome::Running,
            "ok": now.outcome == Outcome::Ok,
            "cancelled": now.outcome == Outcome::Cancelled,
            "error": now.error,
            "said": now.said.iter().rev().take(4).rev().cloned().collect::<Vec<_>>(),
        })
    }
}

#[cfg(test)]
#[path = "tests/login.rs"]
mod tests;
