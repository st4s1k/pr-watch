//! The check of each file: sentences over the limit, AI tells and the reading grade.
use prw_core::wire::{refused, usage, Failure, Reply};

/// Words in a sentence (writing-std's rule 2).
const LIMIT: usize = 25;
/// The reading grade to aim for.
const AIM: usize = 8;

/// The lines printed for one file, and whether a sentence is over the limit or an AI tell is left.
pub fn report(path: &str, text: &str) -> (Vec<String>, bool) {
    let prose = crate::json::prose(path, text);
    let text = prose.as_ref().map_or(text, |p| p.text.as_str());
    let at = |line: usize| prose.as_ref().map_or(line, |p| p.file_line(line));
    let found = crate::sentences::sentences(text);
    let long: Vec<_> = found
        .iter()
        .filter(|(_, words)| words.len() > LIMIT)
        .collect();
    let tells = crate::tells::tells(text);
    let mut lines: Vec<String> = long
        .iter()
        .map(|(line, words)| {
            let start = words.iter().take(8).cloned().collect::<Vec<_>>().join(" ");
            format!(
                "{path}:{}: {} words, starting {start} …",
                at(*line),
                words.len()
            )
        })
        .collect();
    let count = match long.len() {
        0 => format!("no sentence over {LIMIT} words"),
        1 => format!("1 sentence over {LIMIT} words"),
        many => format!("{many} sentences over {LIMIT} words"),
    };
    let level = match grade(&found) {
        Some(level) => format!("Reading grade {level:.1} (aim for {AIM} or under)."),
        None => "No words to grade.".into(),
    };
    lines.extend(
        tells
            .iter()
            .map(|t| format!("{path}:{}: unslop {}: {}", at(t.line), t.id, t.what)),
    );
    let found = match tells.len() {
        0 => String::new(),
        1 => " 1 AI tell.".into(),
        many => format!(" {many} AI tells."),
    };
    lines.push(format!("{path}: {count}. {level}{found}"));
    (lines, !long.is_empty() || !tells.is_empty())
}

/// The check of each file, in order. What can be read is printed as it goes; the answer is the exit code.
pub fn run(paths: &[&str]) -> Reply {
    if paths.is_empty() {
        return Err(usage("usage: prw writing check <file>..."));
    }
    let (mut long, mut unread) = (false, Vec::new());
    for path in paths {
        match std::fs::read(path) {
            Ok(bytes) => {
                let (lines, over) = report(path, &String::from_utf8_lossy(&bytes));
                println!("{}", lines.join("\n"));
                long |= over;
            }
            Err(why) => unread.push(format!(
                "writing check: cannot read {path} ({why}). Give the path of a text file."
            )),
        }
    }
    if !unread.is_empty() {
        return Err(Failure {
            code: 2,
            line: unread.join("\nprw: "),
        });
    }
    if long {
        return Err(refused(
            "a sentence is over 25 words or a line has an AI tell: fix the lines listed",
        ));
    }
    Ok(String::new())
}

// The Flesch-Kincaid reading grade below: the school years a reader needs.

/// Whether `word` ends with any of `tails`.
fn ends_with_any(word: &str, tails: &[&str]) -> bool {
    tails.iter().any(|tail| word.ends_with(tail))
}

fn is_vowel(c: char) -> bool {
    "aeiouy".contains(c)
}

/// A word's syllables, counted the usual way: groups of vowels, less a silent e at the end. A name in backticks or a
/// quote counts as one.
pub fn syllables(word: &str) -> usize {
    if word.starts_with(['`', '"', '“']) {
        return 1;
    }
    let word: String = word
        .to_lowercase()
        .chars()
        .filter(char::is_ascii_lowercase)
        .collect();
    let mut count = 0;
    let mut in_group = false;
    for c in word.chars() {
        if is_vowel(c) && !in_group {
            count += 1;
        }
        in_group = is_vowel(c);
    }
    let base = if word.ends_with("es")
        && !ends_with_any(&word, &["ses", "xes", "zes", "ches", "shes", "ces", "ges"])
    {
        &word[..word.len() - 1]
    } else {
        &word[..]
    };
    let consonant_before = |tail: &str| {
        base.strip_suffix(tail)
            .and_then(|head| head.chars().last())
            .is_some_and(|c| !is_vowel(c))
    };
    // an "ed" or a final "e" that is not said
    let silent_ed =
        base.ends_with("ed") && !(ends_with_any(base, &["ted", "ded"]) || consonant_before("led"));
    let silent_e = base.ends_with('e') && !base.ends_with("ee") && !consonant_before("le");
    if (silent_ed || silent_e) && count > 1 {
        count -= 1;
    }
    count.max(1)
}

/// The grade of these sentences (each a list of words), or None when there are no words.
pub fn grade(found: &[(usize, Vec<String>)]) -> Option<f64> {
    let words = found.iter().map(|(_, words)| words.len()).sum::<usize>();
    if words == 0 {
        return None;
    }
    let syllables: usize = found
        .iter()
        .flat_map(|(_, words)| words)
        .map(|word| syllables(word))
        .sum();
    Some(0.39 * words as f64 / found.len() as f64 + 11.8 * syllables as f64 / words as f64 - 15.59)
}
