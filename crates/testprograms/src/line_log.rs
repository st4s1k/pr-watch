use std::fmt::Display;
use std::io::Write;
use std::path::PathBuf;

pub struct LineLog(PathBuf);

impl LineLog {
    pub fn at(path: impl Into<PathBuf>) -> Self {
        Self(path.into())
    }

    pub fn append(&self, line: impl Display) -> std::io::Result<()> {
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.0)
            .and_then(|mut file| file.write_all(format!("{line}\n").as_bytes()))
            .map_err(|why| std::io::Error::new(why.kind(), format!("{}: {why}", self.0.display())))
    }
}
