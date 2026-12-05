pub mod agy;
pub mod call;
pub mod claude;
pub mod guardverdict;
pub mod hooks;
pub mod launch;
pub mod model;
pub mod modelflags;
pub mod models;
pub mod pick;
pub mod provider;
pub mod providererror;
pub mod providerrule;
pub mod tools;
pub mod usagebucket;
pub mod usagegroup;

use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSql, ToSqlOutput, ValueRef};

use crate::config::Settings;
use crate::session::EnvError;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Cli {
    #[default]
    Claude,
    Agy,
}

impl Cli {
    pub const ALL: [Cli; 2] = [Cli::Claude, Cli::Agy];

    pub const CHOICES: &'static [(&'static str, &'static str)] =
        &[("claude", "Claude Code"), ("agy", "Antigravity")];

    pub fn provider(self) -> &'static dyn provider::Provider {
        match self {
            Cli::Claude => &claude::Claude,
            Cli::Agy => &agy::Agy,
        }
    }

    #[must_use]
    pub fn other(self) -> Cli {
        match self {
            Cli::Claude => Cli::Agy,
            Cli::Agy => Cli::Claude,
        }
    }

    pub fn word(self) -> &'static str {
        self.provider().word()
    }

    pub fn name(self) -> &'static str {
        self.provider().name()
    }

    pub fn parse(word: &str) -> Option<Cli> {
        Cli::ALL.into_iter().find(|cli| cli.word() == word)
    }

    pub fn default_for(settings: &Settings, signed_in: &dyn Fn(Cli) -> bool) -> Cli {
        if let Some(cli) = settings
            .setting("sessions")
            .get("cli")
            .and_then(|value| value.as_str())
            .and_then(Cli::parse)
        {
            return cli;
        }
        if !signed_in(Cli::Claude) && signed_in(Cli::Agy) {
            Cli::Agy
        } else {
            Cli::Claude
        }
    }

    pub fn picked(settings: &Settings) -> Cli {
        Self::default_for(settings, &|_| true)
    }

    pub fn usage_fallback(settings: &Settings) -> bool {
        settings
            .setting("sessions")
            .get("usage_fallback")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(true)
    }

    pub fn program(self) -> Result<PathBuf, EnvError> {
        self.provider().program()
    }

    pub fn claude_model_rules(self) -> bool {
        self.provider().claude_model_rules()
    }

    pub fn has_skill_tool(self) -> bool {
        self.provider().has_skill_tool()
    }

    pub fn skill_name(self, skill: &str) -> String {
        self.provider().skill_name(skill)
    }

    pub fn word_table() -> &'static str {
        "\
| In a skill or a note | Claude Code | agy |
|---|---|---|
| Run a command | Bash | `run_command` |
| Read a file | Read | `read_file` |
| Change a file | Edit, MultiEdit | `edit_file` |
| Write a file | Write | `write_file` |
| Search the code | Grep, Glob | `run_command` (e.g. `rg` or `grep`), `grep_search`, `find_by_name` |
| Start a helper agent | Agent | `invoke_subagent` |
| Ask the person a question with choices | AskUserQuestion | `ask_question` |
| Stop or watch a background task | TaskStop, Monitor | `manage_task` |
| Load a skill | The Skill tool, or `/<name>` | Read the skill's `SKILL.md`, or `/<name>` |
| An MCP tool | `mcp__<server>__<tool>` | `call_mcp_tool`, or `mcp_<server>_<tool>` |
| Search the web | WebSearch, WebFetch | `search_web` |
| The repo's rules | CLAUDE.md | AGENTS.md. Read a CLAUDE.md as a file when the repo has one. |
"
    }

    pub fn trusts(self, folder: &Path) -> Result<(), EnvError> {
        self.provider().trust(folder)
    }

    pub fn claude_dir() -> Option<PathBuf> {
        claude::Claude::dir()
    }

    pub fn agy_dir() -> Option<PathBuf> {
        agy::Agy::dir()
    }

    pub fn conversation_log(self, folder: &Path, id: &str) -> Option<PathBuf> {
        if id.is_empty() {
            return None;
        }
        match self {
            Cli::Claude => {
                let projects = Self::claude_dir()?.join("projects");
                let real = fs::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf());
                [folder, real.as_path()]
                    .iter()
                    .map(|path| {
                        let name: String = path
                            .to_string_lossy()
                            .chars()
                            .map(|sign| {
                                if sign.is_ascii_alphanumeric() {
                                    sign
                                } else {
                                    '-'
                                }
                            })
                            .collect();
                        projects.join(name).join(format!("{id}.jsonl"))
                    })
                    .find(|log| log.is_file())
            }
            Cli::Agy => {
                let log = Self::agy_dir()?
                    .join("brain")
                    .join(id)
                    .join(".system_generated")
                    .join("logs")
                    .join("transcript_full.jsonl");
                log.is_file().then_some(log)
            }
        }
    }

    pub fn command(self, launch: &launch::Launch) -> Vec<String> {
        self.provider().command(launch)
    }

    pub fn sign_in_hint(self) -> &'static str {
        self.provider().sign_in_hint()
    }
}

impl std::fmt::Display for Cli {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(self.word())
    }
}

impl serde::Serialize for Cli {
    fn serialize<S: serde::Serializer>(&self, out: S) -> Result<S::Ok, S::Error> {
        out.serialize_str(self.word())
    }
}

impl ToSql for Cli {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        self.word().to_sql()
    }
}

impl FromSql for Cli {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        let word = value.as_str()?;
        Cli::parse(word)
            .ok_or_else(|| FromSqlError::Other(format!("{word} is no CLI of PR Watch").into()))
    }
}

#[cfg(test)]
#[path = "../tests/cli.rs"]
mod tests;
