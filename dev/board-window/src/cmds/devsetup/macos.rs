use super::Setup;
use crate::which::Which;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const CAP: Duration = Duration::from_secs(5);

pub struct FirstStart;

impl FirstStart {
    fn from_env(name: &str) -> Option<u64> {
        std::env::var(name)
            .ok()
            .filter(|v| !v.is_empty())
            .map(|v| v.parse().unwrap_or(0))
    }

    fn timed(mut cmd: Command) -> Option<u64> {
        let start = Instant::now();
        let mut child = cmd
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        loop {
            if child.try_wait().ok()?.is_some() {
                return Some(u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX));
            }
            if start.elapsed() >= CAP {
                let _ = child.kill();
                let _ = child.wait();
                return Some(u64::try_from(CAP.as_millis()).unwrap_or(u64::MAX));
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn with_new_program(run: impl FnOnce(&Path) -> Option<u64>) -> Option<u64> {
        let dir = std::env::temp_dir().join(format!("prw-first-start-{}", std::process::id()));
        fs::create_dir_all(&dir).ok()?;
        let (source, program) = (dir.join("t.c"), dir.join("t"));
        let timing = fs::write(&source, "int main(void){return 0;}\n")
            .ok()
            .filter(|()| Setup::quiet(Command::new("cc").arg("-o").arg(&program).arg(&source)))
            .and_then(|()| run(&program));
        let _ = fs::remove_dir_all(&dir);
        timing
    }

    pub fn ensure(s: &mut Setup) {
        println!("macOS first-start check");
        let ms = match Self::from_env("PRW_FIRST_START_MS") {
            Some(ms) => ms,
            None => {
                if Which::on_path("cc").is_none() {
                    s.say("no compiler: not timed");
                    return;
                }
                let Some(ms) = Self::with_new_program(|program| Self::timed(Command::new(program)))
                else {
                    s.say("not timed");
                    return;
                };
                ms
            }
        };
        if ms > 1000 {
            s.say(format!("macOS checks each new program before it starts ({} s): add your terminal under System Settings › Privacy & Security › Developer Tools", ms / 1000));
        } else {
            s.say(format!("new programs start at once ({ms} ms)"));
        }
        Self::tmux(s);
    }

    fn tmux(s: &Setup) {
        let ms = match Self::from_env("PRW_FIRST_START_TMUX_MS") {
            Some(ms) => ms,
            None => {
                if Which::on_path("cc").is_none()
                    || !Setup::quiet(Command::new("tmux").arg("has-session"))
                {
                    return;
                }
                let Some(ms) = Self::with_new_program(|program| {
                    let mut cmd = Command::new("tmux");
                    cmd.arg("run-shell").arg(program);
                    Self::timed(cmd)
                }) else {
                    return;
                };
                ms
            }
        };
        if ms > 1000 {
            s.say(format!("the runners' tmux waits {} s for a new program: list /bin/bash and the tmux program under System Settings › Privacy & Security › Developer Tools (your choice)", ms / 1000));
        } else {
            s.say(format!(
                "new programs start at once in the runners' tmux ({ms} ms)"
            ));
        }
    }
}
