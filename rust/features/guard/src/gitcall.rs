//! git: the reads every session has, in its folder; the few writes its kind has; never a push.
use std::path::Path;

use prw_core::{home, lent};

use crate::limits::Limits;
use crate::Pass;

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
/// Options that run a command or write a file, refused after any allowed start.
const DENIED: [&str; 6] = [
    "--output",
    "--upload-pack",
    "--open-files-in-pager",
    "--ext-diff",
    "--textconv",
    "--no-index",
];

pub fn check(args: &[String], cwd: &Path, limits: &Limits) -> Result<Pass, String> {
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
        return Err(push_line(limits));
    }
    if is_lent(args, (folder, cwd), limits) {
        return Ok(Pass::Lent);
    }
    if !READS.contains(&sub.as_str()) && !limits.spec.git_writes.contains(&sub.as_str()) {
        return Err(format!(
            "PR Watch does git {sub}. You may read ({}){}",
            READS.join(", "),
            if limits.spec.git_writes.is_empty() {
                String::new()
            } else {
                format!(" and {}", limits.spec.git_writes.join(", "))
            }
        ));
    }
    if let Some(option) = args
        .iter()
        .find(|arg| DENIED.iter().any(|denied| arg.contains(denied)))
    {
        return Err(format!(
            "{option} can write a file or run a command; leave it out"
        ));
    }
    if !limits.may_write(&folder.to_string_lossy(), cwd) {
        return Err("git runs only in your own folder".into());
    }
    Ok(Pass::Plain)
}

/// A rebase or a cherry-pick a handed change lends (`prw_core::lent`), in the folder it names or the one it runs in.
fn is_lent(args: &[String], (folder, cwd): (&Path, &Path), limits: &Limits) -> bool {
    let words: Vec<String> = std::iter::once("git".to_string())
        .chain(args.iter().cloned())
        .collect();
    limits.may_write(&folder.to_string_lossy(), cwd)
        && home::state_dir(None).is_ok_and(|state| lent::allows(&state, &cwd.join(folder), &words))
}

fn push_line(limits: &Limits) -> String {
    let staged = limits
        .spec
        .words
        .iter()
        .find(|word| word.name.ends_with("staged"));
    match staged {
        Some(word) => format!(
            "PR Watch pushes, you do not: stage your files and run `prw {}`",
            word.name
        ),
        None => "PR Watch pushes, you do not".into(),
    }
}
