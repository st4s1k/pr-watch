use prw_types::outward::Outward;

use crate::blocks::blocks;
use crate::plain::{plain, without_code};

pub struct Tell {
    pub line: usize,
    pub id: u32,
    pub what: String,
}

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

const MINOR: &[&str] = &[
    "the", "a", "an", "and", "or", "of", "in", "on", "to", "for", "with", "by", "at", "from",
];

const EXAMPLE_LEAD: &[&str] = &["example", "examples", "following", "follows", "instance"];

const DOC_DIRS: &[&str] = &[
    "skills-prw",
    "skills",
    "docs",
    "decisions",
    "changelog",
    "references",
    "specs",
];

const DOC_SUBDIRS: &[[&str; 2]] = &[["dev", "memory"], ["dev", "agents"]];

const DOC_FILES: &[&str] = &[
    "skill",
    "skill.md",
    "readme.md",
    "changelog.md",
    "decisions.md",
    "building.md",
    "contributing.md",
    "claude.md",
    "agents.md",
    "accessibility.md",
    "security.md",
    "code_of_conduct.md",
    "team.example.md",
    "thin-skill.example.md",
    "work.md",
    "briefing.md",
];

pub fn is_doc_or_skill(path: &str) -> bool {
    let normalized = path.replace('\\', "/");
    let parts: Vec<&str> = normalized.split('/').filter(|p| !p.is_empty()).collect();
    let Some((name, dirs)) = parts.split_last() else {
        return false;
    };
    if DOC_FILES.iter().any(|doc| doc.eq_ignore_ascii_case(name))
        || name.to_ascii_lowercase().contains("changelog")
    {
        return true;
    }
    dirs.iter()
        .any(|dir| DOC_DIRS.iter().any(|doc| doc.eq_ignore_ascii_case(dir)))
        || dirs.windows(2).any(|pair| {
            DOC_SUBDIRS.iter().any(|[parent, child]| {
                pair[0].eq_ignore_ascii_case(parent) && pair[1].eq_ignore_ascii_case(child)
            })
        })
}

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

fn lowered(chars: &[char]) -> Vec<char> {
    chars
        .iter()
        .map(|c| match c {
            '\u{2019}' => '\'',
            c => c.to_lowercase().next().unwrap_or(*c),
        })
        .collect()
}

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

fn line_at(line: usize, chars: &[char], at: usize) -> usize {
    line + chars[..at].iter().filter(|c| **c == '\n').count()
}

fn shown(chars: &[char], from: usize, to: usize) -> String {
    chars[from..to]
        .iter()
        .collect::<String>()
        .replace('\n', " ")
}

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

fn is_sentence_verb(word: &str) -> bool {
    matches!(word, "is" | "are" | "was" | "were" | "has" | "have")
}

fn is_label(before: &str) -> bool {
    let before = before.trim_end();
    let named = match before.rfind('(') {
        Some(open) if before.ends_with(')') => &before[..open],
        _ => before,
    };
    let words: Vec<String> = named.split_whitespace().map(first_word).collect();
    words.len() <= 2 || (words.len() <= 4 && !words.iter().any(|w| is_sentence_verb(w)))
}

fn colons(line: usize, chars: &[char], out: &mut Vec<Tell>) {
    for (at, c) in chars.iter().enumerate() {
        if *c != ':' || chars.get(at + 1) != Some(&' ') {
            continue;
        }
        if at >= 2 && chars[at - 2..at] == ['*', '*'] {
            continue;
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

fn repeated_label(line: usize, chars: &[char], out: &mut Vec<Tell>) {
    let text: String = chars.iter().collect();
    let Some((label, tail)) = bold_label(&text) else {
        return;
    };
    let (a, b) = (first_word(&label), first_word(tail));
    let same = a == b
        || (a.chars().count() >= 5
            && b.chars().count() >= 5
            && a.chars().take(5).eq(b.chars().take(5)));
    if !a.is_empty() && same {
        out.push(Tell {
            line,
            id: 16,
            what: format!("bold label \"{label}\" repeated by the line"),
        });
    }
}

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

fn is_name(word: &str, names: &[String]) -> bool {
    word.chars()
        .skip(1)
        .any(|c| c.is_uppercase() || c.is_ascii_digit())
        || NAMES.contains(&word)
        || names.iter().any(|name| name == word)
        || is_stand_in(word)
}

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

pub struct Pronoun {
    pub line: usize,
    pub word: String,
}

const PRONOUNS: &[&str] = &[
    "he", "she", "him", "his", "her", "hers", "himself", "herself",
];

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

fn outward_mentions(line: usize, block: &str, out: &mut Vec<Tell>) {
    let chars: Vec<char> = block.chars().collect();
    for hit in Outward::find_all(block) {
        out.push(Tell {
            line: line_at(line, &chars, hit.at),
            id: 34,
            what: format!("tool or AI self-mention \"{}\"", hit.phrase),
        });
    }
}

pub fn tells_for(path: &str, text: &str) -> Vec<Tell> {
    tells_with(text, !is_doc_or_skill(path))
}

fn tells_with(text: &str, check_outward: bool) -> Vec<Tell> {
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
        if check_outward {
            outward_mentions(*line, block, &mut out);
        }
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
