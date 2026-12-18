use brush_parser::ast::{Command, CommandPrefixOrSuffixItem, SeparatorOperator};
use brush_parser::word::{self, WordPiece};
use brush_parser::{ParseError, ParserOptions, Token, TokenizerError};

use crate::Error;

pub const PLAIN: &str =
    "one plain command per call: no pipe, &&, ;, redirect or $(…); run each on its own";

const WINDOWS_BACKSLASH_HINT: &str =
    "backslash in command on Windows changes between bash and PowerShell: use / or single quotes";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum System {
    Unix,
    Windows,
}

impl System {
    pub(crate) const fn current() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else {
            Self::Unix
        }
    }
}

#[derive(Debug)]
pub(crate) struct Words {
    all: Vec<String>,
    expandable: Vec<String>,
}

impl std::ops::Deref for Words {
    type Target = [String];

    fn deref(&self) -> &[String] {
        &self.all
    }
}

impl Words {
    pub(crate) fn expandable(&self) -> &[String] {
        &self.expandable
    }

    pub(crate) fn split(text: &str) -> Result<Words, Error> {
        Self::split_for(text, System::current())
    }

    pub(crate) fn split_for(text: &str, os: System) -> Result<Words, Error> {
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
    let Some(last) = tokens.last() else {
        return if text.trim().is_empty() {
            Err("the command is empty".into())
        } else {
            Err(Error::Shell(PLAIN.into()))
        };
    };
    if tokens
        .iter()
        .any(|token| matches!(token, Token::Operator(..)))
    {
        return Err(Error::Shell(PLAIN.into()));
    }
    let tail_start = last.location().end.byte_offset;
    if text
        .get(tail_start..)
        .is_some_and(|tail| tail.contains(['\n', '#']))
    {
        return Err(Error::Shell(PLAIN.into()));
    }
    Ok(())
}

fn extract_program(
    program: &brush_parser::ast::Program,
    opts: &ParserOptions,
    os: System,
) -> Result<Words, Error> {
    let [complete] = program.complete_commands.as_slice() else {
        return Err("the command is empty".into());
    };
    let [item] = complete.0.as_slice() else {
        return Err(Error::Shell(PLAIN.into()));
    };
    if !matches!(item.1, SeparatorOperator::Sequence) || !item.0.additional.is_empty() {
        return Err(Error::Shell(PLAIN.into()));
    }
    let pipeline = &item.0.first;
    if pipeline.timed.is_some() || pipeline.bang {
        return Err(Error::Shell(PLAIN.into()));
    }
    let [Command::Simple(cmd)] = pipeline.seq.as_slice() else {
        return Err(Error::Shell(PLAIN.into()));
    };
    if cmd.prefix.is_some() {
        return Err(Error::Shell(PLAIN.into()));
    }
    let Some(first_word) = &cmd.word_or_name else {
        return Err("the command is empty".into());
    };

    let mut raw_words = vec![first_word.value.as_str()];
    if let Some(suffix) = &cmd.suffix {
        for item in &suffix.0 {
            match item {
                CommandPrefixOrSuffixItem::Word(word)
                | CommandPrefixOrSuffixItem::AssignmentWord(_, word) => {
                    raw_words.push(word.value.as_str());
                }
                CommandPrefixOrSuffixItem::IoRedirect(_)
                | CommandPrefixOrSuffixItem::ProcessSubstitution(..) => {
                    return Err(Error::Shell(PLAIN.into()));
                }
            }
        }
    }

    build_words(&raw_words, opts, os)
}

fn build_words(raw_words: &[&str], opts: &ParserOptions, os: System) -> Result<Words, Error> {
    let mut all = Vec::with_capacity(raw_words.len());
    let mut expandable = Vec::new();
    for raw in raw_words {
        let mut word = String::new();
        let mut globbed = false;
        let pieces = word::parse(raw, opts).map_err(|_| Error::Shell(PLAIN.into()))?;
        let single_piece = pieces.len() == 1;
        for (idx, piece) in pieces.into_iter().enumerate() {
            check_tilde_piece(&piece.piece, idx == 0, single_piece)?;
            append_piece(piece.piece, os, &mut word, &mut globbed)?;
        }
        if globbed {
            expandable.push(word.clone());
        }
        all.push(word);
    }
    match all.first() {
        None => Err("the command is empty".into()),
        Some(first) if first.starts_with('#') || first.contains('=') => {
            Err(Error::Shell(PLAIN.into()))
        }
        Some(_) => Ok(Words { all, expandable }),
    }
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

fn append_piece(
    piece: WordPiece,
    os: System,
    out: &mut String,
    globbed: &mut bool,
) -> Result<(), Error> {
    match piece {
        WordPiece::Text(text) => {
            if text.contains(['{', '}']) {
                return Err(Error::Shell(PLAIN.into()));
            }
            if text.contains(['*', '?', '[']) {
                *globbed = true;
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
        WordPiece::AnsiCQuotedText(_)
        | WordPiece::GettextDoubleQuotedSequence(_)
        | WordPiece::TildeExpansion(_)
        | WordPiece::ParameterExpansion(_)
        | WordPiece::CommandSubstitution(_)
        | WordPiece::BackquotedCommandSubstitution(_)
        | WordPiece::ArithmeticExpression(_) => Err(Error::Shell(PLAIN.into())),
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
