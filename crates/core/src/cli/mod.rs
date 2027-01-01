pub mod agy;
mod agylimit;
mod agyusage;
mod agyworkspace;
pub mod call;
pub mod claude;
mod claudesubscription;
pub mod cliprovider;
pub mod credits;
pub mod globatom;
mod globerror;
mod globpattern;
pub mod guardreply;
pub mod guardverdict;
pub mod headless;
pub mod hookpayload;
pub mod hookreply;
pub mod hooks;
pub mod launch;
pub mod limithit;
pub mod log;
pub mod logcall;
pub mod logentry;
pub mod login;
pub mod loginends;
pub mod loginentry;
pub mod loginstatus;
pub mod logresult;
pub mod logtokens;
pub mod logwho;
pub use prw_types::model;
pub mod modeldefault;
pub mod modelflags;
pub mod models;
mod modelsfile;
pub mod noanswer;
pub mod ownpath;
pub mod pick;
pub mod provider;
pub mod providererror;
pub mod providerinfo;
pub mod providerrule;
pub mod providers;
pub mod reset;
pub mod runcommand;
pub mod runson;
pub mod savedrule;
pub mod sourcewords;
pub mod standing;
pub mod stream;
pub mod streamusage;
pub mod tools;
pub mod usagebucket;
pub mod usagegroup;

use std::path::{Path, PathBuf};

use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSql, ToSqlOutput, ValueRef};

use crate::config::Settings;
use crate::session::EnvError;
use standing::Standing;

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

    pub fn provider(self) -> &'static dyn cliprovider::CliProvider {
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
        self.provider().info().word
    }

    pub fn name(self) -> &'static str {
        self.provider().info().name
    }

    pub fn parse(word: &str) -> Option<Cli> {
        Cli::ALL.into_iter().find(|cli| cli.word() == word)
    }

    pub fn default_for(settings: &Settings, standing: &dyn Fn(Cli) -> Standing) -> Cli {
        let cli = settings
            .setting("sessions")
            .get("cli")
            .and_then(|value| value.as_str())
            .and_then(Cli::parse)
            .unwrap_or(Cli::Claude);
        if standing(cli).is_out() && standing(cli.other()).is_in() {
            cli.other()
        } else {
            cli
        }
    }

    pub fn picked(settings: &Settings) -> Cli {
        Self::default_for(settings, &|_| Standing::In)
    }

    pub fn usage_fallback(settings: &Settings) -> bool {
        settings
            .setting("sessions")
            .get("usage_fallback")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(true)
    }

    pub fn agy_use_credits(settings: &Settings) -> bool {
        settings
            .setting("sessions")
            .get("agy_use_credits")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false)
    }

    pub fn program(self) -> Result<PathBuf, EnvError> {
        self.provider().program()
    }

    pub fn claude_model_rules(self) -> bool {
        self.provider().info().claude_model_rules()
    }

    pub fn has_skill_tool(self) -> bool {
        self.provider().info().has_skill_tool()
    }

    pub fn skill_name(self, skill: &str) -> String {
        self.provider().info().skill_name(skill)
    }

    pub fn word_table() -> &'static str {
        "\
| In a skill or a note | Claude Code | agy (hooks, reference) |
|---|---|---|
| Run a command | Bash | `run_command` |
| Read a file | Read | `read_file` |
| Change a file | Edit, MultiEdit | `edit_file` |
| Write a file | Write | `write_file` |
| Search the code | Grep, Glob | `grep_search` and `find_by_name` (seen in the runners' agy stream), or a search command through `run_command` |
| Start a helper agent | Agent, with a type such as Explore | `invoke_subagent`. The built-in `research` agent is the read-only one. |
| Ask the person a question with choices | AskUserQuestion | `ask_question` |
| Message another agent | SendMessage | `send_message`, inside one agent tree only |
| Find another session | ListAgents | None. Ask the person. |
| Stop or watch a background task | TaskStop, Monitor | `manage_task` |
| A timer or a repeat | CronCreate, CronList, CronDelete, ScheduleWakeup | `schedule` |
| Load a skill | The Skill tool, or `/<name>` | Read the skill's `SKILL.md`, or `/<name>` |
| Load a tool that is not loaded yet | ToolSearch | Not needed. `call_mcp_tool` loads an MCP tool on its first call. |
| An MCP tool | `mcp__<server>__<tool>` | `call_mcp_tool`, or `mcp_<server>_<tool>` |
| Search the web | WebSearch, WebFetch | `search_web` |
| Clear the chat | `/clear`, or the settle mod's tool | `/clear`, typed by the person |
| Change model or effort | `/model`, `/effort` | `/model`, `/effort` |
| Reload skills | `/reload-plugins` | `/skills reload` |
| The repo's rules | CLAUDE.md | AGENTS.md. Read a CLAUDE.md as a file when the repo has one. |
| Memory | The memory folder, loaded by itself | `dev/memory/MEMORY.md`, read as AGENTS.md says |
"
    }

    pub fn of_payload(payload: &serde_json::Value) -> Cli {
        if Cli::Agy.provider().read_hook(payload).detected {
            Cli::Agy
        } else {
            Cli::Claude
        }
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

    pub fn conversation_log(
        self,
        folder: &Path,
        id: &prw_types::conversationid::ConversationId,
    ) -> Option<PathBuf> {
        self.provider().conversation_log(folder, id)
    }

    pub fn folder_log(
        self,
        folder: &Path,
        id: &prw_types::conversationid::ConversationId,
    ) -> Option<PathBuf> {
        self.provider().folder_log(folder, id)
    }

    pub fn command(self, launch: &launch::Launch) -> Vec<String> {
        self.provider()
            .command(&runcommand::RunCommand::Launch(launch))
    }

    pub fn sign_in_command(self) -> &'static [&'static str] {
        self.provider().info().sign_in_command
    }

    pub fn sign_in_command_text(self) -> String {
        self.sign_in_command().join(" ")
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
