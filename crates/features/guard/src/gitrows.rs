use crate::roweval::{CwdAccess, EvalSummary, Operands, Opt, OptKind, Row, ShortMode};
use crate::shell::{glob_dir, ShellWord};
use crate::tools::ToolCall;
use crate::valuerule::ValueRule;
use crate::Error;

pub(crate) const READ_SUBS: [&str; 20] = [
    "diff",
    "log",
    "rev-list",
    "show",
    "show-ref",
    "status",
    "blame",
    "rev-parse",
    "merge-base",
    "ls-files",
    "ls-tree",
    "cat-file",
    "range-diff",
    "merge-tree",
    "remote",
    "branch",
    "grep",
    "hash-object",
    "reflog",
    "tag",
];

const BRANCH_USAGE: &str = "git branch lists branches only (`git branch -a`, `-r`, `-v`, `-vv`, `--list`, `--show-current`, `--contains <ref>`, `--merged <ref>`) and takes no extra names";

const DIFF_OPTS: &[Opt] = &[
    Opt {
        names: &[
            "-p",
            "--patch",
            "-u",
            "-w",
            "-b",
            "--ignore-all-space",
            "--ignore-space-change",
            "--stat",
            "--numstat",
            "--shortstat",
            "--summary",
            "--name-only",
            "--name-status",
            "--cached",
            "--staged",
            "--check",
            "--no-index",
            "--no-renames",
            "--color",
            "--no-color",
            "--word-diff",
            "--no-prefix",
            "--raw",
            "-q",
            "--quiet",
            "-s",
            "--exit-code",
            "--no-patch",
        ],
        kind: OptKind::Flag,
    },
    Opt {
        names: &[
            "-U",
            "--unified",
            "--relative",
            "--find-renames",
            "--ignore-submodules",
            "-M",
            "-C",
        ],
        kind: OptKind::OptionalValue(ValueRule::Any),
    },
    Opt {
        names: &[
            "--src-prefix",
            "--dst-prefix",
            "-S",
            "-G",
            "-L",
            "--diff-filter",
        ],
        kind: OptKind::Value(ValueRule::Any),
    },
    Opt {
        names: &["--output"],
        kind: OptKind::WritePath,
    },
];

const COMMIT_FLAGS: Opt = Opt {
    names: &[
        "--oneline",
        "--graph",
        "--abbrev-commit",
        "--all",
        "--branches",
        "--tags",
        "--remotes",
        "--first-parent",
        "--merges",
        "--no-merges",
        "--reverse",
        "-E",
        "-i",
        "-F",
        "--fixed-strings",
        "--ancestry-path",
        "--left-right",
        "--cherry-pick",
        "--cherry-mark",
        "-q",
        "--quiet",
        "-g",
    ],
    kind: OptKind::Flag,
};

const COMMIT_FORMATS: Opt = Opt {
    names: &["--format", "--pretty", "--abbrev"],
    kind: OptKind::OptionalValue(ValueRule::Any),
};

const COMMIT_FILTERS: Opt = Opt {
    names: &[
        "-n",
        "--max-count",
        "--date",
        "--since",
        "--after",
        "--until",
        "--before",
        "--author",
        "--committer",
        "--grep",
        "--grep-reflog",
    ],
    kind: OptKind::Value(ValueRule::Any),
};

const LOG_OPTS: &[Opt] = &[
    COMMIT_FLAGS,
    COMMIT_FORMATS,
    COMMIT_FILTERS,
    Opt {
        names: &[
            "-p",
            "--patch",
            "-u",
            "--stat",
            "--numstat",
            "--shortstat",
            "--name-only",
            "--name-status",
            "--follow",
            "--raw",
            "--no-patch",
            "-s",
            "--color",
            "--no-color",
        ],
        kind: OptKind::Flag,
    },
    Opt {
        names: &["--decorate", "-U"],
        kind: OptKind::OptionalValue(ValueRule::Any),
    },
    Opt {
        names: &["-S", "-G", "-L"],
        kind: OptKind::Value(ValueRule::Any),
    },
    Opt {
        names: &["--output"],
        kind: OptKind::WritePath,
    },
];

const REV_LIST_OPTS: &[Opt] = &[
    COMMIT_FLAGS,
    COMMIT_FORMATS,
    COMMIT_FILTERS,
    Opt {
        names: &["--count"],
        kind: OptKind::Flag,
    },
];

const SHOW_REF_OPTS: &[Opt] = &[
    Opt {
        names: &[
            "--head",
            "--heads",
            "--branches",
            "--tags",
            "--dereference",
            "--verify",
            "--exists",
            "-q",
            "--quiet",
            "-s",
        ],
        kind: OptKind::Flag,
    },
    Opt {
        names: &["--hash", "--abbrev"],
        kind: OptKind::OptionalValue(ValueRule::Digits),
    },
];

const STATUS_OPTS: &[Opt] = &[
    Opt {
        names: &[
            "-s",
            "--short",
            "-b",
            "--branch",
            "--show-stash",
            "-v",
            "-z",
        ],
        kind: OptKind::Flag,
    },
    Opt {
        names: &["--porcelain", "-u", "--untracked-files", "--ignored"],
        kind: OptKind::OptionalValue(ValueRule::Any),
    },
];

const BLAME_OPTS: &[Opt] = &[
    Opt {
        names: &[
            "-n",
            "-l",
            "-s",
            "-e",
            "-f",
            "-p",
            "--porcelain",
            "--line-porcelain",
            "-w",
            "-M",
            "-C",
        ],
        kind: OptKind::Flag,
    },
    Opt {
        names: &["-L", "--date", "--since"],
        kind: OptKind::Value(ValueRule::Any),
    },
    Opt {
        names: &["--abbrev"],
        kind: OptKind::OptionalValue(ValueRule::Digits),
    },
];

const REV_PARSE_OPTS: &[Opt] = &[
    Opt {
        names: &[
            "-q",
            "--quiet",
            "--verify",
            "--is-inside-work-tree",
            "--show-toplevel",
            "--git-dir",
            "--git-common-dir",
            "--show-prefix",
            "--symbolic-full-name",
        ],
        kind: OptKind::Flag,
    },
    Opt {
        names: &["--abbrev-ref", "--short"],
        kind: OptKind::OptionalValue(ValueRule::Any),
    },
];

const MERGE_BASE_OPTS: &[Opt] = &[Opt {
    names: &["--is-ancestor", "--fork-point", "--octopus", "--all"],
    kind: OptKind::Flag,
}];

const LS_FILES_OPTS: &[Opt] = &[
    Opt {
        names: &[
            "-c",
            "--cached",
            "-d",
            "--deleted",
            "-m",
            "--modified",
            "-o",
            "--others",
            "-i",
            "--ignored",
            "-s",
            "--stage",
            "-u",
            "--unmerged",
            "-k",
            "--killed",
            "-z",
            "--error-unmatch",
            "--full-name",
            "-v",
            "-t",
        ],
        kind: OptKind::Flag,
    },
    Opt {
        names: &["--abbrev"],
        kind: OptKind::OptionalValue(ValueRule::Digits),
    },
];

const LS_TREE_OPTS: &[Opt] = &[
    Opt {
        names: &[
            "-r",
            "-d",
            "-t",
            "-l",
            "--long",
            "--name-only",
            "--name-status",
            "--full-tree",
            "--full-name",
            "-z",
            "--object-only",
        ],
        kind: OptKind::Flag,
    },
    Opt {
        names: &["--abbrev"],
        kind: OptKind::OptionalValue(ValueRule::Digits),
    },
];

const CAT_FILE_OPTS: &[Opt] = &[Opt {
    names: &["-p", "-t", "-s", "-e", "--batch-check"],
    kind: OptKind::Flag,
}];

const RANGE_DIFF_OPTS: &[Opt] = &[
    Opt {
        names: &[
            "--no-color",
            "--color",
            "--no-notes",
            "--no-dual-color",
            "--left-only",
            "--right-only",
            "-s",
        ],
        kind: OptKind::Flag,
    },
    Opt {
        names: &["--creation-factor"],
        kind: OptKind::Value(ValueRule::Digits),
    },
];

const MERGE_TREE_OPTS: &[Opt] = &[Opt {
    names: &[
        "--write-tree",
        "--name-only",
        "--messages",
        "--no-messages",
        "--allow-unrelated-histories",
    ],
    kind: OptKind::Flag,
}];

const REMOTE_OPTS: &[Opt] = &[Opt {
    names: &["-v", "--verbose"],
    kind: OptKind::Flag,
}];

const BRANCH_OPTS: &[Opt] = &[
    Opt {
        names: &[
            "-a",
            "--all",
            "-r",
            "--remotes",
            "-v",
            "-vv",
            "--list",
            "--show-current",
        ],
        kind: OptKind::Flag,
    },
    Opt {
        names: &["--contains", "--merged", "--no-merged"],
        kind: OptKind::Value(ValueRule::NonOption),
    },
];

const GIT_GREP_OPTS: &[Opt] = &[
    Opt {
        names: &[
            "-n",
            "--line-number",
            "-l",
            "--files-with-matches",
            "-i",
            "--ignore-case",
            "-c",
            "--count",
            "-E",
            "--extended-regexp",
            "-F",
            "--fixed-strings",
            "-w",
            "--word-regexp",
            "-I",
            "-H",
            "-h",
            "-v",
            "--invert-match",
            "-q",
            "--quiet",
            "-p",
            "--show-function",
            "-W",
            "--function-context",
            "-o",
            "--only-matching",
            "--cached",
            "--untracked",
            "--no-index",
            "--heading",
            "--break",
            "--color",
            "--no-color",
        ],
        kind: OptKind::Flag,
    },
    Opt {
        names: &["-A", "-B", "-C", "--max-count", "--max-depth"],
        kind: OptKind::Value(ValueRule::Digits),
    },
    Opt {
        names: &["-e", "--regexp"],
        kind: OptKind::Pattern,
    },
    Opt {
        names: &["-f", "--file"],
        kind: OptKind::ReadPath,
    },
];

const HASH_OBJECT_OPTS: &[Opt] = &[
    Opt {
        names: &["--stdin", "--no-filters", "--literally"],
        kind: OptKind::Flag,
    },
    Opt {
        names: &["-t", "--path"],
        kind: OptKind::Value(ValueRule::Any),
    },
];

const TAG_OPTS: &[Opt] = &[
    Opt {
        names: &["-i", "--ignore-case"],
        kind: OptKind::Flag,
    },
    Opt {
        names: &["-l", "--list"],
        kind: OptKind::RequireFlag,
    },
    Opt {
        names: &["-n"],
        kind: OptKind::OptionalValue(ValueRule::Digits),
    },
    Opt {
        names: &["--sort"],
        kind: OptKind::Value(ValueRule::Any),
    },
    Opt {
        names: &[
            "--contains",
            "--no-contains",
            "--merged",
            "--no-merged",
            "--points-at",
        ],
        kind: OptKind::Value(ValueRule::NonOption),
    },
];

const GIT_ROWS: &[Row] = &[
    git_row("git diff", &[], DIFF_OPTS, Operands::OptionalTexts, false),
    git_row("git log", &[], LOG_OPTS, Operands::OptionalTexts, true),
    git_row(
        "git rev-list",
        &[],
        REV_LIST_OPTS,
        Operands::OptionalTexts,
        true,
    ),
    git_row("git show", &[], LOG_OPTS, Operands::OptionalTexts, true),
    git_row(
        "git show-ref",
        &[],
        SHOW_REF_OPTS,
        Operands::OptionalTexts,
        false,
    ),
    git_row(
        "git status",
        &[],
        STATUS_OPTS,
        Operands::OptionalTexts,
        false,
    ),
    git_row("git blame", &[], BLAME_OPTS, Operands::OptionalTexts, false),
    git_row(
        "git rev-parse",
        &[],
        REV_PARSE_OPTS,
        Operands::OptionalTexts,
        false,
    ),
    git_row(
        "git merge-base",
        &[],
        MERGE_BASE_OPTS,
        Operands::NonEmptyTexts,
        false,
    ),
    git_row(
        "git ls-files",
        &[],
        LS_FILES_OPTS,
        Operands::OptionalTexts,
        false,
    ),
    git_row(
        "git ls-tree",
        &[],
        LS_TREE_OPTS,
        Operands::NonEmptyTexts,
        false,
    ),
    git_row(
        "git cat-file",
        &[],
        CAT_FILE_OPTS,
        Operands::NonEmptyTexts,
        false,
    ),
    git_row(
        "git range-diff",
        &[],
        RANGE_DIFF_OPTS,
        Operands::NonEmptyTexts,
        false,
    ),
    git_row(
        "git merge-tree",
        &[],
        MERGE_TREE_OPTS,
        Operands::NonEmptyTexts,
        false,
    ),
    git_row(
        "git remote",
        &["get-url"],
        &[],
        Operands::NonEmptyTexts,
        false,
    ),
    git_row("git remote", &[], REMOTE_OPTS, Operands::None, false),
    Row {
        usage: Some(BRANCH_USAGE),
        ..git_row("git branch", &[], BRANCH_OPTS, Operands::None, false)
    },
    git_row(
        "git grep",
        &[],
        GIT_GREP_OPTS,
        Operands::OptionalTexts,
        false,
    ),
    git_row(
        "git hash-object",
        &[],
        HASH_OBJECT_OPTS,
        Operands::ReadPaths,
        false,
    ),
    git_row(
        "git reflog",
        &["show"],
        LOG_OPTS,
        Operands::OptionalTexts,
        true,
    ),
    git_row("git reflog", &["list"], &[], Operands::None, false),
    Row {
        usage: Some("git reflog reads only with flags or `git reflog show <ref>`"),
        ..git_row("git reflog", &[], LOG_OPTS, Operands::None, true)
    },
    git_row("git tag", &[], TAG_OPTS, Operands::OptionalTexts, false),
];

const fn git_row(
    program: &'static str,
    sub: &'static [&'static str],
    options: &'static [Opt],
    operands: Operands,
    short_digits: bool,
) -> Row {
    Row {
        program,
        sub,
        options,
        operands,
        short_mode: if short_digits {
            ShortMode::ClustersAndDigits
        } else {
            ShortMode::Clusters
        },
        require_flag: None,
        cwd_access: CwdAccess::Any,
        usage: None,
    }
}

pub(crate) struct GitRows;

impl GitRows {
    pub(crate) fn is_read(sub: &str) -> bool {
        READ_SUBS.contains(&sub)
    }

    pub(crate) fn eval_read(
        call: &ToolCall<'_>,
        sub: &str,
        args: &[ShellWord],
    ) -> Result<(), Error> {
        let mut matching: Vec<&Row> = GIT_ROWS
            .iter()
            .filter(|row| row.program.strip_prefix("git ") == Some(sub))
            .collect();
        matching.sort_by_key(|row| std::cmp::Reverse(row.sub.len()));
        for row in &matching {
            let matches_sub = args.len() >= row.sub.len()
                && args
                    .iter()
                    .zip(row.sub.iter())
                    .all(|(arg, expected)| arg.text == *expected);
            if matches_sub {
                let tail = &args[row.sub.len()..];
                let summary = row.eval_summary(call, tail)?;
                if sub == "tag" && !summary.positionals.is_empty() && !summary.has_quiet_flag {
                    return Err(Error::Refused(
                        "git tag lists tags only (`git tag` or `git tag -l <pattern>`); creating tags is kept off".into(),
                    ));
                }
                return check_git_operands(call, sub, tail, &summary);
            }
        }
        Err(Error::Refused(format!(
            "git {sub} cannot take those arguments"
        )))
    }
}

fn check_git_operands(
    call: &ToolCall<'_>,
    sub: &str,
    tail: &[ShellWord],
    summary: &EvalSummary<'_>,
) -> Result<(), Error> {
    let no_index = tail
        .iter()
        .take_while(|arg| arg.text != "--")
        .any(|arg| arg.text == "--no-index");
    for word in &summary.option_globs {
        check_git_operand(call, sub, no_index, word, false)?;
    }
    let mut skip_first_grep_pattern = sub == "grep" && !summary.has_explicit_pattern;
    let mut had_grep_path = false;
    for pos in &summary.positionals {
        if skip_first_grep_pattern {
            skip_first_grep_pattern = false;
            if pos.after_dashes || pos.word.glob_prefix.is_some() {
                check_git_operand(call, sub, no_index, pos.word, pos.after_dashes)?;
            }
            continue;
        }
        if sub == "grep" {
            had_grep_path = true;
        }
        check_git_operand(call, sub, no_index, pos.word, pos.after_dashes)?;
    }
    if sub == "grep"
        && !had_grep_path
        && crate::limits::Limits::contains_tokens_dir(".", &call.cwd, call.state_dir)
    {
        return Err(call.limits.outside_read(".", &call.cwd));
    }
    Ok(())
}

fn check_git_operand(
    call: &ToolCall<'_>,
    sub: &str,
    no_index: bool,
    word: &ShellWord,
    after_dashes: bool,
) -> Result<(), Error> {
    let arg = word.text.as_str();
    let target = match &word.glob_prefix {
        Some(prefix) => {
            if word.has_parent_or_glob_traversal() {
                return Err(call.limits.outside_read(arg, &call.cwd));
            }
            match glob_dir(prefix) {
                Some(dir) => dir,
                None => return Err(call.limits.outside_read(arg, &call.cwd)),
            }
        }
        None => arg,
    };
    let blocks_tokens =
        (word.glob_prefix.is_some() && word.is_multi_segment_glob()) || no_index || sub == "grep";
    if blocks_tokens
        && crate::limits::Limits::contains_tokens_dir(target, &call.cwd, call.state_dir)
    {
        return Err(call.limits.outside_read(arg, &call.cwd));
    }
    let far = word.glob_prefix.is_some()
        || arg.starts_with(['/', '~'])
        || std::path::Path::new(arg).is_absolute()
        || arg.split(['/', '\\']).any(|part| part == "..");
    let on_disk = call
        .cwd
        .join(crate::limits::expand(target))
        .symlink_metadata()
        .is_ok();
    let check = no_index
        || sub == "hash-object"
        || far
        || ((after_dashes || sub == "diff" || sub == "grep") && on_disk);
    if check
        && !call.may_read(target)
        && !call
            .limits
            .is_own_tool_output(target, &call.cwd, call.session.as_ref())
        && !call
            .limits
            .is_own_scratchpad(target, &call.cwd, call.session.as_ref())
    {
        return Err(call.limits.outside_read(arg, &call.cwd));
    }
    if word.glob_prefix.is_some() {
        call.check_read_symlinks_under(target, arg, word.is_multi_segment_glob())?;
    }
    Ok(())
}
