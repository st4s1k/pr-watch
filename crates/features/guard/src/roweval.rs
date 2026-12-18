use std::path::Path;

use crate::limits::{expand, resolve};
use crate::sed::SedScript;
use crate::tools::ToolCall;
use crate::Error;

const LOOK_ONLY: [&str; 3] = [
    "~/.m2/settings.xml",
    "/var/run/docker.sock",
    "~/.docker/run/docker.sock",
];

#[derive(Clone, Copy)]
pub(crate) enum ValueRule {
    Any,
    NonOption,
    Digits,
    PsFields,
    PsPids,
    LoadNone,
}

impl ValueRule {
    pub(crate) fn accepts(self, value: &str) -> bool {
        match self {
            Self::Any => !value.is_empty(),
            Self::NonOption => !value.is_empty() && !value.starts_with('-'),
            Self::Digits => {
                let digits = value.strip_prefix('-').unwrap_or(value);
                !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
            }
            Self::PsFields => {
                !value.is_empty()
                    && value.split(',').all(|part| {
                        let (name, header) = part.split_once('=').unwrap_or((part, ""));
                        !name.is_empty()
                            && name.chars().all(|c| c.is_ascii_lowercase() || c == '%')
                            && header.chars().all(|c| c.is_ascii_alphanumeric())
                    })
            }
            Self::PsPids => {
                !value.is_empty()
                    && value
                        .split(',')
                        .all(|pid| !pid.is_empty() && pid.bytes().all(|b| b.is_ascii_digit()))
            }
            Self::LoadNone => value == "LoadRestrictionsNone",
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum OptKind {
    Flag,
    OptionalValue(ValueRule),
    Value(ValueRule),
    ReadPath,
    Pattern,
    Classpath,
    SedScript,
    RequireFlag,
}

pub(crate) struct Opt {
    pub names: &'static [&'static str],
    pub kind: OptKind,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ShortMode {
    Plain,
    Clusters,
    ClustersAndDigits,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum CwdAccess {
    Any,
    MustRead,
    MustReadLookOnly,
}

#[derive(Clone, Copy)]
pub(crate) enum Operands {
    ReadPaths,
    ReadPathsOneRequired,
    PatternThenReadPaths,
    SedScriptThenReadPaths,
    ClassNames,
    SinglePattern,
    SingleDateFormat,
    SingleReadPath,
    OptionalReadDir,
    FindExpr,
    NonEmptyTexts,
    OptionalTexts,
    None,
}

pub(crate) struct Row {
    pub program: &'static str,
    pub sub: &'static [&'static str],
    pub permission: &'static str,
    pub options: &'static [Opt],
    pub operands: Operands,
    pub short_mode: ShortMode,
    pub require_flag: Option<&'static str>,
    pub cwd_access: CwdAccess,
    pub usage: Option<&'static str>,
}

pub(crate) struct Positional<'a> {
    pub arg: &'a str,
    pub after_dashes: bool,
}

pub(crate) struct EvalSummary<'a> {
    pub positionals: Vec<Positional<'a>>,
    pub has_explicit_pattern: bool,
    pub has_required_flag: bool,
}

struct ParsedArgs<'a> {
    positionals: Vec<Positional<'a>>,
    read_files: Vec<&'a str>,
    has_explicit_pattern: bool,
    has_required_flag: bool,
    invalid_required: bool,
}

impl Row {
    pub(crate) fn find_option(&self, flag: &str) -> Option<&'static Opt> {
        self.options.iter().find(|opt| opt.names.contains(&flag))
    }

    pub(crate) fn unknown_option(&self, option: &str) -> Error {
        let message = match self.usage {
            Some(usage) => format!(
                "{}: option `{option}` is not allowed; {usage}",
                self.program
            ),
            None => format!("{}: unknown option `{option}`; leave it out", self.program),
        };
        Error::UnknownOption {
            program: self.program.into(),
            option: option.into(),
            message,
        }
    }

    pub(crate) fn usage_error(&self, fallback: &str) -> Error {
        Error::Refused(self.usage.unwrap_or(fallback).into())
    }

    pub(crate) fn eval(
        &self,
        call: &ToolCall<'_>,
        args: &[String],
        expandable: &[String],
    ) -> Result<(), Error> {
        self.eval_summary(call, args, expandable).map(|_| ())
    }

    pub(crate) fn eval_summary<'a>(
        &self,
        call: &ToolCall<'_>,
        args: &'a [String],
        expandable: &[String],
    ) -> Result<EvalSummary<'a>, Error> {
        match self.cwd_access {
            CwdAccess::Any => {}
            CwdAccess::MustRead | CwdAccess::MustReadLookOnly => {
                if !call.limits.may_read(".", &call.cwd) {
                    return Err(Error::Refused(format!(
                        "{} runs only in your own folders",
                        self.program
                    )));
                }
            }
        }
        let parsed = self.parse_args(args, call)?;
        if let Some(flag) = self.require_flag {
            if !parsed.has_required_flag || parsed.invalid_required {
                return Err(self.usage_error(&format!("{} requires {flag}", self.program)));
            }
        }
        for file in &parsed.read_files {
            self.check_read_path(call, file)?;
        }
        self.check_operands(call, &parsed, expandable)?;
        Ok(EvalSummary {
            positionals: parsed.positionals,
            has_explicit_pattern: parsed.has_explicit_pattern,
            has_required_flag: parsed.has_required_flag,
        })
    }

    fn parse_args<'a>(
        &self,
        args: &'a [String],
        call: &ToolCall<'_>,
    ) -> Result<ParsedArgs<'a>, Error> {
        let mut parsed = ParsedArgs {
            positionals: Vec::new(),
            read_files: Vec::new(),
            has_explicit_pattern: false,
            has_required_flag: false,
            invalid_required: false,
        };
        let mut after_dashes = false;
        let mut iter = args.iter().enumerate();
        while let Some((_, raw)) = iter.next() {
            let arg = raw.as_str();
            if !after_dashes && arg == "--" {
                after_dashes = true;
                continue;
            }
            if !after_dashes
                && matches!(self.operands, Operands::SingleDateFormat)
                && arg.starts_with('+')
            {
                parsed.positionals.push(Positional { arg, after_dashes });
                self.handle_long(arg, &mut iter, call, &mut parsed)?;
                continue;
            }
            if !after_dashes && arg.starts_with('-') && arg.len() > 1 {
                self.handle_short(arg, &mut iter, call, &mut parsed)?;
                continue;
            }
            parsed.positionals.push(Positional { arg, after_dashes });
        }
        Ok(parsed)
    }

    fn handle_long<'a>(
        &self,
        arg: &'a str,
        iter: &mut std::iter::Enumerate<std::slice::Iter<'a, String>>,
        call: &ToolCall<'_>,
        parsed: &mut ParsedArgs<'a>,
    ) -> Result<(), Error> {
        let (name, attached) = match arg.split_once('=') {
            Some((k, v)) => (k, Some(v)),
            None => (arg, None),
        };
        let Some(opt) = self.find_option(name) else {
            return Err(self.unknown_option(name));
        };
        self.consume_opt(opt, name, attached, iter, call, parsed)
    }

    fn handle_short<'a>(
        &self,
        arg: &'a str,
        iter: &mut std::iter::Enumerate<std::slice::Iter<'a, String>>,
        call: &ToolCall<'_>,
        parsed: &mut ParsedArgs<'a>,
    ) -> Result<(), Error> {
        if self.short_mode == ShortMode::ClustersAndDigits
            && arg[1..].bytes().all(|b| b.is_ascii_digit())
        {
            return Ok(());
        }
        let (exact_name, attached) = match arg.split_once('=') {
            Some((k, v)) => (k, Some(v)),
            None => (arg, None),
        };
        if let Some(opt) = self.find_option(exact_name) {
            return self.consume_opt(opt, exact_name, attached, iter, call, parsed);
        }
        if self.short_mode == ShortMode::Plain {
            return Err(self.unknown_option(exact_name));
        }
        let cluster = &arg[1..];
        for (at, ch) in cluster.char_indices() {
            let short = format!("-{ch}");
            let Some(opt) = self.find_option(&short) else {
                return Err(self.unknown_option(&short));
            };
            let rest = &cluster[at + ch.len_utf8()..];
            match opt.kind {
                OptKind::Flag | OptKind::RequireFlag => {
                    self.consume_opt(opt, &short, None, iter, call, parsed)?;
                }
                OptKind::OptionalValue(_)
                | OptKind::Value(_)
                | OptKind::ReadPath
                | OptKind::Pattern
                | OptKind::Classpath
                | OptKind::SedScript => {
                    let val = (!rest.is_empty()).then_some(rest);
                    return self.consume_opt(opt, &short, val, iter, call, parsed);
                }
            }
        }
        Ok(())
    }

    fn consume_opt<'a>(
        &self,
        opt: &Opt,
        flag: &str,
        attached: Option<&'a str>,
        iter: &mut std::iter::Enumerate<std::slice::Iter<'a, String>>,
        call: &ToolCall<'_>,
        parsed: &mut ParsedArgs<'a>,
    ) -> Result<(), Error> {
        match opt.kind {
            OptKind::Flag => {
                if attached.is_some() {
                    return Err(self.unknown_option(flag));
                }
                Ok(())
            }
            OptKind::RequireFlag => {
                if attached.is_some() {
                    return Err(self.unknown_option(flag));
                }
                parsed.has_required_flag = true;
                Ok(())
            }
            OptKind::OptionalValue(rule) => match attached {
                Some(val) if !rule.accepts(val) => Err(self.unknown_option(flag)),
                _ => Ok(()),
            },
            OptKind::Value(rule) => {
                let Some(val) = take_value(attached, iter) else {
                    return Err(
                        self.usage_error(&format!("{} option {flag} needs a value", self.program))
                    );
                };
                if rule.accepts(val) {
                    Ok(())
                } else {
                    Err(self.usage_error(&format!(
                        "{} option {flag} does not accept `{val}`",
                        self.program
                    )))
                }
            }
            OptKind::ReadPath => {
                let Some(val) = take_value(attached, iter) else {
                    return Err(
                        self.usage_error(&format!("{} option {flag} needs a path", self.program))
                    );
                };
                parsed.has_explicit_pattern = true;
                parsed.read_files.push(val);
                Ok(())
            }
            OptKind::Pattern => {
                if take_value(attached, iter).is_none() {
                    return Err(self
                        .usage_error(&format!("{} option {flag} needs a pattern", self.program)));
                }
                parsed.has_explicit_pattern = true;
                Ok(())
            }
            OptKind::Classpath => {
                let Some(val) = take_value(attached, iter) else {
                    return Err(self.usage_error(&format!(
                        "{} option {flag} needs a classpath",
                        self.program
                    )));
                };
                if classpath_ok(val, call) {
                    Ok(())
                } else {
                    Err(self.usage_error(&format!(
                        "{} classpath `{val}` is outside allowed folders",
                        self.program
                    )))
                }
            }
            OptKind::SedScript => {
                let Some(val) = take_value(attached, iter) else {
                    return Err(
                        self.usage_error(&format!("{} option {flag} needs a script", self.program))
                    );
                };
                if SedScript::is_read_only(val) {
                    parsed.has_explicit_pattern = true;
                    Ok(())
                } else {
                    parsed.invalid_required = true;
                    Err(self.usage_error(&format!("sed script `{val}` uses an unlisted command")))
                }
            }
        }
    }

    fn check_read_path(&self, call: &ToolCall<'_>, arg: &str) -> Result<(), Error> {
        let ToolCall {
            limits,
            cwd,
            session,
            ..
        } = call;
        let far = arg.starts_with(['/', '~'])
            || Path::new(arg).is_absolute()
            || arg.split(['/', '\\']).any(|part| part == "..");
        let on_disk = cwd.join(expand(arg)).symlink_metadata().is_ok();
        let look = limits.spec.builds
            && self.cwd_access == CwdAccess::MustReadLookOnly
            && LOOK_ONLY.iter().any(|path| expand(path) == expand(arg));
        if (far || on_disk)
            && !look
            && !limits.may_read(arg, cwd)
            && !limits.is_own_tool_output(arg, cwd, session.as_ref())
        {
            Err(limits.outside_read(arg, cwd))
        } else {
            Ok(())
        }
    }

    fn check_operands(
        &self,
        call: &ToolCall<'_>,
        parsed: &ParsedArgs<'_>,
        expandable: &[String],
    ) -> Result<(), Error> {
        match self.operands {
            Operands::ReadPaths => {
                for pos in &parsed.positionals {
                    self.check_read_path(call, pos.arg)?;
                }
                Ok(())
            }
            Operands::ReadPathsOneRequired => {
                if parsed.positionals.is_empty() {
                    return Err(
                        self.usage_error(&format!("{} needs at least one file", self.program))
                    );
                }
                for pos in &parsed.positionals {
                    self.check_read_path(call, pos.arg)?;
                }
                Ok(())
            }
            Operands::PatternThenReadPaths => {
                let mut skip_first = !parsed.has_explicit_pattern;
                for pos in &parsed.positionals {
                    if skip_first {
                        skip_first = false;
                        if !expandable.iter().any(|g| g == pos.arg) {
                            continue;
                        }
                    }
                    self.check_read_path(call, pos.arg)?;
                }
                Ok(())
            }
            Operands::SedScriptThenReadPaths => self.check_sed_operands(call, parsed),
            Operands::ClassNames => self.check_class_names(parsed),
            Operands::SinglePattern => match parsed.positionals.as_slice() {
                [_] => Ok(()),
                _ => Err(self.usage_error(&format!("{} takes one pattern", self.program))),
            },
            Operands::SingleDateFormat => self.check_date_operands(parsed),
            Operands::SingleReadPath => self.check_single_read_file_operand(call, parsed),
            Operands::OptionalReadDir => self.check_read_dir_operand(call, parsed),
            Operands::FindExpr => self.check_find_operands(call, parsed),
            Operands::NonEmptyTexts => {
                if !parsed.positionals.is_empty()
                    && parsed.positionals.iter().all(|pos| !pos.arg.is_empty())
                {
                    Ok(())
                } else {
                    Err(self.usage_error(&format!("{} needs at least one argument", self.program)))
                }
            }
            Operands::OptionalTexts => Ok(()),
            Operands::None => {
                if parsed.positionals.is_empty() {
                    Ok(())
                } else {
                    Err(self.usage_error(&format!("{} takes no extra arguments", self.program)))
                }
            }
        }
    }

    fn check_sed_operands(
        &self,
        call: &ToolCall<'_>,
        parsed: &ParsedArgs<'_>,
    ) -> Result<(), Error> {
        let mut rest = parsed.positionals.as_slice();
        if !parsed.has_explicit_pattern {
            let Some((script_pos, tail)) = rest.split_first() else {
                return Err(self.usage_error("sed needs a script and file"));
            };
            let script = script_pos.arg;
            if !SedScript::is_read_only(script) {
                return Err(
                    self.usage_error(&format!("sed script `{script}` uses an unlisted command"))
                );
            }
            rest = tail;
        }
        if rest.is_empty() {
            return Err(self.usage_error("sed needs at least one file"));
        }
        for pos in rest {
            self.check_read_path(call, pos.arg)?;
        }
        Ok(())
    }

    fn check_class_names(&self, parsed: &ParsedArgs<'_>) -> Result<(), Error> {
        if parsed.positionals.is_empty() {
            return Err(self.usage_error("javap needs at least one class name"));
        }
        for pos in &parsed.positionals {
            let arg = pos.arg;
            let valid = !arg.is_empty()
                && !arg.starts_with(['-', '@'])
                && !arg.contains(['/', '\\'])
                && !arg.contains("..")
                && arg
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "._$".contains(c));
            if !valid {
                return Err(self.usage_error(&format!("javap bad class name `{arg}`")));
            }
        }
        Ok(())
    }

    fn check_date_operands(&self, parsed: &ParsedArgs<'_>) -> Result<(), Error> {
        match parsed.positionals.as_slice() {
            [] => Ok(()),
            [pos] if pos.arg.starts_with('+') => Ok(()),
            _ => Err(self.usage_error("date runs only with +<format>")),
        }
    }

    fn check_single_read_file_operand(
        &self,
        call: &ToolCall<'_>,
        parsed: &ParsedArgs<'_>,
    ) -> Result<(), Error> {
        match parsed.positionals.as_slice() {
            [pos]
                if !pos.arg.starts_with('-')
                    && !pos.arg.split(['/', '\\']).any(|part| part == "..")
                    && call.limits.may_read(pos.arg, &call.cwd) =>
            {
                Ok(())
            }
            _ => Err(self.usage_error(&format!("{} path is outside read folders", self.program))),
        }
    }

    fn check_read_dir_operand(
        &self,
        call: &ToolCall<'_>,
        parsed: &ParsedArgs<'_>,
    ) -> Result<(), Error> {
        let dir = match parsed.positionals.as_slice() {
            [] => ".",
            [pos] => pos.arg,
            _ => return Err(self.usage_error("kustomize takes at most one folder")),
        };
        if !dir.starts_with('-')
            && !dir.contains("://")
            && !dir.contains("git::")
            && !dir.split(['/', '\\']).any(|part| part == "..")
            && call.limits.may_read(dir, &call.cwd)
        {
            Ok(())
        } else {
            Err(self.usage_error("kustomize folder is outside read folders"))
        }
    }

    fn check_find_operands(
        &self,
        call: &ToolCall<'_>,
        parsed: &ParsedArgs<'_>,
    ) -> Result<(), Error> {
        for pos in &parsed.positionals {
            let arg = pos.arg;
            if matches!(arg, "!" | "(" | ")") {
                continue;
            }
            self.check_read_path(call, arg)?;
        }
        Ok(())
    }
}

fn take_value<'a>(
    attached: Option<&'a str>,
    iter: &mut std::iter::Enumerate<std::slice::Iter<'a, String>>,
) -> Option<&'a str> {
    attached.or_else(|| iter.next().map(|(_, v)| v.as_str()))
}

fn classpath_ok(value: &str, call: &ToolCall<'_>) -> bool {
    let m2 = resolve(&expand("~/.m2"), Path::new("/"));
    !value.is_empty()
        && value.split(':').all(|entry| {
            !entry.is_empty()
                && !entry.split(['/', '\\']).any(|part| part == "..")
                && (call.limits.may_read(entry, &call.cwd)
                    || (Path::new(entry)
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("jar"))
                        && resolve(&expand(entry), &call.cwd).starts_with(&m2)))
        })
}
