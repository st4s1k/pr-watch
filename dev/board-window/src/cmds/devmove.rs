use crate::cmds::devhome::DevHome;
use crate::control::runners::{ERRORS, HEALTH, TESTS, WATCHDOG};
use crate::control::worker::LaneWorker;
use crate::control::Tmux;
use crate::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Step {
    from: PathBuf,
    to: PathBuf,
}

pub struct DevMove {
    pub tools: PathBuf,
    pub repo: PathBuf,
    pub home: PathBuf,
}

impl DevMove {
    pub fn of(tools: &Path) -> Option<DevMove> {
        let repo = tools.join("..");
        let clone = tools.join("board-window/Cargo.toml").is_file() && repo.join(".git").is_dir();
        clone.then(|| DevMove {
            tools: tools.to_path_buf(),
            repo,
            home: DevHome::mac().to_path_buf(),
        })
    }

    pub fn pending(&self) -> bool {
        self.home != self.tools && self.has_work()
    }

    fn has_work(&self) -> bool {
        let (steps, emptied) = self.steps();
        !steps.is_empty() || !emptied.is_empty()
    }

    fn same(a: &Path, b: &Path) -> bool {
        let one_file =
            matches!((fs::canonicalize(a), fs::canonicalize(b)), (Ok(x), Ok(y)) if x == y);
        !one_file && matches!((fs::read(a), fs::read(b)), (Ok(x), Ok(y)) if x == y)
    }

    fn children(dir: &Path, keep: impl Fn(&str) -> bool) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| keep(n))
            .collect();
        names.sort();
        names
    }

    fn add(from: PathBuf, to: PathBuf, steps: &mut Vec<Step>, emptied: &mut Vec<PathBuf>) {
        if !from.exists() {
            return;
        }
        let whole = from.join(".git").exists() || from.file_name().is_some_and(|n| n == "state");
        if from.is_file() && to.is_file() && Self::same(&from, &to) {
            emptied.push(from);
        } else if !whole && to.is_dir() && from.is_dir() {
            for name in Self::children(&from, |_| true) {
                Self::add(from.join(&name), to.join(&name), steps, emptied);
            }
            emptied.push(from);
        } else {
            steps.push(Step { from, to });
        }
    }

    fn steps(&self) -> (Vec<Step>, Vec<PathBuf>) {
        let (t, h) = (&self.tools, &self.home);
        let (mut steps, mut emptied) = (Vec::new(), Vec::new());
        let mut add = |from: PathBuf, to: PathBuf| Self::add(from, to, &mut steps, &mut emptied);
        for name in Self::children(&t.join("usage"), |n| {
            Path::new(n).extension().is_some_and(|e| e == "json")
        }) {
            add(t.join("usage").join(&name), h.join("usage").join(&name));
        }
        for name in ["sessions", "topics", "shots"] {
            add(t.join(name), h.join(name));
        }
        for name in Self::children(&t.join("mockups"), |_| true) {
            add(t.join("mockups").join(&name), h.join("mockups").join(&name));
        }
        add(
            t.join("pictures/neutral-words.local.txt"),
            h.join("neutral-words.local.txt"),
        );
        add(t.join("queue"), h.join("queue"));
        add(t.join("state"), h.join("state"));
        (steps, emptied)
    }

    fn go(&self, from: &Path, to: &Path) -> Result<(), Error> {
        let queue = from.join(".git").exists();
        let moved = if queue {
            Command::new("git")
                .arg("-C")
                .arg(&self.repo)
                .args(["worktree", "move"])
                .arg(from)
                .arg(to)
                .output()
                .map(|o| o.status.success())
        } else {
            fs::rename(from, to).map(|()| true)
        };
        match moved {
            Ok(true) => Ok(()),
            _ => Err(Error::Failed(format!(
                "{} did not move to {}",
                from.display(),
                to.display()
            ))),
        }
    }

    pub fn run(&self) -> Result<Vec<String>, Error> {
        if self.home == self.tools {
            return Ok(vec![]);
        }
        let (steps, emptied) = self.steps();
        if let Some(clash) = steps.iter().find(|s| s.to.exists()) {
            return Err(Error::Refused(format!(
                "{} is there already (and {} too): nothing moved, merge them by hand",
                clash.to.display(),
                clash.from.display()
            )));
        }
        let mut done: Vec<&Step> = Vec::new();
        for step in &steps {
            let made = fs::create_dir_all(step.to.parent().unwrap_or(&self.home))
                .map_err(|e| Error::Failed(e.to_string()))
                .and_then(|()| self.go(&step.from, &step.to));
            if let Err(e) = made {
                for back in done.iter().rev() {
                    let _ = self.go(&back.to, &back.from);
                }
                return Err(e);
            }
            done.push(step);
        }
        for dir in emptied.iter().chain([&self.tools.join("usage")]) {
            if fs::remove_dir(dir).is_err() && dir.is_file() {
                let _ = fs::remove_file(dir);
            }
        }
        Ok(steps
            .iter()
            .map(|s| format!("moved {} to {}", s.from.display(), s.to.display()))
            .collect())
    }

    pub fn may_run(tools: &Path, tmux: &dyn Tmux) -> bool {
        let state = tools.join("state");
        let stopped = fs::read_to_string(state.join("STOPPED")).unwrap_or_default();
        let idle =
            !state.join("queue.log").exists() || stopped.lines().any(|l| l.starts_with("ended "));
        let runs = |name: &String| {
            LaneWorker::of_tmux(name).is_some()
                || [ERRORS, HEALTH, TESTS, WATCHDOG].contains(&name.as_str())
        };
        idle && tmux.listed().is_ok_and(|up| !up.iter().any(runs))
    }
}
