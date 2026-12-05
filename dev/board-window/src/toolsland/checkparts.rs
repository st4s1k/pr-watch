use crate::cmds::check::PARTS;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

pub type Run<'a> = &'a mut dyn FnMut(&[String], &Path, bool) -> i32;

pub struct CheckParts;

impl CheckParts {
    pub fn failed(text: &str) -> Vec<String> {
        let line = text
            .split('\n')
            .rfind(|line| line.starts_with("FAILED:"))
            .unwrap_or("");
        let names: Vec<&str> = line
            .trim_start_matches("FAILED:")
            .split_whitespace()
            .collect();
        if names.iter().all(|name| PARTS.contains(name)) {
            names.into_iter().map(String::from).collect()
        } else {
            vec![]
        }
    }

    pub fn run(
        run: Run,
        parts: &[&str],
        log: &Path,
        append: bool,
        flaky: &mut dyn FnMut(&[String]),
    ) -> bool {
        let parts: Vec<String> = parts.iter().map(std::string::ToString::to_string).collect();
        if run(&parts, log, append) == 0 {
            return true;
        }
        let bad = if parts.len() == 1 {
            parts
        } else {
            Self::failed(&fs::read_to_string(log).unwrap_or_default())
        };
        if bad.is_empty() || bad == ["window"] {
            return false;
        }
        let again = PathBuf::from(format!("{}.rerun", log.display()));
        if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(log) {
            let _ = writeln!(
                file,
                "rerunning {} alone (see {})",
                bad.join(" "),
                again.display()
            );
        }
        if run(&bad, &again, false) != 0 {
            return false;
        }
        flaky(&bad);
        true
    }
}
