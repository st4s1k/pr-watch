//! The check of each file: sentences over the limit, AI tells, pronouns and the reading grade.
use prw_core::wire::{refused, usage, Failure, Reply};

use crate::sentences::Sentences;

/// Words in a sentence (writing-std's rule 2).
const LIMIT: usize = 25;
/// The reading grade to aim for.
const AIM: usize = 8;

/// One file's path, as the lines name it, and its text.
pub struct Check<'a> {
    pub path: &'a str,
    pub text: &'a str,
}

impl Check<'_> {
    /// The lines printed for one file, and whether a sentence is over the limit or an AI tell or a pronoun is left.
    pub fn report(&self) -> (Vec<String>, bool) {
        let (path, text) = (self.path, self.text);
        let prose = crate::json::prose(path, text);
        let text = prose.as_ref().map_or(text, |p| p.text.as_str());
        let at = |line: usize| prose.as_ref().map_or(line, |p| p.file_line(line));
        let found = Sentences::of(text);
        let long: Vec<_> = found
            .iter()
            .filter(|(_, words)| words.len() > LIMIT)
            .collect();
        let tells = crate::tells::tells(text);
        let pronouns = crate::tells::pronouns(text);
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
        let level = match found.grade() {
            Some(level) => format!("Reading grade {level:.1} (aim for {AIM} or under)."),
            None => "No words to grade.".into(),
        };
        lines.extend(
            tells
                .iter()
                .map(|t| format!("{path}:{}: unslop {}: {}", at(t.line), t.id, t.what)),
        );
        lines.extend(pronouns.iter().map(|p| {
            format!(
                "{path}:{}: pronoun \"{}\": name the person or use they",
                at(p.line),
                p.word
            )
        }));
        let found = match tells.len() {
            0 => String::new(),
            1 => " 1 AI tell.".into(),
            many => format!(" {many} AI tells."),
        };
        let named = match pronouns.len() {
            0 => String::new(),
            1 => " 1 pronoun.".into(),
            many => format!(" {many} pronouns."),
        };
        lines.push(format!("{path}: {count}. {level}{found}{named}"));
        (
            lines,
            !long.is_empty() || !tells.is_empty() || !pronouns.is_empty(),
        )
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
                    let text = String::from_utf8_lossy(&bytes);
                    let (lines, over) = Check { path, text: &text }.report();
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
                "a sentence is over 25 words or a line has an AI tell or a pronoun: fix the lines listed",
            ));
        }
        Ok(String::new())
    }
}
