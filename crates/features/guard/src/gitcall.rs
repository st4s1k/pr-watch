//! git: the reads every session has, in its folder; the few writes its kind has; never a push.
use std::path::Path;

use prw_core::action::Word;
use prw_core::lent::Lent;
use prw_core::statedir::StateDir;

use crate::keptoff::KeptOff;
use crate::pass::Pass;
use crate::tools::ToolCall;
use crate::Error;

const READS: [&str; 12] = [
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
const RESTORE_ONLY: &str =
    "git checkout runs only as `git checkout HEAD -- <path>` and git restore only as `git restore <path>`, each path in your folder";
/// Options that run a command or write a file, refused after any allowed start.
const DENIED: [&str; 6] = [
    "--output",
    "--upload-pack",
    "--open-files-in-pager",
    "--ext-diff",
    "--textconv",
    "--no-index",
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

/// A `git` call: the folder it runs in (`-C <folder>`) and the words after it.
pub(crate) struct GitCall<'a> {
    call: &'a ToolCall<'a>,
    folder: &'a Path,
    args: &'a [String],
}

impl<'a> GitCall<'a> {
    /// `args` are the words after `git`.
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
            return Err(
                "git's own options (-c, --git-dir) can run commands; leave them out".into(),
            );
        }
        if sub == "push" {
            return Err(Error::Refused(self.push_line()));
        }
        if self.is_lent() {
            return Ok(Pass::Lent);
        }
        if let Some(line) = KeptOff::line(&format!("git {sub}")) {
            return Err(Error::KeptOff(line));
        }
        let remote_read = sub == "remote" && is_remote_read(&args[1..]);
        let branch_read = sub == "branch" && is_branch_read(&args[1..]);
        if !READS.contains(&sub.as_str())
            && !remote_read
            && !branch_read
            && !spec.git_writes.contains(&sub.as_str())
        {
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
        if let Some(option) = args
            .iter()
            .find(|arg| DENIED.iter().any(|denied| arg.contains(denied)))
        {
            return Err(Error::Refused(format!(
                "{option} can write a file or run a command; leave it out"
            )));
        }
        if !call
            .limits
            .may_write(&self.folder.to_string_lossy(), &call.cwd)
        {
            return Err("git runs only in your own folder".into());
        }
        Ok(Pass::Plain)
    }

    /// `update-index` only as `--chmod=+x <path>…`, each path inside the session's own folder.
    fn chmod_x(&self, rest: &[String]) -> Result<(), Error> {
        match rest {
            [flag, paths @ ..] if flag == "--chmod=+x" => self.inside(paths, CHMOD_ONLY),
            _ => Err(CHMOD_ONLY.into()),
        }
    }

    /// Put a file back as HEAD has it: `checkout HEAD -- <path>…` or `restore <path>…`, nothing else.
    fn put_back(&self) -> Result<(), Error> {
        match self.args {
            [sub, head, dashes, paths @ ..]
                if sub == "checkout" && head == "HEAD" && dashes == "--" =>
            {
                self.inside(paths, RESTORE_ONLY)
            }
            [sub, paths @ ..] if sub == "restore" => self.inside(paths, RESTORE_ONLY),
            _ => Err(RESTORE_ONLY.into()),
        }
    }

    /// At least one path, each inside the session's own folder; `refused` is the line otherwise.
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

    /// A rebase or a cherry-pick a handed change lends (`prw_core::lent`), in the folder it names or the one it runs in.
    fn is_lent(&self) -> bool {
        let cwd = &self.call.cwd;
        let words: Vec<String> = std::iter::once("git".to_string())
            .chain(self.args.iter().cloned())
            .collect();
        self.call
            .limits
            .may_write(&self.folder.to_string_lossy(), cwd)
            && StateDir::find(None)
                .is_ok_and(|state| Lent::new(&state).allows(&cwd.join(self.folder), &words))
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
                "PR Watch pushes, you do not: stage your files and run `prw {}`",
                word.name
            ),
            None => "PR Watch pushes, you do not".into(),
        }
    }
}
