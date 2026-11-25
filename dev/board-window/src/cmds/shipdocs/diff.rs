// What a build adds or changes, not committed yet, read with git in its folder: ship-docs runs just before the item's one
// commit. Not the branch since origin/main: an item is built on the one before while that one is tested. The hand check
// asks which lines, the names check which pictures. It was runner/ts/builddiff.ts, builddiff.mjs and lookcheck.ts.
use regex::Regex;
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;
use std::sync::LazyLock;

/// A line the build adds: its file, its number there, its text
pub type Added = (String, usize, String);

static HUNK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^@@ -[0-9]+(?:,[0-9]+)? \+([0-9]+)").expect("a fixed pattern")); // where a part of the diff starts in the new file
const LOOKS: &str = "tests/looks/"; // not shipped in the app, not a docs picture, not in git (.gitignore)

/// What a build adds or changes, as one type
pub struct Diff;

impl Diff {
    /// A file that may be a side-by-side picture: tests/looks/*.png (the caller checks it is a real PNG)
    pub fn is_look(name: &str) -> bool {
        name.starts_with(LOOKS) && name.ends_with(".png")
    }

    /// git's -z output as its names
    fn names(text: &str) -> Vec<String> {
        text.split('\0')
            .filter(|name| !name.is_empty())
            .map(String::from)
            .collect()
    }

    /// Split as git counts lines: on a newline only, not on a form feed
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

    /// The lines a changed file gains, by number, from its `git diff -U0` (one file at a time, so no header to read: a git
    /// setting can change its names, diff.noprefix, diff.mnemonicPrefix)
    pub fn new_lines(diff: &str, name: &str) -> Vec<Added> {
        let mut found = Vec::new();
        let mut number = None; // none before the first part: the header's "+++ b/<name>" is no line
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

    /// git's output in the build folder, or "" when it fails (no commit yet: no diff); a name with * or [ is just a name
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

    /// The files the build adds, not in git yet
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

    /// The side-by-side pictures the build made, in the folder git ignores (tests/looks/), sorted; none are committed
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

    /// A new file's lines; none for a picture, a font or a file gone since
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

    /// Each line the build adds under these paths: every line of a new file, the new lines of a changed one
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
            // added (staged) or changed; a moved file is added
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
