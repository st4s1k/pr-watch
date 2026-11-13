//! The Docker images a session's builds left without a name: a service's Maven `package` tags its image, and the one
//! that had the tag is left unnamed. When a session ends, its Docker forgets them (`docker image prune -f`: only the
//! unnamed images no container uses). Docker that is missing, down, failing or slow is given up on, silently.
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use prw_core::log;
use prw_core::session::env::DockerEnv;
use prw_core::statedir::StateDir;

/// How long Docker may take before it counts as not answering.
const WAIT: Duration = Duration::from_secs(20);

/// The Docker of the session whose state folder this is.
pub struct Images<'a>(&'a StateDir);

impl<'a> Images<'a> {
    pub fn of(state_dir: &'a StateDir) -> Self {
        Self(state_dir)
    }

    /// Removes the session's unnamed unused images and logs how many went and how much room came back (nothing logged
    /// when none went). It reaches the Docker the session used (its `DOCKER_HOST`).
    #[allow(clippy::disallowed_methods)] // runs Docker, an outside program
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
        if let Some((count, freed)) = removed(&String::from_utf8_lossy(&out.stdout)) {
            log::action(&format!(
                "docker: removed {count} unnamed images, {freed} freed"
            ));
        }
    }
}

/// How many images the prune's answer says went, and the room it says came back; nothing when none went.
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

#[cfg(test)]
mod tests {
    use super::removed;

    #[test]
    fn the_answer_names_the_count_and_the_room() {
        let answer = "Deleted Images:\ndeleted: sha256:a\ndeleted: sha256:b\n\nTotal reclaimed space: 1.4GB\n";
        assert_eq!(removed(answer), Some((2, "1.4GB".into())));
        assert_eq!(removed("Total reclaimed space: 0B\n"), None);
    }
}
