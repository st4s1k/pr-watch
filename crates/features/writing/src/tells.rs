//! The AI tells of writing-std's unslop rules that a program can find. Each is one line with the rule's id. Names in
//! backticks, quotes and URLs are skipped (a rule's own examples are quoted), and so are code blocks and block quotes.
use crate::blocks::blocks;
use crate::plain::{plain, without_code};

/// One tell: the line, the rule's id, and what was found.
pub struct Tell {
    pub line: usize,
    pub id: u32,
    pub what: String,
}

/// Phrases and words, by rule: (id, what the rule calls it, the lowercase phrases). A phrase matches whole words.
const PHRASES: &[(u32, &str, &[&str])] = &[
    (
        7,
        "AI vocabulary",
        &[
            "additionally",
            "crucial",
            "delve",
            "delves",
            "delved",
            "delving",
            "enduring",
            "enhance",
            "enhances",
            "enhanced",
            "enhancing",
            "fostering",
            "garner",
            "garners",
            "garnered",
            "interplay",
            "intricate",
            "pivotal",
            "showcase",
            "showcases",
            "showcased",
            "showcasing",
            "tapestry",
            "testament",
            "underscore",
            "underscores",
            "underscored",
            "underscoring",
            "vibrant",
        ],
    ),
    (
        8,
        "fancy way to say is or has",
        &[
            "serves as",
            "serve as",
            "served as",
            "stands as",
            "stand as",
            "boasts",
            "boast",
            "boasted",
            "boasting",
        ],
    ),
    (
        20,
        "chatbot phrase",
        &[
            "i hope this helps",
            "let me know if",
            "of course!",
            "certainly!",
            "happy to help",
            "smoking gun",
        ],
    ),
    (
        22,
        "flattery",
        &[
            "great question",
            "excellent question",
            "you're absolutely right",
            "you are absolutely right",
        ],
    ),
    (
        23,
        "filler phrase",
        &[
            "in order to",
            "due to the fact that",
            "it is important to note",
            "it's important to note",
        ],
    ),
    (
        26,
        "abstract metaphor noun",
        &[
            "substrate",
            "wedge",
            "nexus",
            "locus",
            "vantage",
            "bedrock",
            "modality",
            "paradigm",
            "gold-plating",
            "north star",
            "flywheel",
            "endgame",
            "evacuate",
        ],
    ),
    (
        31,
        "fancy word for a plain one",
        &[
            "utilize",
            "utilizes",
            "utilized",
            "utilizing",
            "utilise",
            "utilises",
            "utilised",
            "utilising",
            "leverage",
            "leverages",
            "leveraged",
            "leveraging",
            "facilitate",
            "facilitates",
            "facilitated",
            "facilitating",
            "numerous",
            "in the event that",
        ],
    ),
];

/// Words that are a name wherever they stand, besides acronyms and words with a capital inside.
const NAMES: &[&str] = &[
    "Claude",
    "Jira",
    "Rust",
    "Markdown",
    "Mac",
    "English",
    "Watch",
    "Flesch",
    "Kincaid",
    "Google",
    "Atlassian",
];

/// Small words a title capitalises and a name does not.
const MINOR: &[&str] = &[
    "the", "a", "an", "and", "or", "of", "in", "on", "to", "for", "with", "by", "at", "from",
];

/// Words before a colon that make what follows an example or a list.
const EXAMPLE_LEAD: &[&str] = &["example", "examples", "following", "follows", "instance"];

fn is_arrow(c: char) -> bool {
    matches!(c, '\u{2190}'..='\u{21FF}' | '\u{27F5}'..='\u{27FF}' | '\u{2794}'..='\u{27BF}')
}

fn is_tick(c: char) -> bool {
    "\u{2705}\u{274C}\u{26D4}\u{2714}\u{2718}\u{2713}\u{2717}\u{2611}\u{2612}".contains(c)
}

fn is_emoji(c: char) -> bool {
    matches!(c, '\u{1F000}'..='\u{1FAFF}' | '\u{2600}'..='\u{27BF}' | '\u{2B50}' | '\u{2B55}')
        && !is_arrow(c)
        && !is_tick(c)
}

fn is_stand_in(word: &str) -> bool {
    let inner = word.trim_matches(|c: char| !c.is_alphanumeric());
    inner.len() > 2
        && inner.starts_with('q')
        && inner.ends_with('q')
        && inner[1..inner.len() - 1]
            .chars()
            .all(|c| c.is_ascii_digit())
}

/// The block's chars, lowercase one for one, with the curly apostrophe made straight.
fn lowered(chars: &[char]) -> Vec<char> {
    chars
        .iter()
        .map(|c| match c {
            '\u{2019}' => '\'',
            c => c.to_lowercase().next().unwrap_or(*c),
        })
        .collect()
}

/// Where `phrase` stands in `text`, as whole words.
fn find_all(text: &[char], phrase: &str) -> Vec<usize> {
    let want: Vec<char> = phrase.chars().collect();
    let (first, last) = (
        want[0].is_alphanumeric(),
        want[want.len() - 1].is_alphanumeric(),
    );
    (0..text.len().saturating_sub(want.len() - 1))
        .filter(|at| text[*at..*at + want.len()] == want[..])
        .filter(|at| !first || *at == 0 || !text[*at - 1].is_alphanumeric())
        .filter(|at| {
            let end = at + want.len();
            !last || end == text.len() || !text[end].is_alphanumeric()
        })
        .collect()
}

/// The line of the char at `at` in a block that starts on `line`.
fn line_at(line: usize, chars: &[char], at: usize) -> usize {
    line + chars[..at].iter().filter(|c| **c == '\n').count()
}

fn shown(chars: &[char], from: usize, to: usize) -> String {
    chars[from..to]
        .iter()
        .collect::<String>()
        .replace('\n', " ")
}

/// Whether the word at `at` is capitalised in the middle of a sentence: a name, not a rule 26 word.
fn is_mid_sentence_name(chars: &[char], at: usize) -> bool {
    chars[at].is_uppercase()
        && chars[..at]
            .iter()
            .rev()
            .find(|c| !c.is_whitespace())
            .is_some_and(|c| !".!?:#>*-".contains(*c))
        && !chars[..at]
            .iter()
            .rev()
            .take_while(|c| c.is_whitespace())
            .any(|c| *c == '\n')
}

/// Rules 7, 8, 20, 22, 23, 26, 31: the phrase tables.
fn phrases(line: usize, chars: &[char], low: &[char], out: &mut Vec<Tell>) {
    for (id, label, list) in PHRASES {
        for phrase in *list {
            let length = phrase.chars().count();
            for at in find_all(low, phrase) {
                if *id == 26 && is_mid_sentence_name(chars, at) {
                    continue;
                }
                let what = format!("{label} \"{}\"", shown(chars, at, at + length));
                out.push(Tell {
                    line: line_at(line, chars, at),
                    id: *id,
                    what,
                });
            }
        }
    }
}

/// Rule 9: "not just" or "not only" and a "but" in the same sentence.
fn not_just(line: usize, chars: &[char], low: &[char], out: &mut Vec<Tell>) {
    for lead in ["not just", "not only"] {
        for at in find_all(low, lead) {
            let rest = &low[at + lead.len()..];
            let sentence = rest.iter().take_while(|c| !".!?".contains(**c)).count();
            if !find_all(&rest[..sentence], "but").is_empty() {
                let what = format!("\"{lead} X, but Y\"");
                out.push(Tell {
                    line: line_at(line, chars, at),
                    id: 9,
                    what,
                });
            }
        }
    }
}

/// Rules 13, 33, 18: long dashes, arrows and tick marks, decorative emojis. One char each.
fn symbols(line: usize, chars: &[char], out: &mut Vec<Tell>) {
    for (at, c) in chars.iter().enumerate() {
        let found = match c {
            '\u{2014}' | '\u{2013}' => Some((13, "long dash")),
            c if is_arrow(*c) || is_tick(*c) => Some((33, "symbol instead of words")),
            c if is_emoji(*c) => Some((18, "decorative emoji")),
            '-' | '=' if chars.get(at + 1) == Some(&'>') => Some((33, "arrow instead of words")),
            _ => None,
        };
        if let Some((id, label)) = found {
            let end = at + if matches!(c, '-' | '=') { 2 } else { 1 };
            out.push(Tell {
                line: line_at(line, chars, at),
                id,
                what: format!("{label} \"{}\"", shown(chars, at, end)),
            });
        }
    }
}

/// Rule 19: a curly quote or apostrophe, in text with only its backtick names cut out.
fn curly(line: usize, block: &str, out: &mut Vec<Tell>) {
    let chars = without_code(block);
    for (at, c) in chars.iter().enumerate() {
        if "\u{2018}\u{2019}\u{201C}\u{201D}".contains(*c) {
            out.push(Tell {
                line: line_at(line, &chars, at),
                id: 19,
                what: format!("curly quote \"{c}\""),
            });
        }
    }
}

/// Whether a lowered word is a verb that makes three or four words before a colon a sentence, not a label.
fn is_sentence_verb(word: &str) -> bool {
    matches!(word, "is" | "are" | "was" | "were" | "has" | "have")
}

/// Whether the words before a colon are a label: one or two words, or three or four with no verb of a sentence.
/// A bracket that closes right before the colon, such as "(2026-11-10)", is not counted.
fn is_label(before: &str) -> bool {
    let before = before.trim_end();
    let named = match before.rfind('(') {
        Some(open) if before.ends_with(')') => &before[..open],
        _ => before,
    };
    let words: Vec<String> = named.split_whitespace().map(first_word).collect();
    words.len() <= 2 || (words.len() <= 4 && !words.iter().any(|w| is_sentence_verb(w)))
}

/// Rule 14: a colon in the middle of a sentence. Not before a list (it ends the line), an example (a quote or a name in
/// backticks follows, or "for example" leads), a bold label, or a label of up to four words that starts its line or
/// its sentence, whichever is nearer (`is_label`).
fn colons(line: usize, chars: &[char], out: &mut Vec<Tell>) {
    for (at, c) in chars.iter().enumerate() {
        if *c != ':' || chars.get(at + 1) != Some(&' ') {
            continue;
        }
        if at >= 2 && chars[at - 2..at] == ['*', '*'] {
            continue; // a bold label: "**Label**: text"
        }
        let after = chars[at + 1..].iter().collect::<String>();
        let next = after.split_whitespace().next().unwrap_or("");
        let sentence_start = chars[..at]
            .iter()
            .rposition(|c| ".!?\n".contains(*c))
            .map_or(0, |p| p + 1);
        let before: String = chars[sentence_start..at].iter().collect();
        let lead = before.split_whitespace().last().map(first_word);
        let example = lead.is_some_and(|l| EXAMPLE_LEAD.contains(&l.as_str()));
        if next.is_empty() || is_stand_in(next) || example || is_label(&before) {
            continue;
        }
        out.push(Tell {
            line: line_at(line, chars, at),
            id: 14,
            what: "colon in the middle of a sentence".into(),
        });
    }
}

/// The text between the first `**` pair, when the block opens with a bold label that ends in a colon.
fn bold_label(text: &str) -> Option<(String, &str)> {
    let rest = text.trim_start().strip_prefix("**")?;
    let (label, tail) = rest.split_once("**")?;
    let (label, tail) = match (label.strip_suffix(':'), tail.strip_prefix(':')) {
        (Some(label), _) => (label, tail),
        (None, Some(tail)) => (label, tail),
        _ => return None,
    };
    Some((label.to_string(), tail))
}

fn first_word(text: &str) -> String {
    let word = text.split_whitespace().next().unwrap_or("");
    word.trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase()
}

/// Rule 16: a bold label and a colon, and the line starts with the label's word again.
fn repeated_label(line: usize, chars: &[char], out: &mut Vec<Tell>) {
    let text: String = chars.iter().collect();
    let Some((label, tail)) = bold_label(&text) else {
        return;
    };
    let (a, b) = (first_word(&label), first_word(tail));
    let same = a == b || (a.len() >= 5 && b.len() >= 5 && a[..5] == b[..5]);
    if !a.is_empty() && same {
        out.push(Tell {
            line,
            id: 16,
            what: format!("bold label \"{label}\" repeated by the line"),
        });
    }
}

/// The words of prose that are capitalised in the middle of a sentence: names.
fn mid_sentence_names(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut initial = true;
    for word in text.split_whitespace() {
        let clean = word.trim_matches(|c: char| !c.is_alphanumeric());
        if !initial && clean.chars().next().is_some_and(char::is_uppercase) {
            found.push(clean.to_string());
        }
        initial = word.ends_with(['.', '!', '?', ':']);
    }
    found
}

/// Whether a heading word is a name, an acronym or has a capital or a digit inside.
fn is_name(word: &str, names: &[String]) -> bool {
    word.chars()
        .skip(1)
        .any(|c| c.is_uppercase() || c.is_ascii_digit())
        || NAMES.contains(&word)
        || names.iter().any(|name| name == word)
        || is_stand_in(word)
}

/// Rule 17: a heading in title case, two words after the first capitalised that are no name.
fn title_case(line: usize, heading: &str, names: &[String], out: &mut Vec<Tell>) {
    let words: Vec<&str> = heading.split_whitespace().skip(1).collect();
    let capital = |w: &str| {
        let clean = w.trim_matches(|c: char| !c.is_alphanumeric());
        clean.chars().next().is_some_and(char::is_uppercase) && !is_name(clean, names)
            || MINOR.iter().any(|m| m.eq_ignore_ascii_case(clean))
                && clean.starts_with(char::is_uppercase)
    };
    if words.iter().filter(|w| capital(w)).count() >= 2 {
        out.push(Tell {
            line,
            id: 17,
            what: format!("heading in title case \"{}\"", heading.trim()),
        });
    }
}

/// A pronoun for a person: the line and the word as written.
pub struct Pronoun {
    pub line: usize,
    pub word: String,
}

/// A person's pronouns are never guessed: text names the person or says they.
const PRONOUNS: &[&str] = &[
    "he", "she", "him", "his", "her", "hers", "himself", "herself",
];

/// Every pronoun of the list in the prose (not in quotes, backticks, code or block quotes), by line.
pub fn pronouns(text: &str) -> Vec<Pronoun> {
    let text = text.trim_start_matches('\u{feff}');
    let mut out = Vec::new();
    for (line, block) in &blocks(text) {
        let (chars, _) = plain(block);
        let low = lowered(&chars);
        for word in PRONOUNS {
            let length = word.chars().count();
            out.extend(find_all(&low, word).into_iter().map(|at| Pronoun {
                line: line_at(*line, &chars, at),
                word: shown(&chars, at, at + length),
            }));
        }
    }
    out.sort_by_key(|p| p.line);
    out
}

/// Every tell in the text, by line.
pub fn tells(text: &str) -> Vec<Tell> {
    let text = text.trim_start_matches('\u{feff}');
    let lines: Vec<&str> = text.split('\n').collect();
    let all = blocks(text);
    let is_heading = |line: usize| {
        lines
            .get(line - 1)
            .is_some_and(|l| l.trim_start().starts_with('#'))
    };
    let names: Vec<String> = all
        .iter()
        .filter(|(line, _)| !is_heading(*line))
        .flat_map(|(_, block)| mid_sentence_names(&plain(block).0.iter().collect::<String>()))
        .collect();
    let mut out = Vec::new();
    for (line, block) in &all {
        let (chars, _) = plain(block);
        let low = lowered(&chars);
        phrases(*line, &chars, &low, &mut out);
        not_just(*line, &chars, &low, &mut out);
        symbols(*line, &chars, &mut out);
        curly(*line, block, &mut out);
        if is_heading(*line) {
            title_case(*line, &chars.iter().collect::<String>(), &names, &mut out);
        } else {
            colons(*line, &chars, &mut out);
            repeated_label(*line, &chars, &mut out);
        }
    }
    out.sort_by_key(|t| (t.line, t.id));
    out
}
