use serde_json::{json, Value};
use std::fmt::Write as _;

use prw_core::cli::Cli;
use prw_types::paths;
use prw_types::statedir::StateDir;

use prw_action::wire::{json, Args};
use prw_core::session::Kind;
use prw_types::failure::{usage, Reply};

use crate::kinds::{self, spec};
use crate::reads;
use crate::Frame;

const ENDING: &str = "Run one plain command per call, no pipe, && or $(…).";

pub struct KindWords(pub Kind);

impl KindWords {
    pub fn skill_name(skill: &str, cli: Cli) -> String {
        cli.skill_name(skill)
    }

    fn names(skill: &str) -> Vec<String> {
        let mut names = vec![Self::skill_name(skill, Cli::Claude)];
        if let Some(plain) = skill.strip_prefix("prw-") {
            if !paths::SESSION_ONLY.contains(&skill) {
                names.push(plain.to_string());
            }
        }
        names
    }

    pub fn permissions(&self) -> Vec<String> {
        let spec = spec(self.0);
        let binary = self.0.binary();
        let mut rules: Vec<String> = spec
            .words
            .iter()
            .flat_map(|word| word.commands(binary))
            .map(|command| format!("Bash({command}:*)"))
            .collect();
        rules.extend(reads::READS.iter().map(|read| format!("Bash({read}:*)")));
        rules.extend(reads::CHECKS.iter().map(|check| format!("Bash({check}:*)")));
        rules.extend(
            crate::gitcall::READS
                .iter()
                .map(|sub| format!("Bash(git {sub}:*)")),
        );
        rules.extend(
            spec.git_writes
                .iter()
                .map(|sub| format!("Bash(git {sub}:*)")),
        );
        rules.extend(
            spec.skills
                .iter()
                .flat_map(|skill| Self::names(skill))
                .map(|name| format!("Skill({name})")),
        );
        rules.extend(
            spec.web
                .iter()
                .map(|site| format!("WebFetch(domain:{site})")),
        );
        rules
    }

    pub fn denies(&self, cli: Cli) -> Vec<String> {
        cli.provider()
            .info()
            .guard_denies(!spec(self.0).web.is_empty())
    }

    pub fn block(&self) -> String {
        let binary = self.0.binary();
        let mut text = String::from("Your words:\n");
        for word in spec(self.0).words {
            for form in word.forms {
                let command = word.command(binary, form);
                let _ = writeln!(text, "- `{command}`: {}", word.says_for(binary, form));
            }
        }
        text.push_str(ENDING);
        text.push('\n');
        text
    }

    fn table(&self) -> Value {
        let spec = spec(self.0);
        json!({
            "kind": self.0.word(),
            "words": spec.words.iter().map(|w| json!({"name": w.name.as_str(), "forms": w.forms, "says": w.says})).collect::<Vec<_>>(),
            "skills": spec.skills.iter().flat_map(|skill| Self::names(skill)).collect::<Vec<_>>(),
            "permissions": self.permissions(),
            "block": self.block(),
        })
    }

    pub fn kind_words(state_dir: &StateDir, args: &Args, kind: &str) -> Reply {
        let kind = kinds::parse(kind)
            .ok_or_else(|| usage(format!("{kind} is no kind of session: {}", kinds::names())))?;
        let words = KindWords(kind);
        if args.json() {
            return Ok(json(words.table()));
        }
        Ok(Frame::of_kind(kind)
            .map(|frame| frame.text_in(state_dir))
            .filter(|frame| !frame.is_empty())
            .map_or_else(
                || words.block(),
                |frame| format!("{frame}\n{}", words.block()),
            ))
    }
}

#[cfg(test)]
#[path = "tests/words.rs"]
mod tests;
