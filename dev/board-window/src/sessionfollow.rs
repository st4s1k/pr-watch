use crate::cmds::files::alive;
use crate::cmds::livestream::parse_step;
use crate::reader::transcripts::{logs_of, record_of};
use crate::steps::Step;
use eframe::egui;
use serde_json::Value;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

const IDLE: f64 = 3.0;
const NO_LIVE: &str = "No log for this session: the runner kept none.";
const NONE: &str = "No transcript for this session: it ended, or it kept no log.";

pub(crate) enum Msg {
    Entry(Value),
    Step(Step),
    Say(String),
    Tick,
    Ended,
}

pub struct SessionFollow;

impl SessionFollow {
    pub(crate) fn spawn(
        claude: PathBuf,
        pid: String,
        sid: String,
        agy: bool,
        live: PathBuf,
        tx: SyncSender<Msg>,
        ctx: Arc<OnceLock<egui::Context>>,
    ) {
        std::thread::spawn(move || {
            let send = |m: Msg| {
                let quiet = matches!(m, Msg::Tick);
                let sent = tx.send(m).is_ok();
                if sent && !quiet {
                    if let Some(ctx) = ctx.get() {
                        ctx.request_repaint();
                    }
                }
                sent
            };
            work(&claude, &pid, &sid, agy, &live, &send);
        });
    }
}

fn work(claude: &Path, pid: &str, sid: &str, agy: bool, live: &Path, send: &impl Fn(Msg) -> bool) {
    let numbered = pid.parse::<i32>().ok().filter(|p| *p > 0);
    let running = || numbered.is_some_and(alive);
    if agy {
        if live.as_os_str().is_empty() {
            send(Msg::Say(NO_LIVE.into()));
            return;
        }
        let idle = if numbered.is_some() { IDLE } else { 0.0 };
        let wait = &mut || {
            std::thread::sleep(Duration::from_millis(500));
            send(Msg::Tick)
        };
        let step = &mut |line: &[u8]| {
            let line = String::from_utf8_lossy(line);
            parse_step(&line).is_none_or(|(at, word, head)| {
                send(Msg::Step(Step {
                    at: at.into(),
                    word: word.into(),
                    head: head.into(),
                    whole: head.into(),
                    ..Step::default()
                }))
            })
        };
        if follow_lines(live, running, step, wait, idle) {
            send(Msg::Ended);
        }
        return;
    }
    let find = || {
        let (found_sid, cwd) = record_of(claude, pid)
            .ok()
            .or_else(|| (!sid.is_empty()).then(|| (sid.to_string(), String::new())))?;
        logs_of(claude, &found_sid, &cwd).into_iter().next()
    };
    let mut path = find();
    while path.is_none() && running() {
        std::thread::sleep(Duration::from_secs(1));
        if !send(Msg::Tick) {
            return;
        }
        path = find();
    }
    let Some(path) = path else {
        send(Msg::Say(NONE.into()));
        return;
    };
    let idle = if numbered.is_some() { IDLE } else { 0.0 };
    let wait = &mut || {
        std::thread::sleep(Duration::from_millis(500));
        send(Msg::Tick)
    };
    if follow(&path, running, &mut |e| send(Msg::Entry(e)), wait, idle) {
        send(Msg::Ended);
    }
}

fn read_from(path: &Path, seen: u64) -> Vec<u8> {
    let mut got = Vec::new();
    if let Ok(mut file) = std::fs::File::open(path) {
        if file.seek(SeekFrom::Start(seen)).is_ok() {
            let _ = file.read_to_end(&mut got);
        }
    }
    got
}

pub fn follow(
    path: &Path,
    alive: impl Fn() -> bool,
    got: &mut impl FnMut(Value) -> bool,
    wait: &mut impl FnMut() -> bool,
    idle: f64,
) -> bool {
    let mut line = |bytes: &[u8]| {
        serde_json::from_slice::<Value>(bytes)
            .ok()
            .filter(Value::is_object)
            .is_none_or(&mut *got)
    };
    follow_lines(path, alive, &mut line, wait, idle)
}

fn follow_lines(
    path: &Path,
    alive: impl Fn() -> bool,
    got: &mut impl FnMut(&[u8]) -> bool,
    wait: &mut impl FnMut() -> bool,
    idle: f64,
) -> bool {
    let (mut seen, mut rest, mut quiet) = (0u64, Vec::<u8>::new(), 0.0);
    loop {
        let more = read_from(path, seen);
        seen += more.len() as u64;
        rest.extend(more);
        let mut whole = 0;
        while let Some(end) = rest.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = rest.drain(..=end).collect();
            whole += 1;
            if !got(&line[..end]) {
                return false;
            }
        }
        quiet = if whole > 0 { 0.0 } else { quiet + 0.5 };
        if !alive() && quiet >= idle {
            return true;
        }
        if !wait() {
            return false;
        }
    }
}
