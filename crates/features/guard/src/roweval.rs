use std::path::Path;

use prw_core::session::Kind;

use crate::limits::{expand, resolve};
use crate::printformat::PrintFormat;
use crate::sed::SedScript;
use crate::shell::{glob_dir, ShellWord};
use crate::tools::ToolCall;
use crate::valuerule::ValueRule;
use crate::Error;

const LOOK_ONLY: [&str; 3] = [
    "~/.m2/settings.xml",
    "/var/run/docker.sock",
    "~/.docker/run/docker.sock",
];

#[derive(Clone, Copy)]
pub(crate) enum OptKind {
    Flag,
    OptionalValue(ValueRule),
    Value(ValueRule),
    ReadPath,
    WritePath,
    Pattern,
    Classpath,
    SedScript,
    RequireFlag,
    InPlace,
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
    SedScriptThenPaths,
    CopyPaths,
    WritePaths,
    OptionalWritePaths,
    ClassNames,
    SinglePattern,
    SingleDateFormat,
    SingleReadPath,
    OptionalReadPath,
    OptionalReadDir,
    FindExpr,
    NonEmptyTexts,
    OptionalTexts,
    PrintedTexts,
    FormatThenPrintedTexts,
    None,
}

impl Operands {
    fn next_word_is_printed(self, before: &[Positional<'_>]) -> bool {
        matches!(self, Self::PrintedTexts)
            || (matches!(self, Self::FormatThenPrintedTexts) && !before.is_empty())
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Row {
    pub program: &'static str,
    pub sub: &'static [&'static str],
    pub options: &'static [Opt],
    pub operands: Operands,
    pub short_mode: ShortMode,
    pub require_flag: Option<&'static str>,
    pub cwd_access: CwdAccess,
    pub usage: Option<&'static str>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ScriptMode {
    Default,
    Quiet,
    InPlace,
    Both,
}

impl ScriptMode {
    fn with_quiet(self) -> Self {
        match self {
            Self::Default | Self::Quiet => Self::Quiet,
            Self::InPlace | Self::Both => Self::Both,
        }
    }

    fn with_in_place(self) -> Self {
        match self {
            Self::Default | Self::InPlace => Self::InPlace,
            Self::Quiet | Self::Both => Self::Both,
        }
    }

    fn has_quiet(self) -> bool {
        matches!(self, Self::Quiet | Self::Both)
    }

    fn has_in_place(self) -> bool {
        matches!(self, Self::InPlace | Self::Both)
    }
}

pub(crate) struct Positional<'a> {
    pub word: &'a ShellWord,
    pub after_dashes: bool,
}

pub(crate) struct EvalSummary<'a> {
    pub positionals: Vec<Positional<'a>>,
    pub option_globs: Vec<&'a ShellWord>,
    pub has_explicit_pattern: bool,
    pub has_quiet_flag: bool,
}

#[derive(Clone, Copy)]
struct Attached<'a> {
    value: &'a str,
    word: &'a ShellWord,
}

impl Attached<'_> {
    fn has_glob(self) -> bool {
        self.word.glob_prefix.is_some()
    }
}

enum InPlaceSuffix<'a> {
    None,
    Bare,
    Explicit(&'a str),
}

struct ParsedArgs<'a> {
    positionals: Vec<Positional<'a>>,
    read_files: Vec<&'a ShellWord>,
    pattern_globs: Vec<&'a ShellWord>,
    write_files: Vec<(&'a str, bool)>,
    in_place_suffix: InPlaceSuffix<'a>,
    script_mode: ScriptMode,
    has_explicit_pattern: bool,
    is_recursive: bool,
    no_dereference: bool,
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

    pub(crate) fn eval(&self, call: &ToolCall<'_>, args: &[ShellWord]) -> Result<(), Error> {
        self.eval_summary(call, args).map(|_| ())
    }

    pub(crate) fn eval_summary<'a>(
        &self,
        call: &ToolCall<'_>,
        args: &'a [ShellWord],
    ) -> Result<EvalSummary<'a>, Error> {
        match self.cwd_access {
            CwdAccess::Any => {}
            CwdAccess::MustRead | CwdAccess::MustReadLookOnly => {
                if !call.may_read(".") {
                    return Err(Error::Refused(format!(
                        "{} runs only in your own folders",
                        self.program
                    )));
                }
            }
        }
        let parsed = self.parse_args(args, call)?;
        if let Some(flag) = self.require_flag {
            if !parsed.script_mode.has_quiet() {
                return Err(self.usage_error(&format!("{} requires {flag}", self.program)));
            }
        }
        if self.program == "diff" && parsed.is_recursive && !parsed.no_dereference {
            return Err(Error::Refused(
                "recursive diff follows symlinks; add --no-dereference".into(),
            ));
        }
        if self.program == "cp" && parsed.is_recursive && !parsed.no_dereference {
            return Err(Error::Refused(
                "recursive cp follows symlinks; use cp -RP or cp -a".into(),
            ));
        }
        for file in &parsed.read_files {
            self.check_read_word(call, file)?;
            if file.glob_prefix.is_some() && self.searches_recursively(&parsed) {
                self.check_tree_word(call, file)?;
            }
        }
        for word in &parsed.pattern_globs {
            self.check_read_word(call, word)?;
            if self.searches_recursively(&parsed) {
                self.check_tree_word(call, word)?;
            }
        }
        for &(path, has_glob) in &parsed.write_files {
            if has_glob {
                return Err(Error::Refused(format!(
                    "{} cannot write to wildcard path {path}",
                    self.program
                )));
            }
            call.write(path)?;
        }
        self.check_operands(call, &parsed)?;
        let mut option_globs = parsed.pattern_globs;
        option_globs.extend(
            parsed
                .read_files
                .into_iter()
                .filter(|word| word.glob_prefix.is_some()),
        );
        Ok(EvalSummary {
            positionals: parsed.positionals,
            option_globs,
            has_explicit_pattern: parsed.has_explicit_pattern,
            has_quiet_flag: parsed.script_mode.has_quiet(),
        })
    }

    fn parse_args<'a>(
        &self,
        args: &'a [ShellWord],
        call: &ToolCall<'_>,
    ) -> Result<ParsedArgs<'a>, Error> {
        let mut parsed = ParsedArgs {
            positionals: Vec::new(),
            read_files: Vec::new(),
            pattern_globs: Vec::new(),
            write_files: Vec::new(),
            in_place_suffix: InPlaceSuffix::None,
            script_mode: ScriptMode::Default,
            has_explicit_pattern: false,
            is_recursive: false,
            no_dereference: false,
        };
        let mut after_dashes = false;
        let mut iter = args.iter().peekable();
        while let Some(word) = iter.next() {
            let arg = word.text.as_str();
            if self.operands.next_word_is_printed(&parsed.positionals) {
                parsed.positionals.push(Positional { word, after_dashes });
                continue;
            }
            if !after_dashes && arg == "--" {
                after_dashes = true;
                continue;
            }
            if !after_dashes
                && matches!(self.operands, Operands::SingleDateFormat)
                && arg.starts_with('+')
            {
                parsed.positionals.push(Positional { word, after_dashes });
                continue;
            }
            if !after_dashes && arg.starts_with("--") {
                self.handle_long(word, &mut iter, call, &mut parsed)?;
                continue;
            }
            if !after_dashes && arg.starts_with('-') && arg.len() > 1 {
                self.handle_short(word, &mut iter, call, &mut parsed)?;
                continue;
            }
            parsed.positionals.push(Positional { word, after_dashes });
        }
        Ok(parsed)
    }

    fn handle_long<'a>(
        &self,
        word: &'a ShellWord,
        iter: &mut std::iter::Peekable<std::slice::Iter<'a, ShellWord>>,
        call: &ToolCall<'_>,
        parsed: &mut ParsedArgs<'a>,
    ) -> Result<(), Error> {
        let arg = word.text.as_str();
        let (name, attached) = match arg.split_once('=') {
            Some((k, v)) => (k, Some(Attached { value: v, word })),
            None => (arg, None),
        };
        let Some(opt) = self.find_option(name) else {
            return Err(self.unknown_option(name));
        };
        self.consume_opt(opt, name, attached, iter, call, parsed)
    }

    fn handle_short<'a>(
        &self,
        word: &'a ShellWord,
        iter: &mut std::iter::Peekable<std::slice::Iter<'a, ShellWord>>,
        call: &ToolCall<'_>,
        parsed: &mut ParsedArgs<'a>,
    ) -> Result<(), Error> {
        let arg = word.text.as_str();
        if self.short_mode == ShortMode::ClustersAndDigits
            && arg[1..].bytes().all(|b| b.is_ascii_digit())
        {
            return Ok(());
        }
        let (exact_name, attached) = match arg.split_once('=') {
            Some((k, v)) => (k, Some(Attached { value: v, word })),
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
                | OptKind::WritePath
                | OptKind::Pattern
                | OptKind::Classpath
                | OptKind::SedScript
                | OptKind::InPlace => {
                    let val = (!rest.is_empty()).then_some(Attached { value: rest, word });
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
        attached: Option<Attached<'a>>,
        iter: &mut std::iter::Peekable<std::slice::Iter<'a, ShellWord>>,
        call: &ToolCall<'_>,
        parsed: &mut ParsedArgs<'a>,
    ) -> Result<(), Error> {
        match opt.kind {
            OptKind::Flag => {
                if attached.is_some() {
                    return Err(self.unknown_option(flag));
                }
                if self.program == "cp" {
                    match flag {
                        "-R" | "--recursive" => parsed.is_recursive = true,
                        "-a" | "--archive" => {
                            parsed.is_recursive = true;
                            parsed.no_dereference = true;
                        }
                        "-P" => parsed.no_dereference = true,
                        _ => {}
                    }
                } else if self.program == "diff" {
                    match flag {
                        "-r" | "--recursive" => parsed.is_recursive = true,
                        "--no-dereference" => parsed.no_dereference = true,
                        _ => {}
                    }
                } else if (self.program == "grep" && matches!(flag, "-r" | "--recursive"))
                    || (self.program == "ls" && matches!(flag, "-R" | "--recursive"))
                {
                    parsed.is_recursive = true;
                }
                Ok(())
            }
            OptKind::RequireFlag => {
                if attached.is_some() {
                    return Err(self.unknown_option(flag));
                }
                parsed.script_mode = parsed.script_mode.with_quiet();
                Ok(())
            }
            OptKind::InPlace => {
                parsed.script_mode = parsed.script_mode.with_in_place();
                if let Some(att) = attached {
                    if att.has_glob() {
                        return Err(self.unquoted_wildcard_error(flag));
                    }
                    let ext = att.value;
                    if ext.contains(['/', '\\']) || ext.contains("..") {
                        return Err(self.usage_error("sed backup suffix cannot cross folders"));
                    }
                    parsed.in_place_suffix = InPlaceSuffix::Explicit(ext);
                } else if flag == "--in-place"
                    || iter.next_if(|next| next.text.is_empty()).is_some()
                {
                } else {
                    if iter.peek().is_some_and(|next| next.text.starts_with('-')) {
                        return Err(self.usage_error(
                            "sed -i before another option needs an explicit suffix (-i '' or -i.bak)",
                        ));
                    }
                    parsed.in_place_suffix = InPlaceSuffix::Bare;
                }
                Ok(())
            }
            OptKind::OptionalValue(rule) => match attached {
                Some(att) if att.has_glob() => Err(self.unquoted_wildcard_error(flag)),
                Some(att) if !rule.accepts(att.value) => Err(self.unknown_option(flag)),
                _ => Ok(()),
            },
            OptKind::Value(rule) => {
                let val = self.take_plain_value(flag, "value", attached, iter)?;
                if rule.accepts(val) {
                    if self.program == "grep"
                        && flag == "-d"
                        && !matches!(val.to_ascii_lowercase().as_str(), "read" | "skip")
                    {
                        parsed.is_recursive = true;
                    }
                    Ok(())
                } else {
                    Err(self.usage_error(&format!(
                        "{} option {flag} does not accept `{val}`",
                        self.program
                    )))
                }
            }
            OptKind::ReadPath
            | OptKind::WritePath
            | OptKind::Pattern
            | OptKind::Classpath
            | OptKind::SedScript => {
                self.consume_rich_opt(opt.kind, flag, attached, iter, call, parsed)
            }
        }
    }

    fn unquoted_wildcard_error(&self, flag: &str) -> Error {
        self.usage_error(&format!(
            "{} option {flag} cannot use an unquoted wildcard",
            self.program
        ))
    }

    fn take_plain_value<'a>(
        &self,
        flag: &str,
        what: &str,
        attached: Option<Attached<'a>>,
        iter: &mut std::iter::Peekable<std::slice::Iter<'a, ShellWord>>,
    ) -> Result<&'a str, Error> {
        let Some((val, has_glob)) = take_text_value(attached, iter) else {
            return Err(self.usage_error(&format!("{} option {flag} needs a {what}", self.program)));
        };
        if has_glob {
            return Err(self.unquoted_wildcard_error(flag));
        }
        Ok(val)
    }

    fn consume_rich_opt<'a>(
        &self,
        kind: OptKind,
        flag: &str,
        attached: Option<Attached<'a>>,
        iter: &mut std::iter::Peekable<std::slice::Iter<'a, ShellWord>>,
        call: &ToolCall<'_>,
        parsed: &mut ParsedArgs<'a>,
    ) -> Result<(), Error> {
        match kind {
            OptKind::ReadPath => {
                if let Some(att) = attached {
                    if att.has_glob() {
                        return Err(self.usage_error(&format!(
                            "{} option {flag} cannot use a wildcard",
                            self.program
                        )));
                    }
                    self.check_read_path(call, att.value)?;
                    parsed.has_explicit_pattern = true;
                    return Ok(());
                }
                let Some(word) = iter.next() else {
                    return Err(
                        self.usage_error(&format!("{} option {flag} needs a path", self.program))
                    );
                };
                parsed.has_explicit_pattern = true;
                parsed.read_files.push(word);
                Ok(())
            }
            OptKind::WritePath => {
                let Some((val, glob)) = take_text_value(attached, iter) else {
                    return Err(
                        self.usage_error(&format!("{} option {flag} needs a path", self.program))
                    );
                };
                parsed.write_files.push((val, glob));
                Ok(())
            }
            OptKind::Pattern => {
                if let Some(att) = attached {
                    if att.has_glob() {
                        return Err(self.unquoted_wildcard_error(flag));
                    }
                } else {
                    let Some(word) = iter.next() else {
                        return Err(self.usage_error(&format!(
                            "{} option {flag} needs a pattern",
                            self.program
                        )));
                    };
                    if word.glob_prefix.is_some() {
                        parsed.pattern_globs.push(word);
                    }
                }
                parsed.has_explicit_pattern = true;
                Ok(())
            }
            OptKind::Classpath => {
                let val = self.take_plain_value(flag, "classpath", attached, iter)?;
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
                let val = self.take_plain_value(flag, "script", attached, iter)?;
                if SedScript::is_read_only(val) {
                    parsed.has_explicit_pattern = true;
                    Ok(())
                } else {
                    Err(self.usage_error(&format!("sed script `{val}` uses an unlisted command")))
                }
            }
            OptKind::Flag
            | OptKind::RequireFlag
            | OptKind::InPlace
            | OptKind::OptionalValue(_)
            | OptKind::Value(_) => Ok(()),
        }
    }

    fn searches_recursively(&self, parsed: &ParsedArgs<'_>) -> bool {
        parsed.is_recursive || matches!(self.program, "rg" | "find" | "tree")
    }

    fn check_tree_word(&self, call: &ToolCall<'_>, word: &ShellWord) -> Result<(), Error> {
        let target = match &word.glob_prefix {
            Some(prefix) => match glob_dir(prefix) {
                Some(dir) => dir,
                None => return Err(call.limits.outside_read(&word.text, &call.cwd)),
            },
            None => word.text.as_str(),
        };
        self.check_tree_target(call, target, &word.text)
    }

    fn check_tree_target(&self, call: &ToolCall<'_>, target: &str, raw: &str) -> Result<(), Error> {
        if crate::limits::Limits::contains_tokens_dir(target, &call.cwd, call.state_dir) {
            return Err(call.limits.outside_read(raw, &call.cwd));
        }
        if matches!(self.program, "grep" | "find") {
            call.check_read_symlinks_under(target, raw, true)?;
        }
        Ok(())
    }

    pub(crate) fn check_read_word(
        &self,
        call: &ToolCall<'_>,
        word: &ShellWord,
    ) -> Result<(), Error> {
        if let Some(prefix) = &word.glob_prefix {
            if word.has_parent_or_glob_traversal() {
                return Err(call.limits.outside_read(&word.text, &call.cwd));
            }
            let Some(target) = glob_dir(prefix) else {
                return Err(call.limits.outside_read(&word.text, &call.cwd));
            };
            if (word.is_multi_segment_glob() || self.program == "ls")
                && crate::limits::Limits::contains_tokens_dir(target, &call.cwd, call.state_dir)
            {
                return Err(call.limits.outside_read(&word.text, &call.cwd));
            }
            self.check_read_path(call, target)?;
            call.check_read_symlinks_under(target, &word.text, word.is_multi_segment_glob())
        } else {
            self.check_read_path(call, &word.text)
        }
    }

    fn check_read_path(&self, call: &ToolCall<'_>, arg: &str) -> Result<(), Error> {
        let ToolCall {
            limits,
            cwd,
            session,
            ..
        } = call;
        if crate::limits::Limits::is_tokens_path(arg, cwd, call.state_dir) {
            return Err(limits.outside_read(arg, cwd));
        }
        let far = arg.starts_with(['/', '~'])
            || Path::new(arg).is_absolute()
            || arg.split(['/', '\\']).any(|part| part == "..");
        let on_disk = cwd.join(expand(arg)).symlink_metadata().is_ok();
        let look = limits.spec.builds
            && self.cwd_access == CwdAccess::MustReadLookOnly
            && LOOK_ONLY.iter().any(|path| expand(path) == expand(arg));
        let cwd_outside = !call.may_read(".");
        if (far || on_disk || cwd_outside)
            && !look
            && !call.may_read(arg)
            && !limits.is_own_tool_output(arg, cwd, session.as_ref())
            && !limits.is_own_scratchpad(arg, cwd, session.as_ref())
        {
            Err(limits.outside_read(arg, cwd))
        } else {
            Ok(())
        }
    }

    fn check_write_word(&self, call: &ToolCall<'_>, word: &ShellWord) -> Result<(), Error> {
        if word.glob_prefix.is_some() {
            return Err(Error::Refused(format!(
                "{} cannot write to wildcard path {}",
                self.program, word.text
            )));
        }
        call.write(&word.text)
    }

    fn check_operands(&self, call: &ToolCall<'_>, parsed: &ParsedArgs<'_>) -> Result<(), Error> {
        match self.operands {
            Operands::ReadPaths => {
                self.check_all_read_paths(call, &parsed.positionals)?;
                if self.searches_recursively(parsed) {
                    if parsed.positionals.is_empty() {
                        self.check_tree_target(call, ".", ".")?;
                    } else {
                        for pos in &parsed.positionals {
                            self.check_tree_word(call, pos.word)?;
                        }
                    }
                }
                Ok(())
            }
            Operands::ReadPathsOneRequired => {
                if parsed.positionals.is_empty() {
                    return Err(
                        self.usage_error(&format!("{} needs at least one file", self.program))
                    );
                }
                self.check_all_read_paths(call, &parsed.positionals)?;
                if self.searches_recursively(parsed) {
                    for pos in &parsed.positionals {
                        self.check_tree_word(call, pos.word)?;
                    }
                }
                Ok(())
            }
            Operands::PatternThenReadPaths => {
                let mut skip_first = !parsed.has_explicit_pattern;
                let mut had_path = false;
                for pos in &parsed.positionals {
                    if skip_first {
                        skip_first = false;
                        if pos.word.glob_prefix.is_some() {
                            self.check_read_word(call, pos.word)?;
                            if self.searches_recursively(parsed) {
                                self.check_tree_word(call, pos.word)?;
                            }
                        }
                        continue;
                    }
                    had_path = true;
                    self.check_read_word(call, pos.word)?;
                    if self.searches_recursively(parsed) {
                        self.check_tree_word(call, pos.word)?;
                    }
                }
                if self.searches_recursively(parsed) && !had_path {
                    self.check_tree_target(call, ".", ".")?;
                }
                Ok(())
            }
            Operands::SedScriptThenPaths => self.check_sed_operands(call, parsed),
            Operands::CopyPaths => self.check_copy_operands(call, parsed),
            Operands::WritePaths => {
                if parsed.positionals.is_empty() {
                    return Err(
                        self.usage_error(&format!("{} needs at least one target", self.program))
                    );
                }
                for pos in &parsed.positionals {
                    self.check_write_word(call, pos.word)?;
                }
                Ok(())
            }
            Operands::OptionalWritePaths => {
                for pos in &parsed.positionals {
                    self.check_write_word(call, pos.word)?;
                }
                Ok(())
            }
            Operands::ClassNames => self.check_class_names(parsed),
            Operands::SinglePattern => match parsed.positionals.as_slice() {
                [pat] if pat.word.glob_prefix.is_some() => Err(self.usage_error(&format!(
                    "{} pattern cannot use an unquoted wildcard",
                    self.program
                ))),
                [_] => Ok(()),
                _ => Err(self.usage_error(&format!("{} takes one pattern", self.program))),
            },
            Operands::SingleDateFormat => self.check_date_operands(parsed),
            Operands::SingleReadPath => self.check_single_read_file_operand(call, parsed),
            Operands::OptionalReadPath => self.check_optional_read_path(call, parsed),
            Operands::OptionalReadDir => self.check_read_dir_operand(call, parsed),
            Operands::FindExpr => self.check_find_operands(call, parsed),
            Operands::NonEmptyTexts => self.check_non_empty_texts(parsed),
            Operands::FormatThenPrintedTexts => self.check_print_operands(parsed),
            Operands::OptionalTexts | Operands::PrintedTexts => Ok(()),
            Operands::None => {
                if parsed.positionals.is_empty() {
                    Ok(())
                } else {
                    Err(self.usage_error(&format!("{} takes no extra arguments", self.program)))
                }
            }
        }
    }

    fn check_non_empty_texts(&self, parsed: &ParsedArgs<'_>) -> Result<(), Error> {
        if !parsed.positionals.is_empty()
            && parsed.positionals.iter().all(|p| !p.word.text.is_empty())
        {
            Ok(())
        } else {
            Err(self.usage_error(&format!("{} needs at least one argument", self.program)))
        }
    }

    fn check_print_operands(&self, parsed: &ParsedArgs<'_>) -> Result<(), Error> {
        self.check_non_empty_texts(parsed)?;
        let Some((format, printed)) = parsed.positionals.split_first() else {
            return Ok(());
        };
        if format.word.glob_prefix.is_some() {
            return Err(self.usage_error(&format!(
                "{} takes its format in quotes: a wildcard would put file names there",
                self.program
            )));
        }
        if PrintFormat::prints_text_only(&format.word.text)
            || printed
                .iter()
                .all(|p| ValueRule::SignedDecimal.accepts(&p.word.text))
        {
            Ok(())
        } else {
            Err(self.usage_error(&format!(
                "{} works out the arguments of %d, %x, %f and * as arithmetic: use %s, or give plain numbers",
                self.program
            )))
        }
    }

    fn check_all_read_paths(
        &self,
        call: &ToolCall<'_>,
        words: &[Positional<'_>],
    ) -> Result<(), Error> {
        for pos in words {
            self.check_read_word(call, pos.word)?;
        }
        Ok(())
    }

    fn check_copy_operands(
        &self,
        call: &ToolCall<'_>,
        parsed: &ParsedArgs<'_>,
    ) -> Result<(), Error> {
        let Some((dest, sources)) = parsed.positionals.split_last() else {
            return Err(self.usage_error("cp needs source and destination"));
        };
        if sources.is_empty() {
            return Err(self.usage_error("cp needs source and destination"));
        }
        if dest.word.glob_prefix.is_some() {
            return Err(Error::Refused(format!(
                "{} cannot write to wildcard path {}",
                self.program, dest.word.text
            )));
        }
        for src in sources {
            self.check_read_word(call, src.word)?;
            if parsed.is_recursive {
                self.check_tree_word(call, src.word)?;
            }
            call.write_from(&dest.word.text, src.word, parsed.is_recursive)?;
        }
        Ok(())
    }

    fn check_sed_operands(
        &self,
        call: &ToolCall<'_>,
        parsed: &ParsedArgs<'_>,
    ) -> Result<(), Error> {
        let mut rest = parsed.positionals.as_slice();
        if !parsed.has_explicit_pattern {
            let Some((script, tail)) = rest.split_first() else {
                return Err(self.usage_error("sed needs a script"));
            };
            if script.word.glob_prefix.is_some() {
                return Err(self.usage_error("sed script cannot use an unquoted wildcard"));
            }
            if !SedScript::is_read_only(&script.word.text) {
                return Err(self.usage_error(&format!(
                    "sed script `{}` uses an unlisted command",
                    script.word.text
                )));
            }
            rest = tail;
        }
        if !parsed.script_mode.has_in_place() {
            return self.check_all_read_paths(call, rest);
        }
        if matches!(parsed.in_place_suffix, InPlaceSuffix::Bare)
            && (parsed.has_explicit_pattern || rest.len() != 1)
        {
            return Err(self.usage_error(
                "sed -i with multiple files or -e needs an explicit suffix (-i '' or -i.bak)",
            ));
        }
        if rest.is_empty() {
            return Err(self.usage_error("sed -i needs at least one file"));
        }
        for file in rest {
            self.check_write_word(call, file.word)?;
            if let InPlaceSuffix::Explicit(ext) = parsed.in_place_suffix {
                if !ext.is_empty() {
                    call.write(&format!("{}{ext}", file.word.text))?;
                }
            }
        }
        Ok(())
    }

    fn check_class_names(&self, parsed: &ParsedArgs<'_>) -> Result<(), Error> {
        if parsed.positionals.is_empty() {
            return Err(self.usage_error("javap needs at least one class name"));
        }
        for pos in &parsed.positionals {
            let arg = pos.word.text.as_str();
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
            [pos] if pos.word.text.starts_with('+') => Ok(()),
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
                if pos.word.glob_prefix.is_none()
                    && !pos.word.text.starts_with('-')
                    && !pos.word.text.split(['/', '\\']).any(|part| part == "..")
                    && (call.may_read(&pos.word.text)
                        || call.limits.is_own_scratchpad(
                            &pos.word.text,
                            &call.cwd,
                            call.session.as_ref(),
                        )) =>
            {
                Ok(())
            }
            _ => Err(self.usage_error(&format!("{} path is outside read folders", self.program))),
        }
    }

    fn check_optional_read_path(
        &self,
        call: &ToolCall<'_>,
        parsed: &ParsedArgs<'_>,
    ) -> Result<(), Error> {
        match parsed.positionals.as_slice() {
            [] => Ok(()),
            [pos] if pos.word.glob_prefix.is_none() => self.check_read_word(call, pos.word),
            _ => Err(self.usage_error(&format!(
                "{} reads at most one file, named without wildcards",
                self.program
            ))),
        }
    }

    fn check_read_dir_operand(
        &self,
        call: &ToolCall<'_>,
        parsed: &ParsedArgs<'_>,
    ) -> Result<(), Error> {
        if call.limits.kind == Kind::Review {
            return Err(Error::KeptOff(
                "kustomize is kept off in review sessions because kustomization.yaml can fetch remote URLs".into(),
            ));
        }
        let dir = match parsed.positionals.as_slice() {
            [] => ".",
            [pos] => {
                if pos.word.glob_prefix.is_some() {
                    return Err(self.usage_error("kustomize folder cannot use wildcards"));
                }
                pos.word.text.as_str()
            }
            _ => return Err(self.usage_error("kustomize takes at most one folder")),
        };
        if !dir.starts_with('-')
            && !dir.contains("://")
            && !dir.contains("git::")
            && !dir.split(['/', '\\']).any(|part| part == "..")
            && call.may_read(dir)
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
            if matches!(pos.word.text.as_str(), "!" | "(" | ")") {
                continue;
            }
            self.check_read_word(call, pos.word)?;
            if self.searches_recursively(parsed) {
                self.check_tree_word(call, pos.word)?;
            }
        }
        Ok(())
    }
}

fn take_text_value<'a>(
    attached: Option<Attached<'a>>,
    iter: &mut std::iter::Peekable<std::slice::Iter<'a, ShellWord>>,
) -> Option<(&'a str, bool)> {
    attached.map(|att| (att.value, att.has_glob())).or_else(|| {
        iter.next()
            .map(|word| (word.text.as_str(), word.glob_prefix.is_some()))
    })
}

fn classpath_ok(value: &str, call: &ToolCall<'_>) -> bool {
    let m2 = resolve(&expand("~/.m2"), Path::new("/"));
    !value.is_empty()
        && value.split(':').all(|entry| {
            !entry.is_empty()
                && !entry.split(['/', '\\']).any(|part| part == "..")
                && (call.may_read(entry)
                    || (Path::new(entry)
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("jar"))
                        && resolve(&expand(entry), &call.cwd).starts_with(&m2)))
        })
}
