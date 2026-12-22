use prw_types::binary::Binary;
use prw_types::failure::{refused, usage, Failure, Reply};

use crate::faults::Faults;
use crate::sentences::Sentences;
use crate::skill::SkillShape;

pub(crate) const LIMIT: usize = 25;
const AIM: usize = 8;

pub struct Check<'a> {
    pub path: &'a str,
    pub text: &'a str,
}

impl Check<'_> {
    pub fn report(&self) -> (Vec<String>, Faults) {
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
        let shape = if SkillShape::is_skill(path) {
            SkillShape {
                path,
                text: self.text,
            }
            .faults()
        } else {
            Vec::new()
        };
        lines.extend(shape.iter().map(|f| format!("{path}: {f}")));
        lines.push(format!("{path}: {count}. {level}{found}{named}"));
        (
            lines,
            Faults {
                text: !long.is_empty() || !tells.is_empty() || !pronouns.is_empty(),
                shape: !shape.is_empty(),
            },
        )
    }

    pub fn run(paths: &[&str]) -> Reply {
        if paths.is_empty() {
            return Err(usage(Binary::said("usage: {bin} writing check <file>...")));
        }
        let (mut faults, mut unread) = (Faults::default(), Vec::new());
        for path in paths {
            match std::fs::read(path) {
                Ok(bytes) => {
                    let text = String::from_utf8_lossy(&bytes);
                    let (lines, found) = Check { path, text: &text }.report();
                    println!("{}", lines.join("\n"));
                    faults = faults.and(found);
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
                network: false,
                store: false,
            });
        }
        match faults.closing_line() {
            Some(line) => Err(refused(line)),
            None => Ok(String::new()),
        }
    }
}
