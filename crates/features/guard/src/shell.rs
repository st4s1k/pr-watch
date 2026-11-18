//! A Bash command read for the guard: one plain command per call. Quotes and escapes as Bash has them; anything that
//! makes a second command, a redirect or an expansion is refused, so what is read is what runs.

use crate::Error;

pub const PLAIN: &str =
    "one plain command per call: no pipe, &&, ;, redirect or $(…); run each on its own";

/// The words of one plain command.
pub(crate) struct Words(Vec<String>);

impl std::ops::Deref for Words {
    type Target = [String];

    fn deref(&self) -> &[String] {
        &self.0
    }
}

impl Words {
    /// The words of the one plain command in `text`.
    pub(crate) fn split(text: &str) -> Result<Words, Error> {
        let mut words = Vec::new();
        let mut word = String::new();
        let mut started = false;
        let mut chars = text.chars();
        while let Some(c) = chars.next() {
            match c {
                '\'' => {
                    started = true;
                    loop {
                        match chars.next() {
                            Some('\'') => break,
                            Some(inner) => word.push(inner),
                            None => return Err(Error::Shell("a quote is not closed".into())),
                        }
                    }
                }
                '"' => {
                    started = true;
                    loop {
                        match chars.next() {
                            Some('"') => break,
                            Some('\\') => word.extend(chars.next()),
                            Some('`') => return Err(Error::Expands),
                            Some('$') if expansion_starts(chars.clone().next()) => {
                                return Err(Error::Expands)
                            }
                            Some(inner) => word.push(inner),
                            None => return Err(Error::Shell("a quote is not closed".into())),
                        }
                    }
                }
                '\\' => {
                    started = true;
                    word.extend(chars.next());
                }
                '|' | '&' | ';' | '<' | '>' | '(' | ')' | '`' | '$' | '\n' | '{' | '}' => {
                    return Err(Error::Shell(PLAIN.into()))
                }
                c if c.is_whitespace() => {
                    if started {
                        words.push(std::mem::take(&mut word));
                        started = false;
                    }
                }
                c => {
                    started = true;
                    word.push(c);
                }
            }
        }
        if started {
            words.push(word);
        }
        match words.first() {
            None => Err("the command is empty".into()),
            Some(first) if first.starts_with('#') || first.contains('=') => {
                Err(Error::Shell(PLAIN.into()))
            }
            Some(_) => Ok(Words(words)),
        }
    }
}

/// True when a `$` followed by `next` (inside double quotes) starts an expansion: a name, `{`, `(` or a special
/// parameter. Any other `$` stays a plain character, as in Bash.
fn expansion_starts(next: Option<char>) -> bool {
    next.is_some_and(|c| c.is_alphanumeric() || "_{(@*#?-$!".contains(c))
}
