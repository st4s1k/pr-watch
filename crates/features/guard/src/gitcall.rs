use std::path::Path;

use prw_action::action::Word;
use prw_core::lent::Lent;

use crate::keptoff::KeptOff;
use crate::kinds::PutBack;
use crate::pass::Pass;
use crate::tools::ToolCall;
use crate::Error;

pub(crate) const READS: [&str; 12] = [
    "diff",
    "log",
    "show",
    "status",
    "blame",
    "rev-parse",
    "merge-base",
    "ls-files",
    "ls-tree",
    "cat-file",
    "range-diff",
    "merge-tree",
];
const REMOTE_READS: &str = "remote, remote -v, remote get-url <name>";
const BRANCH_READS: &str =
    "branch, branch -a, -r, -v, -vv, --list, --show-current, --contains <ref>, --merged <ref>";
const BRANCH_FLAGS: [&str; 8] = [
    "-a",
    "--all",
    "-r",
    "--remotes",
    "-v",
    "-vv",
    "--list",
    "--show-current",
];
const BRANCH_AT: [&str; 2] = ["--contains", "--merged"];
const CHMOD_ONLY: &str = "git update-index runs only as --chmod=+x <path> in your folder";
const DENIED: [&str; 12] = [
    "--output",
    "--upload-pack",
    "--open-files-in-pager",
    "--ext-diff",
    "--textconv",
    "--no-index",
    "-O",
    "--contents",
    "--pathspec-from-file",
    "--exclude-from",
    "--exclude-per-directory",
    "--ignore-revs-file",
];

fn is_remote_read(rest: &[String]) -> bool {
    match rest {
        [] => true,
        [flag] => flag == "-v" || flag == "--verbose",
        [get, name] => get == "get-url" && !name.starts_with('-'),
        _ => false,
    }
}

fn is_branch_read(rest: &[String]) -> bool {
    match rest {
        [] => true,
        [flag, at, more @ ..]
            if BRANCH_AT.iter().any(|at_flag| *at_flag == flag) && !at.starts_with('-') =>
        {
            is_branch_read(more)
        }
        [flag, more @ ..] => {
            BRANCH_FLAGS.iter().any(|known| *known == flag) && is_branch_read(more)
        }
    }
}

pub(crate) struct GitCall<'a> {
    call: &'a ToolCall<'a>,
    folder: &'a Path,
    args: &'a [String],
}

impl<'a> GitCall<'a> {
    pub(crate) fn of(call: &'a ToolCall<'a>, args: &'a [String]) -> GitCall<'a> {
        let (folder, args) = match args {
            [flag, folder, rest @ ..] if flag == "-C" => (Path::new(folder.as_str()), rest),
            _ => (Path::new("."), args),
        };
        GitCall { call, folder, args }
    }

    pub(crate) fn check(&self) -> Result<Pass, Error> {
        let (call, args) = (self.call, self.args);
        let spec = &call.limits.spec;
        let Some(sub) = args.first() else {
            return Err("git needs a command".into());
        };
        if sub.starts_with('-') {
            return Err(Error::KeptOff(
                "git's own options (-c, --git-dir) can run commands; leave them out".into(),
            ));
        }
        if sub == "push" {
            return Err(Error::Refused(self.push_line()));
        }
        if self.is_lent() {
            return Ok(Pass::Lent);
        }
        if !call
            .limits
            .may_write(&self.folder.to_string_lossy(), &call.cwd)
        {
            if let Some(tail) = call
                .limits
                .ref_repo_line(&self.folder.to_string_lossy(), &call.cwd)
            {
                return Err(Error::NoGap(format!(
                    "git runs only in your own folder; {tail}"
                )));
            }
        }
        if let Some(line) = KeptOff::line(&format!("git {sub}")) {
            return Err(Error::KeptOff(line.into()));
        }
        let remote_read = sub == "remote" && is_remote_read(&args[1..]);
        let branch_read = sub == "branch" && is_branch_read(&args[1..]);
        let is_read = READS.contains(&sub.as_str()) || remote_read || branch_read;
        if !is_read && !spec.git_writes.contains(&sub.as_str()) {
            return Err(Error::Refused(format!(
                "PR Watch does git {sub}. You may read ({}, {REMOTE_READS}, {BRANCH_READS}){}",
                READS.join(", "),
                if spec.git_writes.is_empty() {
                    String::new()
                } else {
                    format!(" and {}", spec.git_writes.join(", "))
                }
            )));
        }
        if sub == "update-index" {
            self.chmod_x(&args[1..])?;
        }
        if sub == "checkout" || sub == "restore" {
            self.put_back()?;
        }
        if let Some(option) = args[1..]
            .iter()
            .take_while(|arg| arg.as_str() != "--")
            .find(|arg| {
                DENIED.iter().any(|denied| arg.starts_with(denied)) || has_short_orderfile(arg)
            })
        {
            return Err(Error::DeniedOption(option.clone()));
        }
        let folder = self.folder.to_string_lossy();
        let reads_here = is_read && call.limits.may_read(&folder, &call.cwd);
        if !reads_here && !call.limits.may_write(&folder, &call.cwd) {
            return Err("git runs only in your own folder".into());
        }
        Ok(Pass::Plain)
    }

    fn chmod_x(&self, rest: &[String]) -> Result<(), Error> {
        match rest {
            [flag, paths @ ..] if flag == "--chmod=+x" => self.inside(paths, CHMOD_ONLY),
            _ => Err(CHMOD_ONLY.into()),
        }
    }

    fn put_back(&self) -> Result<(), Error> {
        let put_back = self.call.limits.spec.put_back;
        let line = put_back.line();
        match self.args {
            [sub, source, dashes, paths @ ..]
                if sub == "checkout" && put_back.takes(source) && dashes == "--" =>
            {
                self.inside(paths, line)
            }
            [sub, rest @ ..] if sub == "restore" => {
                let paths = Self::restore_paths(rest, put_back, line)?;
                self.inside(paths, line)
            }
            _ => Err(line.into()),
        }
    }

    fn restore_paths(
        mut rest: &'a [String],
        put_back: PutBack,
        line: &str,
    ) -> Result<&'a [String], Error> {
        let mut saw_source = false;
        while let Some((first, tail)) = rest.split_first() {
            if first == "--" {
                return Ok(tail);
            }
            if matches!(first.as_str(), "--staged" | "-S" | "--worktree" | "-W") {
                rest = tail;
                continue;
            }
            let source_and_next = if first == "--source" {
                let Some((source, after)) = tail.split_first() else {
                    return Err(line.into());
                };
                Some((source.as_str(), after))
            } else {
                first.strip_prefix("--source=").map(|source| (source, tail))
            };
            if let Some((source, next)) = source_and_next {
                if saw_source || source.starts_with('-') || !put_back.takes(source) {
                    return Err(line.into());
                }
                saw_source = true;
                rest = next;
                continue;
            }
            if first.starts_with('-') {
                return Err(line.into());
            }
            return Ok(rest);
        }
        Ok(rest)
    }

    fn inside(&self, paths: &[String], refused: &str) -> Result<(), Error> {
        let ToolCall { limits, cwd, .. } = self.call;
        let within = |path: &String| {
            !path.starts_with('-')
                && !path.split(['/', '\\']).any(|part| part == "..")
                && limits.may_write(&cwd.join(self.folder).join(path).to_string_lossy(), cwd)
        };
        if !paths.is_empty() && paths.iter().all(within) {
            Ok(())
        } else {
            Err(refused.into())
        }
    }

    fn is_lent(&self) -> bool {
        let cwd = &self.call.cwd;
        let words: Vec<String> = std::iter::once("git".to_string())
            .chain(self.args.iter().cloned())
            .collect();
        self.call
            .limits
            .may_write(&self.folder.to_string_lossy(), cwd)
            && self
                .call
                .state_dir
                .is_some_and(|state| Lent::new(state).allows(&cwd.join(self.folder), &words))
    }

    fn push_line(&self) -> String {
        let staged = self.call.limits.spec.words.iter().find(|word| {
            matches!(
                word.name,
                Word::FixesStaged | Word::CheckStaged | Word::PrStaged
            )
        });
        match staged {
            Some(word) => format!(
                "PR Watch pushes, you do not: stage your files and run `{} {}`",
                self.call.limits.kind.binary(),
                word.name
            ),
            None => "PR Watch pushes, you do not".into(),
        }
    }
}

fn has_short_orderfile(arg: &str) -> bool {
    let Some(rest) = arg.strip_prefix('-') else {
        return false;
    };
    if rest.is_empty() || rest.starts_with('-') {
        return false;
    }
    for ch in rest.chars() {
        if ch == 'O' {
            return true;
        }
        if matches!(
            ch,
            'S' | 'G' | 'L' | 'U' | 'n' | 'C' | 'M' | 'B' | 'l' | 'X' | 'x'
        ) {
            return false;
        }
    }
    false
}

#[cfg(test)]
#[path = "tests/gitcall.rs"]
mod tests;
