use prw_types::statedir::StateDir;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

use crate::release::Release;
use crate::SkillsError;

const GIST: usize = 200;

pub struct Part {
    pub n: Option<u32>,
    pub title: String,
    pub gist: String,
    pub text: String,
}

pub struct Sections {
    pub steps: Vec<Part>,
    pub throughout: Vec<Part>,
    pub from: &'static str,
    pub installed: bool,
    pub edited: bool,
}

impl Sections {
    pub fn to_how(&self, name: &str) -> prw_answers::claudetool::How {
        let plural = |n: usize, word: &str| format!("{n} {word}{}", if n == 1 { "" } else { "s" });
        let (steps, rules) = (self.steps.len(), self.throughout.len());
        let about = if steps == 0 {
            format!("{} that apply throughout", plural(rules, "rule"))
        } else {
            format!(
                "{} and {} that apply throughout",
                plural(steps, "step"),
                plural(rules, "rule")
            )
        };
        let section = |one: &Part| {
            let title = one.title.replace('`', "");
            let label = one.n.map_or(title.clone(), |n| format!("{n} {title}"));
            prw_answers::claudetool::HowPart {
                label,
                gist: one.gist.replace('`', ""),
                text: one.text.clone(),
            }
        };
        prw_answers::claudetool::How {
            name: name.to_string(),
            about: format!("{about} · from {}", self.from),
            steps: self.steps.iter().map(section).collect(),
            throughout: self.throughout.iter().map(section).collect(),
            edited: self.edited,
        }
    }

    pub fn view(&self, name: &str) -> Value {
        serde_json::to_value(self.to_how(name)).unwrap_or(Value::Null)
    }

    fn body_of(text: &str) -> String {
        let mut body = text;
        if let Some(rest) = body.strip_prefix("---\n") {
            if let Some((_, after)) = rest.split_once("\n---\n") {
                body = after;
            }
        }
        let mut body = body.to_string();
        if let (Some(from), Some(to)) = (body.find("<!--"), body.find("-->")) {
            if from < to {
                body.replace_range(from..to + 3, "");
            }
        }
        let body = body.trim_start_matches('\n');
        match body.strip_prefix("# ") {
            Some(rest) => rest
                .split_once('\n')
                .map_or("", |(_, after)| after)
                .to_string(),
            None => body.to_string(),
        }
    }

    fn parts(text: &str) -> Vec<(Option<String>, Vec<&str>)> {
        let mut found: Vec<(Option<String>, Vec<&str>)> = vec![(None, Vec::new())];
        let mut fenced = false;
        for line in text.lines() {
            fenced ^= line.starts_with("```");
            if let (false, Some(title)) = (fenced, line.strip_prefix("## ")) {
                found.push((Some(title.to_string()), Vec::new()));
            } else if let Some(last) = found.last_mut() {
                last.1.push(line);
            }
        }
        found
    }

    fn gist(lines: &[&str]) -> String {
        let first = lines
            .iter()
            .map(|line| line.trim())
            .find(|line| !line.is_empty());
        first
            .unwrap_or("")
            .trim_matches(['*', '_', ' '])
            .chars()
            .take(GIST)
            .collect()
    }

    fn numbered(heading: &str) -> Option<(u32, String)> {
        let (number, title) = heading.split_once('.')?;
        let title = title.trim_start();
        (!number.is_empty()
            && number.bytes().all(|b| b.is_ascii_digit())
            && title.len() < heading.len())
        .then(|| number.parse().ok().map(|n| (n, title.to_string())))?
    }

    fn split(text: &str) -> (Vec<Part>, Vec<Part>) {
        let (mut steps, mut throughout) = (Vec::new(), Vec::new());
        for (heading, lines) in Sections::parts(text) {
            let body = lines.join("\n");
            let body = body.trim_matches('\n');
            if let Some(heading) = heading {
                match Sections::numbered(&heading) {
                    Some((n, title)) => steps.push(Part {
                        n: Some(n),
                        title,
                        gist: Sections::gist(&lines),
                        text: body.to_string(),
                    }),
                    None => throughout.push(Part {
                        n: None,
                        title: heading,
                        gist: String::new(),
                        text: body.to_string(),
                    }),
                }
            } else {
                let before = Sections::body_of(body);
                if !before.trim().is_empty() {
                    throughout.push(Part {
                        n: None,
                        title: "Before the steps".into(),
                        gist: String::new(),
                        text: before.trim_matches('\n').to_string(),
                    });
                }
            }
        }
        (steps, throughout)
    }
}

pub struct HowTo<'a> {
    pub state_dir: &'a StateDir,
    pub name: &'a str,
}

impl<'a> HowTo<'a> {
    pub fn new(state_dir: &'a StateDir, name: &'a str) -> HowTo<'a> {
        HowTo { state_dir, name }
    }

    fn place(&self, release: &Path) -> (PathBuf, bool) {
        let mine = self
            .state_dir
            .join("skills")
            .join(self.name)
            .join("SKILL.md");
        if mine.is_file() {
            return (mine, true);
        }
        (
            Release::skills_in(release).join(self.name).join("SKILL.md"),
            false,
        )
    }

    fn plain(&self) -> bool {
        let name = self.name;
        name.bytes()
            .next()
            .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
            && name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    }

    pub fn sections(&self) -> Option<Sections> {
        let (state_dir, name) = (self.state_dir, self.name);
        if !self.plain() {
            return None;
        }
        let release = Release::folder().ok()?;
        let (path, installed) = self.place(&release);
        let text = fs::read_to_string(path).ok()?;
        let (steps, throughout) = Sections::split(&text);
        let base = state_dir.join("skills-base").join(name).join("SKILL.md");
        let edited = installed && fs::read_to_string(base).is_ok_and(|base| base != text);
        let from = if installed {
            "SKILL.md of your installed copy"
        } else {
            "SKILL.md of the release"
        };
        Some(Sections {
            steps,
            throughout,
            from,
            installed,
            edited,
        })
    }

    pub fn file_for(&self, file: &str) -> Result<PathBuf, SkillsError> {
        if !self.plain() {
            return Err(SkillsError::WhichSkill);
        }
        let release = Release::folder()?;
        let (path, _) = self.place(&release);
        match file {
            "SKILL.md" if path.is_file() => Ok(path),
            _ => Err(SkillsError::WhichFile),
        }
    }
}

#[cfg(test)]
#[path = "tests/howto.rs"]
mod tests;
