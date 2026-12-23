use crate::Error;
use lazy_regex::regex;
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Added {
    pub name: String,
    pub line: usize,
    pub text: String,
}

const LOOKS: &str = "tests/looks/";

pub struct Diff;

impl Diff {
    pub fn is_look(name: &str) -> bool {
        name.starts_with(LOOKS) && Path::new(name).extension().is_some_and(|e| e == "png")
    }

    fn names(text: &str) -> Vec<String> {
        text.split('\0')
            .filter(|name| !name.is_empty())
            .map(String::from)
            .collect()
    }

    fn lines(text: &str) -> Vec<&str> {
        if text.is_empty() {
            Vec::new()
        } else {
            text.strip_suffix('\n')
                .unwrap_or(text)
                .split('\n')
                .collect()
        }
    }

    pub fn new_lines(diff: &str, name: &str) -> Vec<Added> {
        let mut found = Vec::new();
        let mut number = None;
        for line in Self::lines(diff) {
            if let Some(start) = regex!(r"^@@ -[0-9]+(?:,[0-9]+)? \+([0-9]+)").captures(line) {
                number = Some(start[1].parse::<usize>().unwrap_or(0));
            } else if let (Some(n), Some(text)) = (number, line.strip_prefix('+')) {
                found.push(Added {
                    name: name.to_string(),
                    line: n,
                    text: text.to_string(),
                });
                number = Some(n + 1);
            }
        }
        found
    }

    fn git(wt: &Path, args: &[&str]) -> Result<String, Error> {
        let ran = Command::new("git")
            .args(["--literal-pathspecs", "-c", "core.quotePath=false", "-C"])
            .arg(wt)
            .args(args)
            .output()
            .map_err(|e| Error::Failed(e.to_string()))?;
        if ran.status.success() {
            Ok(String::from_utf8_lossy(&ran.stdout).into_owned())
        } else {
            let err = String::from_utf8_lossy(&ran.stderr);
            let first = err
                .lines()
                .map(str::trim)
                .find(|line| !line.is_empty())
                .map_or_else(|| format!("git exited with {}", ran.status), String::from);
            Err(Error::Failed(first))
        }
    }

    fn new_files(wt: &Path, paths: &[&str]) -> Result<Vec<String>, Error> {
        Ok(Self::names(&Self::git(
            wt,
            &[
                &["ls-files", "-z", "--others", "--exclude-standard", "--"][..],
                paths,
            ]
            .concat(),
        )?))
    }

    pub fn looks(wt: &Path) -> Result<BTreeSet<String>, Error> {
        Ok(Self::names(&Self::git(
            wt,
            &[
                "ls-files",
                "-z",
                "--others",
                "--ignored",
                "--exclude-standard",
                "--",
                LOOKS,
            ],
        )?)
        .into_iter()
        .filter(|name| Self::is_look(name))
        .collect())
    }

    fn text_lines(path: &Path) -> Vec<String> {
        let data = std::fs::read(path).unwrap_or_default();
        if data.contains(&0) {
            Vec::new()
        } else {
            Self::lines(&String::from_utf8_lossy(&data))
                .into_iter()
                .map(String::from)
                .collect()
        }
    }

    pub fn added(wt: &Path, paths: &[&str]) -> Result<Vec<Added>, Error> {
        let mut found = Vec::new();
        for name in Self::new_files(wt, paths)? {
            found.extend(
                Self::text_lines(&wt.join(&name))
                    .into_iter()
                    .enumerate()
                    .map(|(i, text)| Added {
                        name: name.clone(),
                        line: i + 1,
                        text,
                    }),
            );
        }
        let touched = Self::names(&Self::git(
            wt,
            &[
                &[
                    "diff",
                    "-z",
                    "--name-only",
                    "--no-renames",
                    "--diff-filter=AM",
                    "HEAD",
                    "--",
                ][..],
                paths,
            ]
            .concat(),
        )?);
        for name in touched {
            found.extend(Self::new_lines(
                &Self::git(
                    wt,
                    &[
                        "diff",
                        "-U0",
                        "--no-color",
                        "--no-ext-diff",
                        "--no-renames",
                        "HEAD",
                        "--",
                        &name,
                    ],
                )?,
                &name,
            ));
        }
        Ok(found)
    }
}
