use std::collections::BTreeSet;

use crate::inspectrows::InspectRows;
use crate::roweval::{CwdAccess, Operands, Opt, OptKind, Row, ShortMode, ValueRule};
use crate::shell::ShellWord;
use crate::tools::ToolCall;
use crate::Error;

const SED_USAGE: &str = "sed runs only as sed -n 'N,Mp' <file>, sed -n '/text/=' <file>, or sed -i '...' <file> in your folders";

const LS_OPTS: &[Opt] = &[
    Opt {
        names: &[
            "-a",
            "-A",
            "-l",
            "-h",
            "-R",
            "-r",
            "-t",
            "-S",
            "-d",
            "-1",
            "-F",
            "-p",
            "-L",
            "-H",
            "-n",
            "-g",
            "-G",
            "-i",
            "-s",
            "-k",
            "-m",
            "-q",
            "--all",
            "--almost-all",
            "--human-readable",
            "--recursive",
            "--reverse",
            "--directory",
            "--classify",
        ],
        kind: OptKind::Flag,
    },
    Opt {
        names: &["--color", "--colour"],
        kind: OptKind::OptionalValue(ValueRule::Any),
    },
    Opt {
        names: &["--ignore"],
        kind: OptKind::Value(ValueRule::Any),
    },
];

const STAT_OPTS: &[Opt] = &[
    Opt {
        names: &["-L", "-t", "-x", "-r", "-s"],
        kind: OptKind::Flag,
    },
    Opt {
        names: &["-c", "--format", "--printf"],
        kind: OptKind::Value(ValueRule::Any),
    },
];

const CAT_OPTS: &[Opt] = &[Opt {
    names: &[
        "-n",
        "-b",
        "-s",
        "-v",
        "-e",
        "-E",
        "-t",
        "-T",
        "-A",
        "-u",
        "--number",
        "--number-nonblank",
        "--squeeze-blank",
        "--show-nonprinting",
        "--show-ends",
        "--show-tabs",
        "--show-all",
    ],
    kind: OptKind::Flag,
}];

const HEAD_TAIL_OPTS: &[Opt] = &[
    Opt {
        names: &["-q", "-v", "-r", "--quiet", "--silent", "--verbose"],
        kind: OptKind::Flag,
    },
    Opt {
        names: &["-n", "-c", "--lines", "--bytes"],
        kind: OptKind::Value(ValueRule::Digits),
    },
];

const WC_OPTS: &[Opt] = &[Opt {
    names: &[
        "-l",
        "-w",
        "-c",
        "-m",
        "-L",
        "--lines",
        "--words",
        "--chars",
        "--bytes",
        "--max-line-length",
    ],
    kind: OptKind::Flag,
}];

const GREP_OPTS: &[Opt] = &[
    Opt {
        names: &[
            "-a",
            "-b",
            "-c",
            "-E",
            "-F",
            "-G",
            "-H",
            "-h",
            "-I",
            "-i",
            "-L",
            "-l",
            "-n",
            "-o",
            "-P",
            "-q",
            "-R",
            "-r",
            "-s",
            "-U",
            "-v",
            "-w",
            "-x",
            "-Z",
            "-z",
            "--count",
            "--extended-regexp",
            "--files-with-matches",
            "--fixed-strings",
            "--ignore-case",
            "--invert-match",
            "--line-number",
            "--no-filename",
            "--only-matching",
            "--perl-regexp",
            "--quiet",
            "--recursive",
            "--with-filename",
            "--word-regexp",
        ],
        kind: OptKind::Flag,
    },
    Opt {
        names: &["--color", "--colour"],
        kind: OptKind::OptionalValue(ValueRule::Any),
    },
    Opt {
        names: &[
            "-A",
            "-B",
            "-C",
            "-d",
            "-m",
            "--after-context",
            "--before-context",
            "--context",
            "--exclude",
            "--exclude-dir",
            "--include",
            "--max-count",
        ],
        kind: OptKind::Value(ValueRule::Any),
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

const RG_OPTS: &[Opt] = &[
    Opt {
        names: &[
            "-.",
            "-0",
            "-F",
            "-H",
            "-I",
            "-L",
            "-N",
            "-P",
            "-S",
            "-U",
            "-a",
            "-c",
            "-i",
            "-l",
            "-n",
            "-o",
            "-p",
            "-q",
            "-s",
            "-u",
            "-v",
            "-w",
            "-x",
            "-z",
            "--count",
            "--files-with-matches",
            "--fixed-strings",
            "--hidden",
            "--ignore-case",
            "--invert-match",
            "--line-number",
            "--multiline",
            "--no-filename",
            "--no-ignore",
            "--only-matching",
            "--smart-case",
            "--with-filename",
            "--word-regexp",
            "--vimgrep",
            "--heading",
            "--no-heading",
            "--follow",
        ],
        kind: OptKind::Flag,
    },
    Opt {
        names: &[
            "-A",
            "-B",
            "-C",
            "-E",
            "-M",
            "-T",
            "-d",
            "-g",
            "-j",
            "-m",
            "-r",
            "-t",
            "--after-context",
            "--before-context",
            "--color",
            "--context",
            "--glob",
            "--max-count",
            "--max-depth",
            "--type",
            "--type-not",
            "--sort",
        ],
        kind: OptKind::Value(ValueRule::Any),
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

const DIFF_OPTS: &[Opt] = &[
    Opt {
        names: &[
            "-u",
            "-c",
            "-q",
            "-r",
            "-i",
            "-w",
            "-b",
            "-B",
            "-E",
            "-Z",
            "-a",
            "-d",
            "-N",
            "-p",
            "-s",
            "-y",
            "--brief",
            "--recursive",
            "--ignore-case",
            "--ignore-all-space",
            "--ignore-space-change",
            "--minimal",
            "--no-dereference",
        ],
        kind: OptKind::Flag,
    },
    Opt {
        names: &["--unified"],
        kind: OptKind::OptionalValue(ValueRule::Digits),
    },
    Opt {
        names: &["-U", "-C", "-W"],
        kind: OptKind::Value(ValueRule::Digits),
    },
];

const FIND_OPTS: &[Opt] = &[
    Opt {
        names: &[
            "-H", "-L", "-P", "-E", "-d", "-depth", "-delete", "-not", "-o", "-a", "-print",
            "-print0", "-prune", "-empty",
        ],
        kind: OptKind::Flag,
    },
    Opt {
        names: &[
            "-maxdepth",
            "-mindepth",
            "-name",
            "-iname",
            "-path",
            "-ipath",
            "-wholename",
            "-type",
            "-mmin",
            "-mtime",
            "-size",
        ],
        kind: OptKind::Value(ValueRule::Any),
    },
    Opt {
        names: &["-newer"],
        kind: OptKind::ReadPath,
    },
    Opt {
        names: &["-fprint", "-fls", "-fprint0"],
        kind: OptKind::WritePath,
    },
];

const SED_OPTS: &[Opt] = &[
    Opt {
        names: &["-n", "--quiet", "--silent"],
        kind: OptKind::RequireFlag,
    },
    Opt {
        names: &["-i", "--in-place"],
        kind: OptKind::InPlace,
    },
    Opt {
        names: &["-E", "-r", "--regexp-extended"],
        kind: OptKind::Flag,
    },
    Opt {
        names: &["-e", "--expression"],
        kind: OptKind::SedScript,
    },
];

pub(crate) const READ_ROWS: &[Row] = &[
    Row {
        program: "ls",
        sub: &[],
        permission: "ls",
        options: LS_OPTS,
        operands: Operands::ReadPaths,
        short_mode: ShortMode::Clusters,
        require_flag: None,
        cwd_access: CwdAccess::MustReadLookOnly,
        usage: None,
    },
    Row {
        program: "stat",
        sub: &[],
        permission: "stat",
        options: STAT_OPTS,
        operands: Operands::ReadPaths,
        short_mode: ShortMode::Clusters,
        require_flag: None,
        cwd_access: CwdAccess::MustReadLookOnly,
        usage: None,
    },
    Row {
        program: "cat",
        sub: &[],
        permission: "cat",
        options: CAT_OPTS,
        operands: Operands::ReadPaths,
        short_mode: ShortMode::Clusters,
        require_flag: None,
        cwd_access: CwdAccess::MustRead,
        usage: None,
    },
    Row {
        program: "head",
        sub: &[],
        permission: "head",
        options: HEAD_TAIL_OPTS,
        operands: Operands::ReadPaths,
        short_mode: ShortMode::ClustersAndDigits,
        require_flag: None,
        cwd_access: CwdAccess::MustRead,
        usage: None,
    },
    Row {
        program: "tail",
        sub: &[],
        permission: "tail",
        options: HEAD_TAIL_OPTS,
        operands: Operands::ReadPaths,
        short_mode: ShortMode::ClustersAndDigits,
        require_flag: None,
        cwd_access: CwdAccess::MustRead,
        usage: None,
    },
    Row {
        program: "wc",
        sub: &[],
        permission: "wc",
        options: WC_OPTS,
        operands: Operands::ReadPaths,
        short_mode: ShortMode::Clusters,
        require_flag: None,
        cwd_access: CwdAccess::MustRead,
        usage: None,
    },
    Row {
        program: "grep",
        sub: &[],
        permission: "grep",
        options: GREP_OPTS,
        operands: Operands::PatternThenReadPaths,
        short_mode: ShortMode::Clusters,
        require_flag: None,
        cwd_access: CwdAccess::MustRead,
        usage: None,
    },
    Row {
        program: "rg",
        sub: &[],
        permission: "rg",
        options: RG_OPTS,
        operands: Operands::PatternThenReadPaths,
        short_mode: ShortMode::Clusters,
        require_flag: None,
        cwd_access: CwdAccess::MustRead,
        usage: None,
    },
    Row {
        program: "diff",
        sub: &[],
        permission: "diff",
        options: DIFF_OPTS,
        operands: Operands::ReadPaths,
        short_mode: ShortMode::Clusters,
        require_flag: None,
        cwd_access: CwdAccess::MustRead,
        usage: None,
    },
    FIND_ROW,
    Row {
        program: "sed",
        sub: &[],
        permission: "sed",
        options: SED_OPTS,
        operands: Operands::SedScriptThenPaths,
        short_mode: ShortMode::Clusters,
        require_flag: None,
        cwd_access: CwdAccess::Any,
        usage: Some(SED_USAGE),
    },
];

const FIND_ROW: Row = Row {
    program: "find",
    sub: &[],
    permission: "find",
    options: FIND_OPTS,
    operands: Operands::FindExpr,
    short_mode: ShortMode::Plain,
    require_flag: None,
    cwd_access: CwdAccess::MustRead,
    usage: None,
};

pub(crate) struct Rows;

impl Rows {
    pub(crate) fn all() -> impl Iterator<Item = &'static Row> {
        READ_ROWS.iter().chain(InspectRows::rows().iter())
    }

    pub(crate) fn find_row() -> &'static Row {
        &FIND_ROW
    }

    pub(crate) fn read_programs() -> Vec<&'static str> {
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        for row in Self::all() {
            if seen.insert(row.program) {
                out.push(row.program);
            }
        }
        out
    }

    pub(crate) fn permission_commands() -> Vec<&'static str> {
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        for row in Self::all() {
            if seen.insert(row.permission) {
                out.push(row.permission);
            }
        }
        out
    }

    pub(crate) fn eval(
        call: &ToolCall<'_>,
        program: &str,
        args: &[ShellWord],
    ) -> Option<Result<(), Error>> {
        let mut matching: Vec<&Row> = Self::all().filter(|row| row.program == program).collect();
        if matching.is_empty() {
            return None;
        }
        matching.sort_by_key(|row| std::cmp::Reverse(row.sub.len()));
        for row in &matching {
            let matches_sub = args.len() >= row.sub.len()
                && args
                    .iter()
                    .zip(row.sub.iter())
                    .all(|(arg, expected)| arg.text == *expected);
            if matches_sub {
                return Some(row.eval(call, &args[row.sub.len()..]));
            }
        }
        let usage = matching[0].usage.unwrap_or("subcommand is not allowed");
        Some(Err(match args.first() {
            Some(first) if !first.text.starts_with('-') => Error::UnknownOption {
                program: program.into(),
                option: first.text.clone(),
                message: format!("{program}: unknown subcommand `{}`; {usage}", first.text),
            },
            Some(first) => Error::UnknownOption {
                program: program.into(),
                option: first.text.clone(),
                message: format!("{program}: option `{}` is not allowed; {usage}", first.text),
            },
            None => Error::Refused(usage.into()),
        }))
    }
}

#[cfg(test)]
#[path = "tests/rows.rs"]
mod tests;
