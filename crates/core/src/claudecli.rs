use std::path::Path;
use std::time::Duration;

use crate::claudelink::ClaudeLink;
use crate::plan::{self, Plan};
use crate::process::{self, Failed};
use crate::session::env;
use crate::turn::{self, Turn};
use crate::{PlanError, TurnError};

pub const MESSAGE_LIMIT: u64 = 120;
const TOOLS: &str = "SendMessage,ToolSearch";

pub struct ClaudeCli;

impl ClaudeLink for ClaudeCli {
    fn message(&self, dir: &Path, prompt: &str, name: &str) -> Result<String, Failed> {
        let mut run = env::claude_command().map_err(|why| Failed::Said(why.to_string()))?;
        run.current_dir(dir)
            .args(["-p", prompt, "--name", name])
            .args([
                "--tools",
                TOOLS,
                "--allowedTools",
                "SendMessage",
                "ToolSearch",
            ])
            .args([
                "--permission-mode",
                "dontAsk",
                "--strict-mcp-config",
                "--safe-mode",
            ]);
        process::run(run, "claude", Duration::from_secs(MESSAGE_LIMIT)).map(|reply| reply.out)
    }

    fn plan(&self) -> Result<Plan, PlanError> {
        plan::read()
    }

    fn turn<'a>(&self, turn: &'a Turn<'a>) -> Result<String, TurnError> {
        turn::ask(turn)
    }
}
