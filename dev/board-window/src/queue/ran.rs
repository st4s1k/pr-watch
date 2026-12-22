use crate::error::Error;
use std::time::Duration;

const FAILED_PUSH: &str = "error: failed to push some refs";
const REFUSAL_LIMIT: usize = 300;

pub struct Ran {
    pub status: i32,
    pub stdout: String,
    pub stderr: String,
}

impl Ran {
    pub fn ok(&self) -> bool {
        self.status == 0
    }

    pub fn error(&self, command: &str) -> Error {
        Error::Failed(
            self.stderr
                .lines()
                .map(str::trim)
                .find(|line| !line.is_empty())
                .map_or_else(|| format!("git {command} gave no answer"), str::to_string),
        )
    }

    pub fn refusal(&self) -> String {
        let (before, stopped) = match self.stderr.split_once(FAILED_PUSH) {
            Some((before, _)) => (before, true),
            None => (self.stderr.as_str(), false),
        };
        let lines = || before.lines().map(str::trim).filter(|l| !l.is_empty());
        let verdict = lines()
            .rfind(|l| stopped || l.starts_with("fatal: ") || l.starts_with("error: "))
            .or_else(|| lines().next_back())
            .unwrap_or("git gave no reason");
        let remote = lines().filter(|l| l.starts_with("remote: ") && *l != verdict);
        let said: Vec<&str> = std::iter::once(verdict).chain(remote).collect();
        said.join("; ").chars().take(REFUSAL_LIMIT).collect()
    }

    pub(crate) fn stopped(limit: Duration, stdout: String, said: &str) -> Ran {
        let gap = if said.is_empty() || said.ends_with('\n') {
            ""
        } else {
            "\n"
        };
        Ran {
            status: 1,
            stdout,
            stderr: format!("{said}{gap}fatal: no answer in {} s\n", limit.as_secs_f64()),
        }
    }

    pub(crate) fn failed(why: String) -> Ran {
        Ran {
            status: 1,
            stdout: String::new(),
            stderr: why,
        }
    }
}
