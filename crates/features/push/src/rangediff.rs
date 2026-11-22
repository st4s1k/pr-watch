//! What `git range-diff` says about a rebase: whether the PR's own patches stayed the same, and in which files they
//! changed. A rebase keeps its commits, so each one is paired with its old self (`--creation-factor=100`) however
//! much its patch moved.
use std::path::Path;

use prw_core::git::{Failed, Git};

/// How a rebase left the PR's patches. `same`: true when every commit's patch is unchanged, false when one changed,
/// None when git could not tell. `files`: the PR's own files whose patches changed.
#[derive(Debug, PartialEq, Eq)]
pub struct Compared {
    pub same: Option<bool>,
    /// True when every pair is `=` or `!` (each patch has its match; none only old, none only new); None when no pair.
    pub paired: Option<bool>,
    pub files: Vec<String>,
}

/// The commits of `base..head`.
#[derive(Clone, Copy)]
pub struct Span<'a> {
    pub base: &'a str,
    pub head: &'a str,
}

impl Compared {
    /// The patches of `old_base..old_head` against those of `new_base..new_head`.
    pub fn compare(git: &Git, folder: &Path, old: Span, new: Span) -> Compared {
        let Ok(out) = Self::run(git, folder, old, new) else {
            return Compared {
                same: None,
                paired: None,
                files: vec![],
            };
        };
        let mut compared = Self::of_output(git, folder, &out, old, new);
        // `git range-diff` skips a merge commit, and a merge can hold any edit: a span with one has no "same"
        if compared.same == Some(true) {
            let merges = [old, new].map(|span| Self::merges(git, folder, span));
            if merges.contains(&None) {
                compared.same = None;
            } else if merges.contains(&Some(true)) {
                compared.same = Some(false);
            }
        }
        compared
    }

    /// Whether `base..head` holds a merge commit; None when git could not tell.
    fn merges(git: &Git, folder: &Path, span: Span) -> Option<bool> {
        let range = format!("{}..{}", span.base, span.head);
        git.run(folder, &["rev-list", "--merges", "--max-count=1", &range])
            .ok()
            .map(|listed| !listed.trim().is_empty())
    }

    /// The compare of the range-diff's output `out`.
    fn of_output(git: &Git, folder: &Path, out: &str, old: Span, new: Span) -> Compared {
        let (
            Span {
                base: old_base,
                head: old_head,
            },
            Span {
                base: new_base,
                head: new_head,
            },
        ) = (old, new);
        // a commit of the old range that the new base holds already (itself, or merged under another sha) is no change
        let kept: Option<Vec<String>> = git
            .run(folder, &["cherry", new_base, old_head, old_base])
            .ok()
            .map(|listed| {
                listed
                    .lines()
                    .filter_map(|line| line.strip_prefix("+ ").map(String::from))
                    .collect()
            });
        let mut touched: Vec<String> = Vec::new();
        for (base, head) in [(old_base, old_head), (new_base, new_head)] {
            let listed = git.run(folder, &["diff", "--name-only", "--no-renames", base, head]);
            touched.extend(listed.unwrap_or_default().lines().map(String::from));
        }
        Self::read(out, &touched, kept.as_deref())
    }

    /// `git range-diff` of the old span against the new, each commit paired with its old self.
    fn run(git: &Git, folder: &Path, old: Span, new: Span) -> Result<String, Failed> {
        let (old, new) = (
            format!("{}..{}", old.base, old.head),
            format!("{}..{}", new.base, new.head),
        );
        git.run(
            folder,
            &[
                "range-diff",
                "--no-color",
                "--creation-factor=100",
                &old,
                &new,
            ],
        )
    }

    /// Each commit pair of the range-diff as its mark (`=` same, `!` changed, `<` only old, `>` only new) and its line.
    pub fn pairs(
        git: &Git,
        folder: &Path,
        old: Span,
        new: Span,
    ) -> Result<Vec<(char, String)>, Failed> {
        let out = Self::run(git, folder, old, new)?;
        Ok(out
            .lines()
            .filter_map(|line| Self::pair(line).map(|(_, mark)| (mark, line.trim().to_string())))
            .collect())
    }

    /// The one commit pair a range-diff line names: the sha and the mark (`=` same, `!` changed, `<` only old, `>` only
    /// new). Its lines are `1:  acb08b9 ! 1:  0e95312 subject`.
    fn pair(line: &str) -> Option<(&str, char)> {
        let text = line.trim_start_matches(' ');
        if line.len() - text.len() > 3 {
            return None;
        }
        let (index, rest) = text.split_once(':')?;
        let numbered = !index.is_empty() && index.bytes().all(|b| b.is_ascii_digit());
        if !(numbered || index == "-") || !rest.starts_with(char::is_whitespace) {
            return None;
        }
        let mut words = rest.split_whitespace();
        let (sha, mark) = (words.next()?, words.next()?);
        let mut marks = mark.chars();
        let one = marks.next().filter(|_| marks.next().is_none())?;
        "=!<>".contains(one).then_some((sha, one))
    }

    /// The PR's file a section or a hunk names: `a.txt (new)` is a.txt, `old.txt => new.txt` is new.txt, `a.txt: <a line of
    /// its code>` (range-diff's hunk) is a.txt. A name the PR does not touch is none of its files (a line of code that
    /// looks like a section).
    fn path<'a>(section: &str, touched: &'a [String]) -> Option<&'a String> {
        let named = match section.strip_suffix(')').and_then(|s| s.rsplit_once(" (")) {
            Some((name, how))
                if how == "new" || how == "deleted" || how.starts_with("mode change ") =>
            {
                name
            }
            _ => section,
        };
        let name = named.rsplit(" => ").next().unwrap_or(named);
        touched.iter().find(|file| *file == name).or_else(|| {
            let mut longest: Vec<&String> = touched.iter().collect();
            longest.sort_by_key(|file| std::cmp::Reverse(file.len()));
            longest
                .into_iter()
                .find(|file| name.starts_with(&format!("{file}: ")))
        })
    }

    /// The files a changed pair's own lines name: a ` ## file ##` section of its patch, or range-diff's `@@ file: ...`.
    fn read(out: &str, touched: &[String], kept: Option<&[String]>) -> Compared {
        let (mut marks, mut files): (Vec<char>, Vec<String>) = (Vec::new(), Vec::new());
        let (mut changed, mut current): (bool, Option<&String>) = (false, None);
        for line in out.lines() {
            if let Some((sha, mark)) = Self::pair(line) {
                // one only the old side lists that the new base does not hold is not a change
                let skipped = mark == '<'
                    && kept.is_some_and(|shas| !shas.iter().any(|kept| kept.starts_with(sha)));
                if !skipped {
                    marks.push(mark);
                }
                (changed, current) = (mark == '!', None);
                continue;
            }
            let Some(body) = line.strip_prefix("    ").filter(|_| changed) else {
                continue;
            };
            if let Some(hunk) = body.strip_prefix("@@") {
                if !hunk.trim().is_empty() {
                    current = Self::path(hunk.trim(), touched);
                }
                continue;
            }
            let (mark, inner) = body.split_at(body.chars().next().map_or(0, char::len_utf8));
            let section = inner
                .strip_prefix(" ## ")
                .and_then(|rest| rest.strip_suffix(" ##"));
            if let Some(found) = section.and_then(|name| Self::path(name, touched)) {
                current = Some(found);
            }
            if let Some(file) =
                current.filter(|file| (mark == "+" || mark == "-") && !files.contains(file))
            {
                files.push(file.clone());
            }
        }
        Compared {
            paired: (!marks.is_empty()).then(|| marks.iter().all(|mark| "=!".contains(*mark))),
            same: (!marks.is_empty()).then(|| marks.iter().all(|mark| *mark == '=')),
            files: if marks.is_empty() { vec![] } else { files },
        }
    }
}

#[cfg(test)]
#[path = "tests/rangediff.rs"]
mod tests;
