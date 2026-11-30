use crate::Error;

pub const PLAIN: &str =
    "one plain command per call: no pipe, &&, ;, redirect or $(…); run each on its own";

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
        let mut words = Vec::new();
        let mut word = String::new();
        let mut started = false;
        let mut expandable = Vec::new();
        let mut globbed = false;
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
                        if std::mem::take(&mut globbed) {
                            expandable.push(word.clone());
                        }
                        words.push(std::mem::take(&mut word));
                        started = false;
                    }
                }
                c => {
                    started = true;
                    globbed |= matches!(c, '*' | '?' | '[');
                    word.push(c);
                }
            }
        }
        if started {
            if globbed {
                expandable.push(word.clone());
            }
            words.push(word);
        }
        match words.first() {
            None => Err("the command is empty".into()),
            Some(first) if first.starts_with('#') || first.contains('=') => {
                Err(Error::Shell(PLAIN.into()))
            }
            Some(_) => Ok(Words {
                all: words,
                expandable,
            }),
        }
    }
}

fn expansion_starts(next: Option<char>) -> bool {
    next.is_some_and(|c| c.is_alphanumeric() || "_{(@*#?-$!".contains(c))
}
