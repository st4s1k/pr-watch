use brush_parser::ast::{
    self, AndOr, Command, CommandPrefixOrSuffixItem, CompoundCommand, IoFileRedirectKind,
    IoFileRedirectTarget, IoRedirect, SeparatorOperator,
};
use brush_parser::word::{self, WordPiece};
use brush_parser::{ParseError, ParserOptions, Token, TokenizerError};
use prw_types::System;

use crate::Error;

pub const PLAIN: &str = "only lists, pipelines, redirects, and plain arguments are allowed";

pub(crate) const WINDOWS_BACKSLASH_HINT: &str =
    "backslash in command on Windows changes between bash and PowerShell: use / or single quotes";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ShellWord {
    pub(crate) text: String,
    pub(crate) glob_prefix: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Redirect {
    Read(String),
    Write(String),
    DupStderrToStdout,
    HeredocQuoted,
}

#[derive(Clone, Debug)]
pub(crate) struct SimpleCommand {
    pub(crate) words: Vec<ShellWord>,
    pub(crate) redirects: Vec<Redirect>,
}

impl SimpleCommand {
    pub(crate) fn texts(&self) -> Vec<String> {
        self.words.iter().map(|word| word.text.clone()).collect()
    }
}

#[derive(Clone, Debug)]
pub(crate) struct CommandLine {
    pub(crate) parts: Vec<SimpleCommand>,
}

impl CommandLine {
    pub(crate) fn parse(text: &str) -> Result<CommandLine, Error> {
        Self::parse_for(text, System::current())
    }

    pub(crate) fn parse_for(text: &str, os: System) -> Result<CommandLine, Error> {
        let opts = ParserOptions {
            tilde_expansion_at_word_start: false,
            enable_extended_globbing: false,
            ..ParserOptions::default()
        };
        let tokens = brush_parser::tokenize_str_with_options(text, &opts.tokenizer_options())
            .map_err(|why| map_tokenizer_error(&why))?;
        check_tokens(text, &tokens)?;
        let program =
            brush_parser::parse_tokens(&tokens, &opts).map_err(|why| map_parse_error(&why))?;
        extract_program(&program, &opts, os)
    }
}

fn map_tokenizer_error(err: &TokenizerError) -> Error {
    match err {
        TokenizerError::UnterminatedSingleQuote(_)
        | TokenizerError::UnterminatedDoubleQuote(_)
        | TokenizerError::UnterminatedEscapeSequence => {
            Error::Shell("a quote is not closed".into())
        }
        _ => Error::Shell(PLAIN.into()),
    }
}

fn map_parse_error(err: &ParseError) -> Error {
    match err {
        ParseError::Tokenizing { inner, .. } => map_tokenizer_error(inner),
        _ => Error::Shell(PLAIN.into()),
    }
}

fn check_tokens(text: &str, tokens: &[Token]) -> Result<(), Error> {
    if tokens.is_empty() {
        return if text.trim().is_empty() {
            Err("the command is empty".into())
        } else {
            Err(Error::Shell(PLAIN.into()))
        };
    }
    Ok(())
}

fn extract_program(
    program: &brush_parser::ast::Program,
    opts: &ParserOptions,
    os: System,
) -> Result<CommandLine, Error> {
    if program.complete_commands.is_empty() {
        return Err("the command is empty".into());
    }
    let mut parts = Vec::new();
    for complete in &program.complete_commands {
        for item in &complete.0 {
            if matches!(item.1, SeparatorOperator::Async) {
                return Err(Error::Shell(
                    "background & is not allowed; use the tool's background mode".into(),
                ));
            }
            extract_pipeline(&item.0.first, opts, os, &mut parts)?;
            for next in &item.0.additional {
                let pipeline = match next {
                    AndOr::And(p) | AndOr::Or(p) => p,
                };
                extract_pipeline(pipeline, opts, os, &mut parts)?;
            }
        }
    }
    if parts.is_empty() {
        Err("the command is empty".into())
    } else {
        Ok(CommandLine { parts })
    }
}

fn extract_pipeline(
    pipeline: &ast::Pipeline,
    opts: &ParserOptions,
    os: System,
    out: &mut Vec<SimpleCommand>,
) -> Result<(), Error> {
    if pipeline.timed.is_some() || pipeline.bang {
        return Err(Error::Shell(PLAIN.into()));
    }
    for cmd in &pipeline.seq {
        match cmd {
            Command::Simple(simple) => out.push(extract_simple(simple, opts, os)?),
            Command::Compound(compound, _) => return Err(compound_error(compound)),
            Command::Function(_) => {
                return Err(Error::Shell(
                    "a shell function definition is not allowed".into(),
                ));
            }
        }
    }
    Ok(())
}

fn compound_error(compound: &CompoundCommand) -> Error {
    let msg = match compound {
        CompoundCommand::Subshell(_) => "a (...) subshell is not allowed",
        CompoundCommand::WhileClause(_)
        | CompoundCommand::UntilClause(_)
        | CompoundCommand::ForClause(_)
        | CompoundCommand::ArithmeticForClause(_) => "a while/for/until loop is not allowed",
        CompoundCommand::IfClause(_) | CompoundCommand::CaseClause(_) => {
            "an if/case conditional is not allowed"
        }
        CompoundCommand::BraceGroup(_)
        | CompoundCommand::Arithmetic(_)
        | CompoundCommand::Coprocess(_)
        | CompoundCommand::ExtendedTest(_) => "compound shell blocks are not allowed",
    };
    Error::Shell(msg.into())
}

fn extract_simple(
    cmd: &ast::SimpleCommand,
    opts: &ParserOptions,
    os: System,
) -> Result<SimpleCommand, Error> {
    let mut words = Vec::new();
    let mut redirects = Vec::new();
    if let Some(prefix) = &cmd.prefix {
        for item in &prefix.0 {
            extract_item(item, true, opts, os, &mut words, &mut redirects)?;
        }
    }
    let Some(first_word) = &cmd.word_or_name else {
        return Err("the command is empty".into());
    };
    let parsed_first = build_word(first_word.value.as_str(), opts, os)?;
    if parsed_first.text.starts_with('#') {
        return Err(Error::Shell(PLAIN.into()));
    }
    words.push(parsed_first);
    if let Some(suffix) = &cmd.suffix {
        for item in &suffix.0 {
            extract_item(item, false, opts, os, &mut words, &mut redirects)?;
        }
    }
    Ok(SimpleCommand { words, redirects })
}

fn extract_item(
    item: &CommandPrefixOrSuffixItem,
    is_prefix: bool,
    opts: &ParserOptions,
    os: System,
    words: &mut Vec<ShellWord>,
    redirects: &mut Vec<Redirect>,
) -> Result<(), Error> {
    match item {
        CommandPrefixOrSuffixItem::Word(w) => {
            words.push(build_word(w.value.as_str(), opts, os)?);
            Ok(())
        }
        CommandPrefixOrSuffixItem::AssignmentWord(_, w) => {
            if is_prefix {
                Err(Error::Shell(
                    "a VAR=value assignment is not allowed; pass values as arguments".into(),
                ))
            } else {
                words.push(build_word(w.value.as_str(), opts, os)?);
                Ok(())
            }
        }
        CommandPrefixOrSuffixItem::IoRedirect(r) => {
            redirects.push(extract_redirect(r, opts, os)?);
            Ok(())
        }
        CommandPrefixOrSuffixItem::ProcessSubstitution(..) => Err(Error::Shell(
            "a <(...) or >(...) process substitution is not allowed".into(),
        )),
    }
}

fn extract_redirect(
    redirect: &IoRedirect,
    opts: &ParserOptions,
    os: System,
) -> Result<Redirect, Error> {
    match redirect {
        IoRedirect::File(fd, kind, target) => extract_file_redirect(*fd, kind, target, opts, os),
        IoRedirect::OutputAndError(target, _) => {
            Ok(Redirect::Write(literal_target(target, opts, os)?))
        }
        IoRedirect::HereDocument(fd, doc) => {
            if !matches!(fd, None | Some(0)) {
                return Err(Error::Shell(PLAIN.into()));
            }
            if doc.requires_expansion {
                Err(Error::Shell(
                    "an unquoted <<EOF heredoc expands variables: use a single-quoted <<'EOF' end word".into(),
                ))
            } else {
                Ok(Redirect::HeredocQuoted)
            }
        }
        IoRedirect::HereString(..) => Err(Error::Shell(PLAIN.into())),
    }
}

fn extract_file_redirect(
    fd: Option<i32>,
    kind: &IoFileRedirectKind,
    target: &IoFileRedirectTarget,
    opts: &ParserOptions,
    os: System,
) -> Result<Redirect, Error> {
    if matches!(target, IoFileRedirectTarget::ProcessSubstitution(..)) {
        return Err(Error::Shell(
            "a <(...) or >(...) process substitution is not allowed".into(),
        ));
    }
    match kind {
        IoFileRedirectKind::Read if matches!(fd, None | Some(0)) => match target {
            IoFileRedirectTarget::Filename(w) => Ok(Redirect::Read(literal_target(w, opts, os)?)),
            _ => Err(Error::Shell(PLAIN.into())),
        },
        IoFileRedirectKind::Write | IoFileRedirectKind::Append | IoFileRedirectKind::Clobber
            if matches!(fd, None | Some(1 | 2)) =>
        {
            match target {
                IoFileRedirectTarget::Filename(w) => {
                    Ok(Redirect::Write(literal_target(w, opts, os)?))
                }
                _ => Err(Error::Shell(PLAIN.into())),
            }
        }
        IoFileRedirectKind::DuplicateOutput if matches!(fd, None | Some(1 | 2)) => match target {
            IoFileRedirectTarget::Fd(1 | 2) => Ok(Redirect::DupStderrToStdout),
            IoFileRedirectTarget::Duplicate(w) => {
                let s = literal_target(w, opts, os)?;
                if s == "1" || s == "2" {
                    Ok(Redirect::DupStderrToStdout)
                } else {
                    Err(Error::Shell(PLAIN.into()))
                }
            }
            _ => Err(Error::Shell(PLAIN.into())),
        },
        _ => Err(Error::Shell(PLAIN.into())),
    }
}

pub(crate) fn has_traversal_glob(path: &str) -> bool {
    path.split(['/', '\\']).any(is_traversal_glob_segment)
}

pub(crate) fn has_parent_or_glob_traversal(path: &str) -> bool {
    path.split(['/', '\\'])
        .any(|part| part == ".." || is_traversal_glob_segment(part))
}

fn is_traversal_glob_segment(part: &str) -> bool {
    if !part.contains(['*', '?', '[']) {
        return false;
    }
    if !(part.starts_with('.') || part.ends_with('.') || part.contains('[')) {
        return false;
    }
    glob_segment_matches(part, ".") || glob_segment_matches(part, "..")
}

fn glob_segment_matches(pattern: &str, target: &str) -> bool {
    glob_bytes_match(pattern.as_bytes(), target.as_bytes())
}

fn glob_bytes_match(pat: &[u8], target: &[u8]) -> bool {
    match pat {
        [] => target.is_empty(),
        [b'*', rest @ ..] => {
            glob_bytes_match(rest, target)
                || (!target.is_empty() && glob_bytes_match(pat, &target[1..]))
        }
        [b'?', rest @ ..] => !target.is_empty() && glob_bytes_match(rest, &target[1..]),
        [b'[', rest @ ..] => {
            let Some((&ch, tail)) = target.split_first() else {
                return false;
            };
            match bracket_matches(rest, ch) {
                Some((matched, after)) => matched && glob_bytes_match(after, tail),
                None => ch == b'[' && glob_bytes_match(rest, tail),
            }
        }
        [b, rest @ ..] => {
            matches!(target.split_first(), Some((ch, tail)) if ch == b && glob_bytes_match(rest, tail))
        }
    }
}

fn bracket_matches(bytes: &[u8], ch: u8) -> Option<(bool, &[u8])> {
    let (negated, mut i) = match bytes.first() {
        Some(b'!' | b'^') => (true, 1),
        _ => (false, 0),
    };
    let start = i;
    let mut hit = false;
    while i < bytes.len() {
        if bytes[i] == b']' && i > start {
            let matched = if negated { !hit } else { hit };
            return Some((matched, &bytes[i + 1..]));
        }
        if bytes[i] == b'[' && bytes.get(i + 1) == Some(&b':') {
            if let Some(rel) = find_posix_class_end(&bytes[i + 2..]) {
                let class = &bytes[i + 2..i + 2 + rel];
                if posix_class_matches_dot(class, ch) {
                    hit = true;
                }
                i += 2 + rel + 2;
                continue;
            }
        }
        if i + 2 < bytes.len() && bytes[i + 1] == b'-' && bytes[i + 2] != b']' {
            if (bytes[i]..=bytes[i + 2]).contains(&ch) {
                hit = true;
            }
            i += 3;
        } else {
            if bytes[i] == ch {
                hit = true;
            }
            i += 1;
        }
    }
    None
}

fn find_posix_class_end(bytes: &[u8]) -> Option<usize> {
    bytes.windows(2).position(|pair| pair == b":]")
}

fn posix_class_matches_dot(class: &[u8], ch: u8) -> bool {
    if ch != b'.' {
        return true;
    }
    !matches!(
        class,
        b"alnum"
            | b"alpha"
            | b"blank"
            | b"cntrl"
            | b"digit"
            | b"lower"
            | b"space"
            | b"upper"
            | b"xdigit"
            | b"word"
    )
}

pub(crate) fn glob_dir(prefix: &str) -> Option<&str> {
    let tail = match prefix.rfind(['/', '\\']) {
        Some(pos) => &prefix[pos + 1..],
        None => prefix,
    };
    if tail == "." || tail == ".." {
        return None;
    }
    if let Some(pos) = prefix.rfind(['/', '\\']) {
        if pos == 0 {
            Some(&prefix[..1])
        } else {
            Some(&prefix[..=pos])
        }
    } else if prefix.contains(':') {
        None
    } else {
        Some(".")
    }
}

fn literal_target(word: &ast::Word, opts: &ParserOptions, os: System) -> Result<String, Error> {
    let parsed = build_word(word.value.as_str(), opts, os)?;
    if parsed.glob_prefix.is_some() {
        return Err(Error::Shell("redirect target cannot use wildcards".into()));
    }
    Ok(parsed.text)
}

fn build_word(raw: &str, opts: &ParserOptions, os: System) -> Result<ShellWord, Error> {
    let pieces = word::parse(raw, opts).map_err(|_| Error::Shell(PLAIN.into()))?;
    if pieces.first().is_some_and(
        |p| matches!(&p.piece, WordPiece::Text(t) if t.len() > 1 && t.starts_with('=')),
    ) {
        return Err(Error::Shell(
            "a leading =word path expansion is not allowed".into(),
        ));
    }
    let mut text = String::new();
    let mut glob_at: Option<usize> = None;
    let single_piece = pieces.len() == 1;
    for (idx, piece) in pieces.into_iter().enumerate() {
        check_tilde_piece(&piece.piece, idx == 0, single_piece)?;
        append_piece(piece.piece, os, &mut text, &mut glob_at)?;
    }
    let glob_prefix = glob_at.map(|pos| text[..pos].to_string());
    if glob_prefix.is_some() && has_traversal_glob(&text) {
        return Err(Error::Shell(
            "a wildcard path segment starting with `.` or matching `.` or `..` is not allowed"
                .into(),
        ));
    }
    Ok(ShellWord { text, glob_prefix })
}

fn check_tilde_piece(piece: &WordPiece, is_first: bool, single_piece: bool) -> Result<(), Error> {
    let WordPiece::Text(text) = piece else {
        return Ok(());
    };
    let bad = "only ~ and ~/... tilde paths are allowed; write the full path";
    if is_first
        && text.starts_with('~')
        && !(single_piece && text == "~")
        && !text.starts_with("~/")
    {
        return Err(Error::Shell(bad.into()));
    }
    for pat in ["=~", ":~"] {
        for (at, _) in text.match_indices(pat) {
            if !text[at + 2..].starts_with('/') {
                return Err(Error::Shell(bad.into()));
            }
        }
    }
    Ok(())
}

fn has_brace_expansion(text: &str) -> bool {
    let stripped = text.replace("{}", "");
    stripped.contains(['{', '}'])
}

fn append_piece(
    piece: WordPiece,
    os: System,
    out: &mut String,
    glob_at: &mut Option<usize>,
) -> Result<(), Error> {
    match piece {
        WordPiece::Text(text) => {
            if has_brace_expansion(&text) {
                return Err(Error::Shell(
                    "a {a,b} brace expansion is not allowed".into(),
                ));
            }
            if glob_at.is_none() {
                if let Some(pos) = text.find(['*', '?', '[']) {
                    *glob_at = Some(out.len() + pos);
                }
            }
            out.push_str(&text);
            Ok(())
        }
        WordPiece::SingleQuotedText(text) => {
            out.push_str(&text);
            Ok(())
        }
        WordPiece::EscapeSequence(esc) => {
            if os == System::Windows {
                return Err(Error::Shell(WINDOWS_BACKSLASH_HINT.into()));
            }
            if esc != "\\\n" {
                out.push_str(esc.strip_prefix('\\').unwrap_or(&esc));
            }
            Ok(())
        }
        WordPiece::DoubleQuotedSequence(parts) => {
            for part in parts {
                append_double_piece(part.piece, os, out)?;
            }
            Ok(())
        }
        WordPiece::ParameterExpansion(_) | WordPiece::ArithmeticExpression(_) => {
            Err(Error::Shell(
                "a $ parameter expansion is not allowed: write the literal value or use single quotes".into(),
            ))
        }
        WordPiece::CommandSubstitution(_) => Err(Error::Shell(
            "a $(...) command substitution is not allowed; run the first command and write its value".into(),
        )),
        WordPiece::BackquotedCommandSubstitution(_) => Err(Error::Shell(
            "a `...` backtick command substitution is not allowed; run the first command and write its value".into(),
        )),
        WordPiece::AnsiCQuotedText(_)
        | WordPiece::GettextDoubleQuotedSequence(_)
        | WordPiece::TildeExpansion(_) => Err(Error::Shell(PLAIN.into())),
    }
}

fn append_double_piece(piece: WordPiece, os: System, out: &mut String) -> Result<(), Error> {
    match piece {
        WordPiece::Text(text) => {
            out.push_str(&text);
            Ok(())
        }
        WordPiece::EscapeSequence(esc) => {
            let escaped = esc.strip_prefix('\\').unwrap_or(&esc);
            if matches!(escaped, "$" | "`" | "\"" | "\\" | "\n") {
                if os == System::Windows {
                    return Err(Error::Shell(WINDOWS_BACKSLASH_HINT.into()));
                }
                if escaped != "\n" {
                    out.push_str(escaped);
                }
            } else {
                out.push_str(&esc);
            }
            Ok(())
        }
        WordPiece::ParameterExpansion(_)
        | WordPiece::CommandSubstitution(_)
        | WordPiece::BackquotedCommandSubstitution(_)
        | WordPiece::ArithmeticExpression(_)
        | WordPiece::SingleQuotedText(_)
        | WordPiece::AnsiCQuotedText(_)
        | WordPiece::DoubleQuotedSequence(_)
        | WordPiece::GettextDoubleQuotedSequence(_)
        | WordPiece::TildeExpansion(_) => Err(Error::Expands),
    }
}

#[cfg(test)]
#[path = "tests/shell.rs"]
mod tests;
