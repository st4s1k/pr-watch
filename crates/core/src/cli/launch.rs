use std::path::PathBuf;

use serde_json::Value;

use crate::cli::credits::Credits;
use crate::cli::Cli;
use prw_types::conversationid::ConversationId;

#[derive(Clone, Debug, Default)]
pub struct Launch {
    pub program: PathBuf,
    pub resume: bool,
    pub conversation: Option<ConversationId>,
    pub name: String,
    pub free: bool,
    pub sandbox: bool,
    pub use_credits: Credits,
    pub model: String,
    pub effort: String,
    pub system: Option<PathBuf>,
    pub tickets: Option<PathBuf>,
    pub skills: Option<PathBuf>,
    pub work: Option<PathBuf>,
    pub settings: Value,
    pub prompt: String,
}

impl Launch {
    pub fn system_file(file: &std::path::Path) -> [String; 2] {
        [
            "--append-system-prompt-file".into(),
            file.display().to_string(),
        ]
    }

    pub fn command(&self, cli: Cli) -> Vec<String> {
        match cli {
            Cli::Claude => self.claude_command(),
            Cli::Agy => self.agy_command(),
        }
    }

    pub(crate) fn claude_command(&self) -> Vec<String> {
        let mut command = vec![
            self.program.display().to_string(),
            if self.resume {
                "--resume"
            } else {
                "--session-id"
            }
            .into(),
            self.conversation
                .as_ref()
                .map_or("", ConversationId::as_str)
                .to_string(),
            "--name".into(),
            self.name.clone(),
            "--permission-mode".into(),
            if self.free {
                "bypassPermissions"
            } else {
                "dontAsk"
            }
            .into(),
        ];
        for (flag, value) in [("--model", &self.model), ("--effort", &self.effort)] {
            if !value.is_empty() {
                command.extend([flag.to_string(), value.clone()]);
            }
        }
        if let Some(file) = &self.system {
            command.extend(Self::system_file(file));
        }
        if let Some(dir) = &self.tickets {
            command.extend(["--add-dir".into(), dir.display().to_string()]);
        }
        if let Some(plugin) = &self.skills {
            command.extend(["--plugin-dir".into(), plugin.display().to_string()]);
        }
        if let Some(work) = &self.work {
            command.extend(["--add-dir".into(), work.display().to_string()]);
        }
        command.extend(["--settings".into(), self.settings.to_string()]);
        if !self.prompt.is_empty() {
            command.push(self.prompt.clone());
        }
        command
    }

    pub(crate) fn agy_command(&self) -> Vec<String> {
        let mut command = vec![self.program.display().to_string()];
        if self.resume {
            if let Some(conv) = &self.conversation {
                command.extend(["--conversation".into(), conv.to_string()]);
            }
        }
        for (flag, value) in [("--model", &self.model), ("--effort", &self.effort)] {
            if !value.is_empty() {
                command.extend([flag.to_string(), value.clone()]);
            }
        }
        for dir in [&self.tickets, &self.work, &self.skills]
            .into_iter()
            .flatten()
        {
            command.extend(["--add-dir".into(), dir.display().to_string()]);
        }
        command.extend([
            "--dangerously-skip-permissions".into(),
            "--mode".into(),
            "auto".into(),
        ]);
        if self.sandbox {
            command.push("--sandbox".into());
        }
        let mut settings = self.settings.as_object().cloned().unwrap_or_default();
        settings.insert("useG1Credits".into(), Value::Bool(self.use_credits.is_on()));
        command.extend(["--settings".into(), Value::Object(settings).to_string()]);
        if !self.prompt.is_empty() {
            let opening = Cli::Agy.provider().info().opening.unwrap_or_default();
            command.extend(["-i".into(), opening.into()]);
        }
        command
    }
}
