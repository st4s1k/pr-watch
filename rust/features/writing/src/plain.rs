//! A block of prose as the reader reads it: a name in backticks and a quote are one word each, a link is its words, a
//! URL is nothing, and "e.g." does not end a sentence. Each rule scans for its own pattern, left to right.

/// A name in backticks or a quote stands in the text as `q<n>q` (one word); `shown` says what each stands for.
#[derive(Default)]
pub struct Shown(Vec<String>);

impl Shown {
    fn stand_in(&mut self, original: &str) -> String {
        let word = format!("q{}q", self.0.len());
        let original = original.replace('\n', " ");
        let full = self.expand(&original);
        self.0.push(full);
        word
    }

    /// The text with every stand-in word it holds replaced by what it stands for.
    fn expand(&self, text: &str) -> String {
        let chars: Vec<char> = text.chars().collect();
        let mut out = String::new();
        let mut at = 0;
        while at < chars.len() {
            if let Some((end, index)) = stand_in_at(&chars, at) {
                if let Some(full) = self.0.get(index) {
                    out.push_str(full);
                    at = end;
                    continue;
                }
            }
            out.push(chars[at]);
            at += 1;
        }
        out
    }

    /// What the word stands for, or the word itself.
    pub fn of<'a>(&'a self, word: &'a str) -> &'a str {
        let chars: Vec<char> = word.chars().collect();
        match stand_in_at(&chars, 0) {
            Some((end, index)) if end == chars.len() => self.0.get(index).map_or(word, |s| s),
            _ => word,
        }
    }
}

/// `q<digits>q` at `at`: where it ends and its number.
fn stand_in_at(chars: &[char], at: usize) -> Option<(usize, usize)> {
    if chars.get(at) != Some(&'q') {
        return None;
    }
    let digits: String = chars[at + 1..]
        .iter()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    let end = at + 1 + digits.len();
    (!digits.is_empty() && chars.get(end) == Some(&'q')).then(|| (end + 1, digits.parse().unwrap()))
}

/// One find: the chars it covers and what takes their place.
type Find = Option<(usize, String)>;

/// Replace each find in `chars`; the line breaks of what was cut stay, so the lines after keep their numbers.
fn replace_all(chars: &[char], mut find: impl FnMut(&[char], usize) -> Find) -> Vec<char> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        match find(chars, at) {
            Some((end, new)) if end > at => {
                let cut = chars[at..end].iter().filter(|c| **c == '\n').count();
                let kept = new.chars().filter(|c| *c == '\n').count();
                out.extend(new.chars());
                out.extend(std::iter::repeat_n('\n', cut.saturating_sub(kept)));
                at = end;
            }
            _ => {
                out.push(chars[at]);
                at += 1;
            }
        }
    }
    out
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// A name in backticks: a run of backticks, then anything but a backtick, then a run of backticks. A run of two or
/// more with nothing after it is a name of its own.
fn code(chars: &[char], at: usize) -> Option<usize> {
    if chars[at] != '`' {
        return None;
    }
    let run = |from: usize| chars[from..].iter().take_while(|c| **c == '`').count();
    let opening = at + run(at);
    let closing = opening + chars[opening..].iter().take_while(|c| **c != '`').count();
    if closing < chars.len() {
        Some(closing + run(closing))
    } else {
        (opening - at >= 2).then_some(opening)
    }
}

/// `[words](target)` or `![words](target)`: where it ends and the words.
fn link(chars: &[char], at: usize) -> Find {
    let open = match (chars[at], chars.get(at + 1)) {
        ('!', Some('[')) => at + 1,
        ('[', _) => at,
        _ => return None,
    };
    let close = open + 1 + chars[open + 1..].iter().take_while(|c| **c != ']').count();
    if chars.get(close) != Some(&']') || chars.get(close + 1) != Some(&'(') {
        return None;
    }
    let end = close + 2 + chars[close + 2..].iter().take_while(|c| **c != ')').count();
    (chars.get(end) == Some(&')')).then(|| (end + 1, chars[open + 1..close].iter().collect()))
}

/// A web address: after `://` everything up to a space or a bracket, less the punctuation it ends on.
fn url(chars: &[char], at: usize) -> Option<usize> {
    let starts = |text: &str| {
        chars[at..]
            .iter()
            .zip(text.chars())
            .filter(|(a, b)| *a == b)
            .count()
            == text.len()
    };
    let head = if starts("https://") {
        8
    } else if starts("http://") {
        7
    } else {
        return None;
    };
    let stop = |c: &char| c.is_whitespace() || "<>()[]".contains(*c);
    let run = chars[at + head..].iter().take_while(|c| !stop(c)).count();
    let mut end = at + head + run;
    while end > at + head && ".,;:!?'\"".contains(chars[end - 1]) {
        end -= 1;
    }
    (end > at + head).then_some(end)
}

/// A quote: between two straight or two curly double quotes.
fn quote(chars: &[char], at: usize) -> Option<usize> {
    let close = match chars[at] {
        '"' => '"',
        '“' => '”',
        _ => return None,
    };
    let inside = chars[at + 1..].iter().take_while(|c| **c != close).count();
    (at + 1 + inside < chars.len()).then_some(at + 2 + inside)
}

/// "e.g.", "i.e.", "vs." and "cf." at a word's start, and "etc." before a comma or a lowercase word: without dots.
fn abbreviation(chars: &[char], at: usize) -> Find {
    if at > 0 && is_word(chars[at - 1]) {
        return None;
    }
    let text: String = chars[at..chars.len().min(at + 4)].iter().collect();
    let length = if ["e.g.", "E.g.", "i.e.", "I.e."]
        .iter()
        .any(|one| text.starts_with(one))
    {
        4
    } else if text.starts_with("vs.") || text.starts_with("cf.") {
        3
    } else if text.starts_with("etc.") {
        let after = &chars[at + 4..];
        let blanks = after.iter().take_while(|c| c.is_whitespace()).count();
        let lowercase = after
            .get(blanks)
            .is_some_and(|c| c.is_ascii_lowercase() || *c == '(');
        if after.first() == Some(&',') || blanks > 0 && lowercase {
            4
        } else {
            return None;
        }
    } else {
        return None;
    };
    Some((
        at + length,
        chars[at..at + length]
            .iter()
            .filter(|c| **c != '.')
            .collect(),
    ))
}

/// The block as the reader reads it, and what its stand-in words stand for.
pub fn plain(block: &str) -> (Vec<char>, Shown) {
    let mut shown = Shown::default();
    let chars: Vec<char> = block.chars().collect();
    let chars = replace_all(&chars, |c, at| {
        code(c, at).map(|end| (end, shown.stand_in(&c[at..end].iter().collect::<String>())))
    });
    let chars = replace_all(&chars, link);
    let chars = replace_all(&chars, |c, at| url(c, at).map(|end| (end, String::new())));
    let chars = replace_all(&chars, |c, at| {
        quote(c, at).map(|end| {
            let original: String = c[at..end].iter().collect();
            let ends = c[at..end - 1]
                .last()
                .is_some_and(|last| ".!?".contains(*last));
            (end, shown.stand_in(&original) + if ends { "." } else { "" })
        })
    });
    (replace_all(&chars, abbreviation), shown)
}

/// The block with only its names in backticks cut out (a quote stays, curly marks and all).
pub fn without_code(block: &str) -> Vec<char> {
    let chars: Vec<char> = block.chars().collect();
    replace_all(&chars, |c, at| code(c, at).map(|end| (end, String::new())))
}
