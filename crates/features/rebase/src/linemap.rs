//! Where a line of a file at one head is at another (`git diff -U0` between them): a private review's finding follows
//! main's changes when the review moves to a rebased head.
use std::path::Path;

use prw_core::git::Git;

/// Two heads of a worktree, to follow a line of a file from the old one to the new one.
pub struct LineMap<'a> {
    pub git: &'a Git,
    pub folder: &'a Path,
    pub old: &'a str,
    pub new: &'a str,
}

impl LineMap<'_> {
    /// A hunk header `@@ -a,b +c,d @@` as (a, b, c, d); an omitted count is 1.
    fn hunk(line: &str) -> Option<[i64; 4]> {
        let rest = line.strip_prefix("@@ -")?;
        let (old, rest) = rest.split_once(" +")?;
        let (new, _) = rest.split_once(" @@")?;
        let range = |text: &str| -> Option<(i64, i64)> {
            match text.split_once(',') {
                Some((start, count)) => Some((start.parse().ok()?, count.parse().ok()?)),
                None => Some((text.parse().ok()?, 1)),
            }
        };
        let ((a, b), (c, d)) = (range(old)?, range(new)?);
        Some([a, b, c, d])
    }

    /// Where line `line` of `path` at `old` is at `new`: main's changes moved it; a line main changed itself goes to the
    /// start of that change. A diff git cannot make leaves the line where it is.
    pub fn moved(&self, path: &str, line: u32) -> u32 {
        let LineMap {
            git,
            folder,
            old,
            new,
        } = *self;
        let args = [
            "diff",
            "-U0",
            "--no-color",
            "--no-ext-diff",
            old,
            new,
            "--",
            path,
        ];
        let Ok(out) = git.run(folder, &args) else {
            return line;
        };
        let at = i64::from(line);
        let mut shift = 0;
        for [a, b, c, d] in out.lines().filter_map(Self::hunk) {
            if (b > 0 && at < a) || (b == 0 && at <= a) {
                break;
            }
            if b > 0 && at < a + b {
                return u32::try_from(c.max(1)).unwrap_or(line);
            }
            shift = (if d > 0 { c + d } else { c + 1 }) - (if b > 0 { a + b } else { a + 1 });
        }
        u32::try_from((at + shift).max(1)).unwrap_or(line)
    }
}
