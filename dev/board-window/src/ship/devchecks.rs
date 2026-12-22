use super::process::Process;
use super::release::ShipRelease as _;
use super::short;
use super::world::Real;
use crate::cmds::check::PARTS;
use crate::cmds::claudemod::ClaudeMod;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub type Run<'a> = &'a mut dyn FnMut(&[String], &Path, bool) -> i32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DevEnd {
    Passed,
    Red { bad: Vec<String>, log: String },
    NoFolder,
}

impl DevEnd {
    pub fn no_folder(which: &str, sha: &str) -> String {
        format!(
            "  the {which} folder could not be put at {} for the dev checks: stopping",
            short(sha)
        )
    }
}

pub trait DevParts {
    fn dev_parts(&self, sha: &str, parts: &[&str]) -> DevEnd;
}

pub struct CheckParts;

impl CheckParts {
    pub fn asked_by(files: Option<&[String]>) -> Vec<&'static str> {
        let changed = |wanted: fn(&str) -> bool| {
            files.is_none_or(|files| files.iter().any(|path| wanted(path)))
        };
        let settle = changed(|path| path.starts_with("dev/settle-mod/"));
        let any_mod = changed(ClaudeMod::any_holds);
        let python = changed(|path| {
            path.starts_with("dev/") && Path::new(path).extension().is_some_and(|e| e == "py")
        });
        PARTS
            .into_iter()
            .filter(|part| match *part {
                "tests" | "plugin" => settle,
                "types" => any_mod,
                "readers" => python,
                "strings" => true,
                _ => false,
            })
            .collect()
    }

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

pub struct DevChecks<'a> {
    pub ship: &'a Real,
    pub dev: &'a Path,
    pub sha: &'a str,
    pub log: &'a Path,
    pub program: &'a dyn Fn() -> Command,
}

impl DevChecks<'_> {
    pub fn run(&self, parts: &[&str], append: bool) -> DevEnd {
        let mut flakes = vec![];
        let passed = CheckParts::run(
            &mut |parts, log, append| self.start(parts, log, append),
            parts,
            self.log,
            append,
            &mut |parts| flakes.extend_from_slice(parts),
        );
        self.keep_flakes(&flakes);
        if passed {
            return DevEnd::Passed;
        }
        let mut bad = CheckParts::failed(&fs::read_to_string(self.log).unwrap_or_default());
        if bad.is_empty() {
            bad = parts.iter().map(ToString::to_string).collect();
        }
        DevEnd::Red {
            bad,
            log: self.log.display().to_string(),
        }
    }

    fn start(&self, parts: &[String], log: &Path, append: bool) -> i32 {
        let _ = log.parent().map(fs::create_dir_all);
        let out = if append {
            fs::OpenOptions::new().create(true).append(true).open(log)
        } else {
            fs::File::create(log)
        };
        let Ok((out, err)) = out.and_then(|out| Ok((out.try_clone()?, out))) else {
            return -1;
        };
        let mut check = (self.program)();
        check
            .args(["check", "--no-update"])
            .args(parts)
            .current_dir(self.dev)
            .stdin(Stdio::null())
            .stdout(out)
            .stderr(err);
        Process::own_env(&mut check);
        check.env("PR_WATCH_TOOLS", self.dev);
        check
            .status()
            .ok()
            .and_then(|status| status.code())
            .unwrap_or(-1)
    }

    fn keep_flakes(&self, parts: &[String]) {
        if parts.is_empty() {
            return;
        }
        let (at, sha) = (crate::queue::Queue::now(), short(self.sha));
        let path = self.ship.state("flaky.log");
        if let Ok(mut log) = fs::OpenOptions::new().create(true).append(true).open(path) {
            for part in parts {
                drop(writeln!(log, "{at} {sha} check-part:{part}"));
            }
        }
        self.ship.say(&format!(
            "  check part(s) {} failed, then passed alone: named in flaky.log",
            parts.join(" ")
        ));
    }
}
