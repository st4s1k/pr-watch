use std::io;
use std::path::PathBuf;
use std::sync::OnceLock;

#[derive(Default)]
pub struct Job<'a> {
    pub job: &'a str,
    pub ticket: &'a str,
    pub pr: &'a str,
}

#[derive(Default)]
pub struct Setup {
    pub dir: Option<PathBuf>,
    pub env: Vec<(String, String)>,
    pub unset: Vec<String>,
}

static PROGRAM: OnceLock<PathBuf> = OnceLock::new();

pub fn use_program(path: PathBuf) {
    let _ = PROGRAM.set(path);
}

pub fn program() -> io::Result<PathBuf> {
    match PROGRAM.get() {
        Some(path) => Ok(path.clone()),
        None => std::env::current_exe(),
    }
}
