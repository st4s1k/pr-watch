//! git: the reads every session has, in its folder; the few writes its kind has; never a push.
use std::path::Path;

use prw_core::action::Word;
use prw_core::lent::Lent;
use prw_core::statedir::StateDir;

use crate::keptoff;
use crate::limits::Limits;
use crate::pass::Pass;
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

pub fn check(args: &[String], cwd: &Path, limits: &Limits) -> Result<Pass, Error> {
    let (folder, args) = match args {
        [flag, folder, rest @ ..] if flag == "-C" => (Path::new(folder.as_str()), rest),
        _ => (Path::new("."), args),
    };
    let Some(sub) = args.first() else {
        return Err("git needs a command".into());
    };
    if sub.starts_with('-') {
        return Err("git's own options (-c, --git-dir) can run commands; leave them out".into());
    }
    if sub == "push" {
        return Err(Error::Refused(push_line(limits)));
    }
    if is_lent(args, (folder, cwd), limits) {
        return Ok(Pass::Lent);
    }
    if let Some(line) = keptoff::line(&format!("git {sub}")) {
        return Err(Error::KeptOff(line));
    }
    if !READS.contains(&sub.as_str()) && !limits.spec.git_writes.contains(&sub.as_str()) {
        return Err(Error::Refused(format!(
            "PR Watch does git {sub}. You may read ({}){}",
            READS.join(", "),
            if limits.spec.git_writes.is_empty() {
                String::new()
            } else {
                format!(" and {}", limits.spec.git_writes.join(", "))
            }
        )));
    }
    if sub == "update-index" {
        chmod_x(&args[1..], (folder, cwd), limits)?;
    }
    if sub == "checkout" || sub == "restore" {
        put_back(args, folder, cwd, limits)?;
    }
    if let Some(option) = args
        .iter()
        .find(|arg| DENIED.iter().any(|denied| arg.contains(denied)))
    {
        return Err(Error::Refused(format!(
            "{option} can write a file or run a command; leave it out"
        )));
    }
    if !limits.may_write(&folder.to_string_lossy(), cwd) {
        return Err("git runs only in your own folder".into());
    }
    Ok(Pass::Plain)
}

/// `update-index` only as `--chmod=+x <path>…`, each path inside the session's own folder.
fn chmod_x(rest: &[String], (folder, cwd): (&Path, &Path), limits: &Limits) -> Result<(), Error> {
    match rest {
        [flag, paths @ ..] if flag == "--chmod=+x" => {
            inside(paths, folder, cwd, limits, CHMOD_ONLY)
        }
        _ => Err(CHMOD_ONLY.into()),
    }
}

/// Put a file back as HEAD has it: `checkout HEAD -- <path>…` or `restore <path>…`, nothing else.
fn put_back(args: &[String], folder: &Path, cwd: &Path, limits: &Limits) -> Result<(), Error> {
    match args {
        [sub, head, dashes, paths @ ..]
            if sub == "checkout" && head == "HEAD" && dashes == "--" =>
        {
            inside(paths, folder, cwd, limits, RESTORE_ONLY)
        }
        [sub, paths @ ..] if sub == "restore" => inside(paths, folder, cwd, limits, RESTORE_ONLY),
        _ => Err(RESTORE_ONLY.into()),
    }
}

/// At least one path, each inside the session's own folder; `refused` is the line otherwise.
fn inside(
    paths: &[String],
    folder: &Path,
    cwd: &Path,
    limits: &Limits,
    refused: &str,
) -> Result<(), Error> {
    let within = |path: &String| {
        !path.starts_with('-')
            && !path.split(['/', '\\']).any(|part| part == "..")
            && limits.may_write(&cwd.join(folder).join(path).to_string_lossy(), cwd)
    };
    if !paths.is_empty() && paths.iter().all(within) {
        Ok(())
    } else {
        Err(refused.into())
    }
}

/// A rebase or a cherry-pick a handed change lends (`prw_core::lent`), in the folder it names or the one it runs in.
fn is_lent(args: &[String], (folder, cwd): (&Path, &Path), limits: &Limits) -> bool {
    let words: Vec<String> = std::iter::once("git".to_string())
        .chain(args.iter().cloned())
        .collect();
    limits.may_write(&folder.to_string_lossy(), cwd)
        && StateDir::find(None)
            .is_ok_and(|state| Lent::new(&state).allows(&cwd.join(folder), &words))
}

fn push_line(limits: &Limits) -> String {
    let staged = limits.spec.words.iter().find(|word| {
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
