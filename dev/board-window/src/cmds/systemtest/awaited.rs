use super::TestRun;
use crate::cmds::devhome::DevHome;
use crate::control::{mux, HostSessions, SessionHost};
use crate::program::UTILITY;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const LEAF_LETTERS: usize = 20;
const WAIT: Duration = Duration::from_mins(8);
const LOOK: Duration = Duration::from_secs(10);
const STILL: i32 = 3;

pub trait SessionRun {
    fn running(&mut self) -> bool;
    fn start(&mut self);
    fn wait(&mut self) -> bool;
    fn log(&mut self) -> Option<String>;
    fn forget(&mut self);
    fn say(&mut self, line: &str);
}

fn result_of<'a>(log: &'a str, ended: &str) -> Option<&'a str> {
    log.lines().last().filter(|line| line.starts_with(ended))
}

pub fn awaited(j: &mut dyn SessionRun, word: &str) -> i32 {
    let ended = format!("{word}: ");
    if !j.running()
        && j.log()
            .as_deref()
            .and_then(|log| result_of(log, &ended))
            .is_none()
    {
        j.forget();
        j.start();
    }
    if !j.wait() {
        j.say(&format!(
            "{word}: still running, run the same command again to wait"
        ));
        return STILL;
    }
    let log = j.log().unwrap_or_default();
    for line in log.lines() {
        j.say(line);
    }
    let last = result_of(&log, &ended);
    if last.is_none() {
        j.say(&format!("{word}: skipped, the run ended with no result"));
    }
    j.forget();
    i32::from(last != Some(format!("{word}: green").as_str()))
}

fn safe_part(text: &str) -> String {
    let mut out = String::new();
    let mut dashed = false;
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
            out.push(ch);
            dashed = false;
        } else if !dashed && !out.is_empty() {
            out.push('-');
            dashed = true;
        }
    }
    out.trim_matches('-').to_string()
}

fn path_tag(folder: &Path) -> String {
    let mut hash: u32 = 0x811c_9dc5;
    for byte in folder.as_os_str().as_encoded_bytes() {
        hash ^= u32::from(*byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    format!("{hash:08x}")
}

pub fn named(prefix: &str, lane: &str, folder: &Path) -> String {
    let lane = safe_part(lane);
    let lane = if lane.is_empty() { "dev" } else { &lane };
    let leaf = folder
        .file_name()
        .and_then(|name| name.to_str())
        .map(safe_part)
        .map(|leaf| {
            leaf[..leaf.len().min(LEAF_LETTERS)]
                .trim_end_matches('-')
                .to_string()
        })
        .unwrap_or_default();
    let tag = path_tag(folder);
    if leaf.is_empty() {
        format!("{prefix}{lane}-{tag}")
    } else {
        format!("{prefix}{lane}-{leaf}-{tag}")
    }
}

pub fn log_path(tools: &Path, name: &str) -> PathBuf {
    DevHome::of(tools).join("state").join(format!("{name}.log"))
}

pub fn in_session(run: TestRun, tools: &Path) -> i32 {
    let system = run.system.word();
    match mux(tools) {
        Ok(mux) => {
            let name = run.session();
            let log = log_path(tools, &name);
            let mut session = InMux {
                mux,
                name,
                log,
                run,
            };
            awaited(&mut session, system)
        }
        Err(why) => {
            println!("{system}: skipped, {why}");
            1
        }
    }
}

struct InMux {
    mux: HostSessions,
    name: String,
    log: PathBuf,
    run: TestRun,
}

fn shell_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

impl SessionRun for InMux {
    fn running(&mut self) -> bool {
        self.mux.has(&self.name)
    }
    fn start(&mut self) {
        let _ = self.log.parent().map(fs::create_dir_all);
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        let mut words = vec![shell_quote(&self.run.folder.display().to_string())];
        words.extend(self.run.asked.filter().map(shell_quote));
        let command = format!(
            "LANE={} {UTILITY} {} run {} {} --here {}",
            shell_quote(&self.run.lane),
            shell_quote(&exe.display().to_string()),
            self.run.system.command(),
            words.join(" "),
            shell_quote(&self.log.display().to_string()),
        );
        self.mux.start(&self.name, &command);
    }
    fn wait(&mut self) -> bool {
        let until = Instant::now() + WAIT;
        while self.running() {
            if Instant::now() >= until {
                return false;
            }
            std::thread::sleep(LOOK);
        }
        true
    }
    fn log(&mut self) -> Option<String> {
        fs::read_to_string(&self.log).ok()
    }
    fn forget(&mut self) {
        let _ = fs::remove_file(&self.log);
    }
    fn say(&mut self, line: &str) {
        println!("{line}");
    }
}

pub fn resolved(folder: &str) -> PathBuf {
    let path = std::path::absolute(folder).unwrap_or_else(|_| PathBuf::from(folder));
    fs::canonicalize(&path).unwrap_or(path)
}

#[cfg(test)]
#[path = "../tests/awaited.rs"]
mod tests;
