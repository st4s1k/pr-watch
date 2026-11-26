use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;

pub struct Redact;

impl Redact {
    pub fn line(line: &str, secret: &str) -> String {
        if secret.is_empty() {
            line.to_string()
        } else {
            line.replace(secret, "***")
        }
    }

    pub fn copy(from: impl Read, to: &Path, secret: &str) {
        let Ok(mut file) = OpenOptions::new().create(true).append(true).open(to) else {
            return;
        };
        let mut lines = BufReader::new(from);
        let mut raw = Vec::new();
        while lines.read_until(b'\n', &mut raw).is_ok_and(|read| read > 0) {
            let text = String::from_utf8_lossy(&raw).into_owned();
            let _ = file.write_all(Self::line(&text, secret).as_bytes());
            raw.clear();
        }
    }
}
