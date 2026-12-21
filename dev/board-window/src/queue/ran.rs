use crate::error::Error;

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

    pub(super) fn failed(why: String) -> Ran {
        Ran {
            status: 1,
            stdout: String::new(),
            stderr: why,
        }
    }
}
