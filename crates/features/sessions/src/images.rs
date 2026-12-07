use prw_core::log;
use prw_core::programs::Programs;
use prw_core::session::env::DockerEnv;
use prw_types::statedir::StateDir;

pub struct Images<'a> {
    state_dir: &'a StateDir,
    programs: &'a dyn Programs,
}

impl<'a> Images<'a> {
    pub fn of(state_dir: &'a StateDir, programs: &'a dyn Programs) -> Self {
        Self {
            state_dir,
            programs,
        }
    }

    pub fn prune(&self) {
        let Ok(answer) = self
            .programs
            .docker_prune(&DockerEnv::new(self.state_dir).vars())
        else {
            return;
        };
        if let Some((count, freed)) = Images::removed(&answer) {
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
