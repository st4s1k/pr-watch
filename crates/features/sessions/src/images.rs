use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use prw_core::log;
use prw_core::session::env::DockerEnv;
use prw_core::statedir::StateDir;

const WAIT: Duration = Duration::from_secs(20);

pub struct Images<'a>(&'a StateDir);

impl<'a> Images<'a> {
    pub fn of(state_dir: &'a StateDir) -> Self {
        Self(state_dir)
    }

    #[allow(clippy::disallowed_methods)]
    pub fn prune(&self) {
        let Ok(mut child) = Command::new("docker")
            .args(["image", "prune", "-f"])
            .envs(DockerEnv::new(self.0).vars())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        else {
            return;
        };
        let ends = Instant::now() + WAIT;
        let done = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status.success(),
                Ok(None) if Instant::now() < ends => std::thread::sleep(Duration::from_millis(25)),
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return;
                }
            }
        };
        let Ok(out) = child.wait_with_output() else {
            return;
        };
        if !done {
            return;
        }
        if let Some((count, freed)) = Images::removed(&String::from_utf8_lossy(&out.stdout)) {
            log::action(&format!(
                "docker: removed {count} unnamed images, {freed} freed"
            ));
        }
    }

    fn removed(answer: &str) -> Option<(usize, String)> {
        let count = answer
            .lines()
            .filter(|line| line.starts_with("deleted:"))
            .count();
        let freed = answer
            .lines()
            .find_map(|line| line.strip_prefix("Total reclaimed space:"))?;
        (count > 0).then(|| (count, freed.trim().to_string()))
    }
}

#[cfg(test)]
#[path = "tests/images.rs"]
mod tests;
