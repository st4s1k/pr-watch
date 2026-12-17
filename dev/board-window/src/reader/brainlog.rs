use std::path::PathBuf;

#[derive(Clone)]
pub struct BrainLog {
    pub sid: String,
    pub log: PathBuf,
    pub mtime: i64,
    pub len: u64,
}

impl BrainLog {
    pub fn stamp(&self) -> String {
        format!("{}:{}", self.len, self.mtime)
    }
}
