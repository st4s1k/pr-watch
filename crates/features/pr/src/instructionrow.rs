use std::path::{Path, PathBuf};

use prw_core::cli::Cli;
use prw_types::computer::Computer;
use prw_types::hostpath::HostPath;
use prw_types::statedir::StateDir;
use prw_types::System;
use serde_json::Value;

use crate::unreadinstructions::UnreadInstructions;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstructionKind {
    File,
    Skill,
    Text,
}

impl InstructionKind {
    pub const KEYS: [&'static str; 3] = ["file", "skill", "text"];

    pub fn parse(key: &str) -> Option<Self> {
        match key {
            "file" => Some(Self::File),
            "skill" => Some(Self::Skill),
            "text" => Some(Self::Text),
            _ => None,
        }
    }
}

pub struct InstructionRow<'a> {
    state_dir: &'a StateDir,
    pub kind: InstructionKind,
    pub value: &'a str,
}

impl<'a> InstructionRow<'a> {
    pub const BUILD: &'static str = "build";

    pub fn folder(state_dir: &StateDir) -> PathBuf {
        state_dir.join("instructions")
    }

    pub fn list_file(state_dir: &StateDir) -> PathBuf {
        Self::folder(state_dir).join("list.json")
    }

    pub fn text_file(state_dir: &StateDir, name: &str) -> PathBuf {
        Self::folder(state_dir).join(format!("{name}.md"))
    }

    pub fn rows(state_dir: &StateDir) -> Result<Vec<Value>, UnreadInstructions> {
        let path = Self::list_file(state_dir);
        let unread = |why: String| UnreadInstructions {
            path: path.clone(),
            why,
        };
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(why) => return Err(unread(why.to_string())),
        };
        let list: Value = serde_json::from_str(&text).map_err(|why| unread(why.to_string()))?;
        let items = list["items"]
            .as_array()
            .ok_or_else(|| unread("it holds no list of items".into()))?;
        Ok(items
            .iter()
            .filter(|one| InstructionKind::parse(one["kind"].as_str().unwrap_or("")).is_some())
            .cloned()
            .collect())
    }

    pub fn of(state_dir: &'a StateDir, item: &'a Value) -> Option<Self> {
        Some(Self {
            state_dir,
            kind: InstructionKind::parse(item["kind"].as_str()?)?,
            value: item["value"].as_str().unwrap_or(""),
        })
    }

    pub fn in_step(item: &Value, step: &str) -> bool {
        item["step"].as_str().unwrap_or(Self::BUILD) == step
    }

    pub fn reaches(item: &Value, repo: &str) -> bool {
        let place = item["where"].as_str().unwrap_or("");
        place.is_empty() || place == repo
    }

    pub fn skill_file(name: &str) -> Option<PathBuf> {
        Some(
            Computer::user_dir()?
                .join(".claude/skills")
                .join(name)
                .join("SKILL.md"),
        )
    }

    pub fn home_path(system: System, home: &Path, value: &str) -> PathBuf {
        HostPath::strip_home(system, value)
            .map_or_else(|| PathBuf::from(value), |rest| home.join(rest))
    }

    pub fn expanded(value: &str) -> PathBuf {
        Computer::user_dir().map_or_else(
            || PathBuf::from(value),
            |home| Self::home_path(System::current(), &home, value),
        )
    }

    pub fn path(&self) -> Option<PathBuf> {
        match self.kind {
            InstructionKind::File => Some(Self::expanded(self.value)),
            InstructionKind::Skill => Self::skill_file(self.value),
            InstructionKind::Text => Some(Self::text_file(self.state_dir, self.value)),
        }
    }

    pub fn present(&self) -> bool {
        self.path().is_some_and(|file| file.is_file())
    }

    pub fn gone(&self) -> Option<String> {
        if self.present() {
            return None;
        }
        let value = self.value;
        Some(match self.kind {
            InstructionKind::File => format!("your rules file is gone: {value}"),
            InstructionKind::Skill => format!("your skill is gone: {value}"),
            InstructionKind::Text => format!("your rules text is gone: {value}.md"),
        })
    }

    pub fn words(&self, cli: Cli) -> String {
        let value = self.value;
        match self.kind {
            InstructionKind::Skill if cli.has_skill_tool() => {
                format!("- Open the skill {value} with the Skill tool: its rules apply.")
            }
            InstructionKind::Skill => format!("- Read the skill {value}'s file: its rules apply."),
            InstructionKind::File | InstructionKind::Text => self
                .path()
                .and_then(|file| std::fs::read_to_string(file).ok())
                .unwrap_or_default(),
        }
    }
}

#[cfg(test)]
#[path = "tests/instructionrow.rs"]
mod tests;
