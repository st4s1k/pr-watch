use crate::roweval::{CwdAccess, Operands, Opt, OptKind, Row, ShortMode, ValueRule};

const KUBECTL_USAGE: &str = "kubectl runs only as kubectl kustomize [--load-restrictor LoadRestrictionsNone] [<dir>] in your folder or kubectl config current-context";
const KUSTOMIZE_USAGE: &str = "kustomize runs only as kustomize build [--load-restrictor LoadRestrictionsNone] [<dir>] in your folder";
const DOCKER_USAGE: &str = "docker runs only as docker info, docker version, docker inspect, docker image inspect, docker ps or docker images";
const JAVAP_USAGE: &str = "javap runs only with read flags, -cp <jar under ~/.m2>, and class names";
const DATE_USAGE: &str = "date runs only with -u, -j, -r <epoch>, and +<format>";
const PS_USAGE: &str = "ps runs only with -o <fields>, -O <fields>, -p <pids>, -a, -x, -w";
const PGREP_USAGE: &str = "pgrep runs only with -f, -l, -a and one pattern";
const BASH_USAGE: &str = "bash runs only as bash -n <script> in your folder";

const PGREP_OPTS: &[Opt] = &[Opt {
    names: &["-f", "-l", "-a"],
    kind: OptKind::Flag,
}];

const PS_OPTS: &[Opt] = &[
    Opt {
        names: &["-a", "-x", "-w"],
        kind: OptKind::Flag,
    },
    Opt {
        names: &["-o", "-O"],
        kind: OptKind::Value(ValueRule::PsFields),
    },
    Opt {
        names: &["-p"],
        kind: OptKind::Value(ValueRule::PsPids),
    },
];

const BASH_OPTS: &[Opt] = &[Opt {
    names: &["-n"],
    kind: OptKind::RequireFlag,
}];

const KUSTOMIZE_OPTS: &[Opt] = &[Opt {
    names: &["--load-restrictor"],
    kind: OptKind::Value(ValueRule::LoadNone),
}];

const JAVAP_OPTS: &[Opt] = &[
    Opt {
        names: &[
            "-v",
            "-verbose",
            "-l",
            "-public",
            "-protected",
            "-package",
            "-p",
            "-private",
            "-c",
            "-s",
            "-constants",
            "-sysinfo",
        ],
        kind: OptKind::Flag,
    },
    Opt {
        names: &["-cp", "-classpath", "--class-path"],
        kind: OptKind::Classpath,
    },
];

const DATE_OPTS: &[Opt] = &[
    Opt {
        names: &["-u", "-j", "--utc", "--universal"],
        kind: OptKind::Flag,
    },
    Opt {
        names: &["-r"],
        kind: OptKind::Value(ValueRule::Digits),
    },
];

const DOCKER_FORMAT_OPTS: &[Opt] = &[Opt {
    names: &["-f", "--format"],
    kind: OptKind::Value(ValueRule::Any),
}];

const DOCKER_LIST_OPTS: &[Opt] = &[
    Opt {
        names: &["-a", "--all", "-q", "--quiet", "--no-trunc"],
        kind: OptKind::Flag,
    },
    Opt {
        names: &["-n", "--last"],
        kind: OptKind::Value(ValueRule::Digits),
    },
    Opt {
        names: &["--format"],
        kind: OptKind::Value(ValueRule::Any),
    },
];

const WHICH_OPTS: &[Opt] = &[Opt {
    names: &["-a", "-s"],
    kind: OptKind::Flag,
}];

const CUT_OPTS: &[Opt] = &[
    Opt {
        names: &["-s", "-n", "--only-delimited", "--complement"],
        kind: OptKind::Flag,
    },
    Opt {
        names: &[
            "-d",
            "--delimiter",
            "-f",
            "--fields",
            "-c",
            "--characters",
            "-b",
            "--bytes",
            "--output-delimiter",
        ],
        kind: OptKind::Value(ValueRule::Any),
    },
];

const FILE_OPTS: &[Opt] = &[Opt {
    names: &[
        "-b",
        "--brief",
        "-i",
        "-I",
        "--mime",
        "--mime-type",
        "--mime-encoding",
        "-L",
        "--dereference",
        "-h",
        "--no-dereference",
        "-z",
        "-s",
    ],
    kind: OptKind::Flag,
}];

const SHELLCHECK_OPTS: &[Opt] = &[
    Opt {
        names: &["-x", "--external-sources", "-a", "--check-sourced"],
        kind: OptKind::Flag,
    },
    Opt {
        names: &[
            "-s",
            "--shell",
            "-e",
            "--exclude",
            "-f",
            "--format",
            "-S",
            "--severity",
            "-W",
            "-o",
        ],
        kind: OptKind::Value(ValueRule::Any),
    },
];

const SORT_OPTS: &[Opt] = &[
    Opt {
        names: &[
            "-r",
            "--reverse",
            "-n",
            "--numeric-sort",
            "-h",
            "--human-numeric-sort",
            "-V",
            "--version-sort",
            "-u",
            "--unique",
            "-f",
            "--ignore-case",
            "-b",
            "--ignore-leading-blanks",
            "-i",
            "-d",
            "-g",
            "-M",
            "-R",
            "-s",
            "--stable",
            "-c",
            "-C",
            "--check",
            "-z",
            "--zero-terminated",
        ],
        kind: OptKind::Flag,
    },
    Opt {
        names: &["-k", "--key", "-t", "--field-separator"],
        kind: OptKind::Value(ValueRule::Any),
    },
    Opt {
        names: &["-o", "--output"],
        kind: OptKind::WritePath,
    },
];

const ECHO_OPTS: &[Opt] = &[Opt {
    names: &["-n", "-e", "-E"],
    kind: OptKind::Flag,
}];

const TREE_OPTS: &[Opt] = &[
    Opt {
        names: &[
            "-a",
            "-d",
            "-f",
            "-i",
            "-F",
            "-l",
            "-s",
            "-h",
            "-p",
            "-u",
            "-g",
            "-D",
            "-t",
            "-r",
            "-n",
            "-C",
            "--dirsfirst",
            "--noreport",
            "--gitignore",
            "--matchdirs",
            "-J",
            "-X",
        ],
        kind: OptKind::Flag,
    },
    Opt {
        names: &["-L"],
        kind: OptKind::Value(ValueRule::Digits),
    },
    Opt {
        names: &["-I", "-P", "--charset"],
        kind: OptKind::Value(ValueRule::Any),
    },
    Opt {
        names: &["-o"],
        kind: OptKind::WritePath,
    },
];

pub(crate) const INSPECT_ROWS: &[Row] = &[
    Row {
        program: "pwd",
        sub: &[],
        permission: "pwd",
        options: &[],
        operands: Operands::None,
        short_mode: ShortMode::Plain,
        require_flag: None,
        cwd_access: CwdAccess::Any,
        usage: None,
    },
    Row {
        program: "pgrep",
        sub: &[],
        permission: "pgrep",
        options: PGREP_OPTS,
        operands: Operands::SinglePattern,
        short_mode: ShortMode::Clusters,
        require_flag: None,
        cwd_access: CwdAccess::Any,
        usage: Some(PGREP_USAGE),
    },
    Row {
        program: "ps",
        sub: &[],
        permission: "ps",
        options: PS_OPTS,
        operands: Operands::None,
        short_mode: ShortMode::Clusters,
        require_flag: None,
        cwd_access: CwdAccess::Any,
        usage: Some(PS_USAGE),
    },
    Row {
        program: "bash",
        sub: &[],
        permission: "bash -n",
        options: BASH_OPTS,
        operands: Operands::SingleReadPath,
        short_mode: ShortMode::Plain,
        require_flag: Some("-n"),
        cwd_access: CwdAccess::Any,
        usage: Some(BASH_USAGE),
    },
    Row {
        program: "kustomize",
        sub: &["build"],
        permission: "kustomize build",
        options: KUSTOMIZE_OPTS,
        operands: Operands::OptionalReadDir,
        short_mode: ShortMode::Plain,
        require_flag: None,
        cwd_access: CwdAccess::Any,
        usage: Some(KUSTOMIZE_USAGE),
    },
    Row {
        program: "kubectl",
        sub: &["kustomize"],
        permission: "kubectl kustomize",
        options: KUSTOMIZE_OPTS,
        operands: Operands::OptionalReadDir,
        short_mode: ShortMode::Plain,
        require_flag: None,
        cwd_access: CwdAccess::Any,
        usage: Some(KUBECTL_USAGE),
    },
    Row {
        program: "kubectl",
        sub: &["config", "current-context"],
        permission: "kubectl config current-context",
        options: &[],
        operands: Operands::None,
        short_mode: ShortMode::Plain,
        require_flag: None,
        cwd_access: CwdAccess::Any,
        usage: Some(KUBECTL_USAGE),
    },
    Row {
        program: "javap",
        sub: &[],
        permission: "javap",
        options: JAVAP_OPTS,
        operands: Operands::ClassNames,
        short_mode: ShortMode::Clusters,
        require_flag: None,
        cwd_access: CwdAccess::MustRead,
        usage: Some(JAVAP_USAGE),
    },
    Row {
        program: "date",
        sub: &[],
        permission: "date",
        options: DATE_OPTS,
        operands: Operands::SingleDateFormat,
        short_mode: ShortMode::Clusters,
        require_flag: None,
        cwd_access: CwdAccess::Any,
        usage: Some(DATE_USAGE),
    },
    Row {
        program: "docker",
        sub: &["image", "inspect"],
        permission: "docker",
        options: DOCKER_FORMAT_OPTS,
        operands: Operands::NonEmptyTexts,
        short_mode: ShortMode::Clusters,
        require_flag: None,
        cwd_access: CwdAccess::Any,
        usage: Some(DOCKER_USAGE),
    },
    Row {
        program: "docker",
        sub: &["inspect"],
        permission: "docker",
        options: DOCKER_FORMAT_OPTS,
        operands: Operands::NonEmptyTexts,
        short_mode: ShortMode::Clusters,
        require_flag: None,
        cwd_access: CwdAccess::Any,
        usage: Some(DOCKER_USAGE),
    },
    Row {
        program: "docker",
        sub: &["ps"],
        permission: "docker",
        options: DOCKER_LIST_OPTS,
        operands: Operands::OptionalTexts,
        short_mode: ShortMode::Clusters,
        require_flag: None,
        cwd_access: CwdAccess::Any,
        usage: Some(DOCKER_USAGE),
    },
    Row {
        program: "docker",
        sub: &["images"],
        permission: "docker",
        options: DOCKER_LIST_OPTS,
        operands: Operands::OptionalTexts,
        short_mode: ShortMode::Clusters,
        require_flag: None,
        cwd_access: CwdAccess::Any,
        usage: Some(DOCKER_USAGE),
    },
    Row {
        program: "docker",
        sub: &["info"],
        permission: "docker",
        options: DOCKER_FORMAT_OPTS,
        operands: Operands::None,
        short_mode: ShortMode::Clusters,
        require_flag: None,
        cwd_access: CwdAccess::Any,
        usage: Some(DOCKER_USAGE),
    },
    Row {
        program: "docker",
        sub: &["version"],
        permission: "docker",
        options: DOCKER_FORMAT_OPTS,
        operands: Operands::None,
        short_mode: ShortMode::Clusters,
        require_flag: None,
        cwd_access: CwdAccess::Any,
        usage: Some(DOCKER_USAGE),
    },
    Row {
        program: "which",
        sub: &[],
        permission: "which",
        options: WHICH_OPTS,
        operands: Operands::NonEmptyTexts,
        short_mode: ShortMode::Clusters,
        require_flag: None,
        cwd_access: CwdAccess::Any,
        usage: None,
    },
    Row {
        program: "cut",
        sub: &[],
        permission: "cut",
        options: CUT_OPTS,
        operands: Operands::ReadPaths,
        short_mode: ShortMode::Clusters,
        require_flag: None,
        cwd_access: CwdAccess::MustRead,
        usage: None,
    },
    Row {
        program: "file",
        sub: &[],
        permission: "file",
        options: FILE_OPTS,
        operands: Operands::ReadPathsOneRequired,
        short_mode: ShortMode::Clusters,
        require_flag: None,
        cwd_access: CwdAccess::MustRead,
        usage: None,
    },
    Row {
        program: "shellcheck",
        sub: &[],
        permission: "shellcheck",
        options: SHELLCHECK_OPTS,
        operands: Operands::ReadPathsOneRequired,
        short_mode: ShortMode::Clusters,
        require_flag: None,
        cwd_access: CwdAccess::MustRead,
        usage: None,
    },
    Row {
        program: "sort",
        sub: &[],
        permission: "sort",
        options: SORT_OPTS,
        operands: Operands::ReadPaths,
        short_mode: ShortMode::Clusters,
        require_flag: None,
        cwd_access: CwdAccess::MustRead,
        usage: None,
    },
    Row {
        program: "tree",
        sub: &[],
        permission: "tree",
        options: TREE_OPTS,
        operands: Operands::ReadPaths,
        short_mode: ShortMode::Plain,
        require_flag: None,
        cwd_access: CwdAccess::MustRead,
        usage: None,
    },
    Row {
        program: "echo",
        sub: &[],
        permission: "echo",
        options: ECHO_OPTS,
        operands: Operands::OptionalTexts,
        short_mode: ShortMode::Clusters,
        require_flag: None,
        cwd_access: CwdAccess::Any,
        usage: None,
    },
    Row {
        program: "printf",
        sub: &[],
        permission: "printf",
        options: &[],
        operands: Operands::NonEmptyTexts,
        short_mode: ShortMode::Plain,
        require_flag: None,
        cwd_access: CwdAccess::Any,
        usage: None,
    },
    Row {
        program: "true",
        sub: &[],
        permission: "true",
        options: &[],
        operands: Operands::OptionalTexts,
        short_mode: ShortMode::Plain,
        require_flag: None,
        cwd_access: CwdAccess::Any,
        usage: None,
    },
];

pub(crate) struct InspectRows;

impl InspectRows {
    pub(crate) fn rows() -> &'static [Row] {
        INSPECT_ROWS
    }
}
