use prw_core::session::Kind;

use crate::builds::BuildCall;
use crate::roweval::{CwdAccess, Operands, Opt, OptKind, Row, ShortMode};
use crate::shell::ShellWord;
use crate::tools::ToolCall;
use crate::Error;

const CP_OPTS: &[Opt] = &[Opt {
    names: &[
        "-r",
        "-R",
        "-a",
        "-f",
        "-p",
        "-v",
        "-n",
        "-L",
        "-P",
        "--recursive",
        "--archive",
        "--force",
        "--preserve",
        "--verbose",
        "--no-clobber",
    ],
    kind: OptKind::Flag,
}];

const MKDIR_OPTS: &[Opt] = &[Opt {
    names: &["-p", "-v", "--parents", "--verbose"],
    kind: OptKind::Flag,
}];

const TOUCH_OPTS: &[Opt] = &[Opt {
    names: &["-c", "-a", "-m", "--no-create"],
    kind: OptKind::Flag,
}];

const TEE_OPTS: &[Opt] = &[Opt {
    names: &["-a", "--append", "-i", "--ignore-interrupts"],
    kind: OptKind::Flag,
}];

pub(crate) const WRITE_ROWS: &[Row] = &[
    Row {
        program: "cp",
        sub: &[],
        permission: "cp",
        options: CP_OPTS,
        operands: Operands::CopyPaths,
        short_mode: ShortMode::Clusters,
        require_flag: None,
        cwd_access: CwdAccess::Any,
        usage: None,
    },
    Row {
        program: "mkdir",
        sub: &[],
        permission: "mkdir",
        options: MKDIR_OPTS,
        operands: Operands::WritePaths,
        short_mode: ShortMode::Clusters,
        require_flag: None,
        cwd_access: CwdAccess::Any,
        usage: None,
    },
    Row {
        program: "touch",
        sub: &[],
        permission: "touch",
        options: TOUCH_OPTS,
        operands: Operands::WritePaths,
        short_mode: ShortMode::Clusters,
        require_flag: None,
        cwd_access: CwdAccess::Any,
        usage: None,
    },
    Row {
        program: "tee",
        sub: &[],
        permission: "tee",
        options: TEE_OPTS,
        operands: Operands::OptionalWritePaths,
        short_mode: ShortMode::Clusters,
        require_flag: None,
        cwd_access: CwdAccess::Any,
        usage: None,
    },
];

pub(crate) struct WriteRows;

impl WriteRows {
    #[cfg(test)]
    pub(crate) fn rows() -> &'static [Row] {
        WRITE_ROWS
    }

    pub(crate) fn eval(
        call: &ToolCall<'_>,
        program: &str,
        args: &[ShellWord],
    ) -> Option<Result<(), Error>> {
        let row = WRITE_ROWS.iter().find(|row| row.program == program)?;
        Some(row.eval(call, args))
    }

    pub(crate) fn eval_rm(call: &ToolCall<'_>, args: &[ShellWord]) -> Result<(), Error> {
        let (flags_ok, targets) = split_flags(args, &['r', 'R', 'f', 'd'], "rm")?;
        let all_deletable = flags_ok
            && !targets.is_empty()
            && targets
                .iter()
                .all(|word| call.delete(&word.text, word.glob_prefix.as_deref()).is_ok());
        if all_deletable {
            return Ok(());
        }
        if call.limits.kind == Kind::Plan {
            let mut full = vec!["rm".to_string()];
            full.extend(args.iter().map(|word| word.text.clone()));
            return BuildCall { call, words: &full }.plan_rm();
        }
        if !flags_ok || targets.is_empty() {
            return Err(rm_hint(call));
        }
        for word in &targets {
            call.delete(&word.text, word.glob_prefix.as_deref())
                .map_err(|err| {
                    if call.limits.spec.git_writes.contains(&"rm") {
                        rm_hint(call)
                    } else {
                        err
                    }
                })?;
        }
        Ok(())
    }

    pub(crate) fn eval_mv(
        call: &ToolCall<'_>,
        args: &[ShellWord],
        not_yours: &str,
    ) -> Result<(), Error> {
        let (flags_ok, targets) = split_flags(args, &['f', 'n'], "mv")?;
        if !flags_ok {
            return Err(Error::Refused("mv uses an unlisted option".into()));
        }
        let Some((dest, sources)) = targets.split_last() else {
            return Err(Error::Refused("mv needs source and destination".into()));
        };
        if sources.is_empty() {
            return Err(Error::Refused("mv needs source and destination".into()));
        }
        if dest.glob_prefix.is_some() {
            return Err(Error::Refused("mv destination cannot use wildcards".into()));
        }
        for src in sources {
            call.delete(&src.text, src.glob_prefix.as_deref())
                .map_err(|err| mv_err(call, err, not_yours))?;
            call.write_from(&dest.text, src, true)
                .map_err(|err| mv_err(call, err, not_yours))?;
        }
        Ok(())
    }
}

fn rm_hint(call: &ToolCall<'_>) -> Error {
    if call.limits.spec.git_writes.contains(&"rm") {
        Error::KeptOff(
            "rm runs only in your scratchpad, own job folder, or under a target/ folder. Elsewhere use git rm. A new file is git added first. A temporary file goes in your session's scratchpad".into(),
        )
    } else {
        Error::KeptOff("rm runs only in your scratchpad or own job folder".into())
    }
}

fn mv_err(call: &ToolCall<'_>, err: Error, not_yours: &str) -> Error {
    if call.limits.spec.git_writes.contains(&"mv") {
        Error::KeptOff(not_yours.into())
    } else {
        err
    }
}

fn split_flags<'a>(
    args: &'a [ShellWord],
    allowed: &[char],
    program: &str,
) -> Result<(bool, Vec<&'a ShellWord>), Error> {
    let mut after_dashes = false;
    let mut flags_ok = true;
    let mut targets = Vec::new();
    for word in args {
        let arg = word.text.as_str();
        if !after_dashes && arg == "--" {
            after_dashes = true;
            continue;
        }
        if !after_dashes && arg.starts_with('-') && arg.len() > 1 {
            if !arg[1..].chars().all(|c| allowed.contains(&c)) {
                if program == "mv" {
                    return Err(Error::UnknownOption {
                        program: program.into(),
                        option: arg.into(),
                        message: format!("{program}: option `{arg}` is not allowed"),
                    });
                }
                flags_ok = false;
            }
            continue;
        }
        targets.push(word);
    }
    Ok((flags_ok, targets))
}
