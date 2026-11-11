//! A Bash command read for the guard: one plain command per call. Quotes and escapes as Bash has them; anything that
//! makes a second command, a redirect or an expansion is refused, so what is read is what runs.

/// Inside double quotes Bash expands `$` and a backtick, so the text would not be what is read.
pub(crate) const EXPANDS: &str =
    "a $ or backtick inside double quotes is expanded by the shell: use single quotes";

pub const PLAIN: &str =
    "one plain command per call: no pipe, &&, ;, redirect or $(…); run each on its own";

/// The words of the one plain command in `text`.
pub fn words(text: &str) -> Result<Vec<String>, String> {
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
                        None => return Err("a quote is not closed".into()),
                    }
                }
            }
            '"' => {
                started = true;
                loop {
                    match chars.next() {
                        Some('"') => break,
                        Some('\\') => word.extend(chars.next()),
                        Some('$' | '`') => return Err(EXPANDS.into()),
                        Some(inner) => word.push(inner),
                        None => return Err("a quote is not closed".into()),
                    }
                }
            }
            '\\' => {
                started = true;
                word.extend(chars.next());
            }
            '|' | '&' | ';' | '<' | '>' | '(' | ')' | '`' | '$' | '\n' | '{' | '}' => {
                return Err(PLAIN.into())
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
        Some(first) if first.starts_with('#') || first.contains('=') => Err(PLAIN.into()),
        Some(_) => Ok(words),
    }
}
