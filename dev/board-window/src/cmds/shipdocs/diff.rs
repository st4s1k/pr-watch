use regex::Regex;
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;
use std::sync::LazyLock;

pub type Added = (String, usize, String);

static HUNK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^@@ -[0-9]+(?:,[0-9]+)? \+([0-9]+)").expect("a fixed pattern"));
const LOOKS: &str = "tests/looks/";

pub struct Diff;

impl Diff {
    pub fn is_look(name: &str) -> bool {
        name.starts_with(LOOKS) && name.ends_with(".png")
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
            if let Some(start) = HUNK.captures(line) {
                number = Some(start[1].parse::<usize>().unwrap_or(0));
            } else if let (Some(n), Some(text)) = (number, line.strip_prefix('+')) {
                found.push((name.to_string(), n, text.to_string()));
                number = Some(n + 1);
            }
        }
        found
    }

    fn git(wt: &Path, args: &[&str]) -> String {
        let ran = Command::new("git")
            .args(["--literal-pathspecs", "-c", "core.quotePath=false", "-C"])
            .arg(wt)
            .args(args)
            .output();
        ran.ok()
            .filter(|out| out.status.success())
            .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
            .unwrap_or_default()
    }

    fn new_files(wt: &Path, paths: &[&str]) -> Vec<String> {
        Self::names(&Self::git(
            wt,
            &[
                &["ls-files", "-z", "--others", "--exclude-standard", "--"][..],
                paths,
            ]
            .concat(),
        ))
    }

    pub fn looks(wt: &Path) -> BTreeSet<String> {
        Self::names(&Self::git(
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
        ))
        .into_iter()
        .filter(|name| Self::is_look(name))
        .collect()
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

    pub fn added(wt: &Path, paths: &[&str]) -> Vec<Added> {
        let mut found = Vec::new();
        for name in Self::new_files(wt, paths) {
            found.extend(
                Self::text_lines(&wt.join(&name))
                    .into_iter()
                    .enumerate()
                    .map(|(i, text)| (name.clone(), i + 1, text)),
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
        ));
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
                ),
                &name,
            ));
        }
        found
    }
}
