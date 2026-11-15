//! The messenger: one message to one of your Claude sessions, through Claude Code's session messaging. One short
//! `claude -p` run sends it with a fixed prompt to the session's own socket (`uds:<socket>`), never to a name that two
//! sessions may share, and prints SENT, HELD (a message held for an approval) or FAILED and why. It has SendMessage
//! and nothing else, runs in the state folder and ends within `LIMIT`: no session stays open for it. A session that
//! takes no messages is not sent to.
use crate::MessengerError;
use std::process::Command;
use std::time::Duration;

use prw_core::process::{self, Failed};
use prw_core::session::env;
use prw_core::statedir::StateDir;

use crate::listed::Listed;

/// Seconds a send may take.
const LIMIT: u64 = 120;
const TOOLS: &str = "SendMessage,ToolSearch";

/// The messenger, under one state folder.
pub struct Messenger<'a> {
    state_dir: &'a StateDir,
}

impl<'a> Messenger<'a> {
    pub fn of(state_dir: &'a StateDir) -> Self {
        Self { state_dir }
    }

    fn prompt(to: &Listed, text: &str) -> String {
        format!(
            "You are pr-watch's messenger. Do only this. Send exactly the message between the two lines of dashes below, \
             unchanged, with SendMessage to \"uds:{}\" (the Claude session {}, session id {}, folder {}); use that address \
             as it is, never a name. Load SendMessage with ToolSearch first when it is deferred. Then print one line and \
             nothing else: SENT; or HELD and the delivery notice, when it says the message waits for an approval; or FAILED \
             and why.\n-----\n{text}\n-----",
            to.socket,
            if to.name.is_empty() { "an unnamed session" } else { &to.name },
            to.session,
            to.folder
        )
    }

    /// The last line of the run's answer that starts with SENT, HELD or FAILED: Ok for the first two, else why not.
    fn verdict(out: &str) -> Result<(), MessengerError> {
        let said = out
            .lines()
            .rev()
            .map(|line| line.trim().trim_matches(['*', '`']));
        for line in said {
            if line.starts_with("SENT") || line.starts_with("HELD") {
                return Ok(());
            }
            if let Some(why) = line.strip_prefix("FAILED") {
                return Err(MessengerError::Said(
                    why.trim_start_matches([':', ' ', '-']).to_string(),
                ));
            }
        }
        Err(MessengerError::NoVerdict)
    }

    /// Send `text` to the session of yours `to`.
    #[allow(clippy::disallowed_methods)] // stray: no owner item yet
    pub fn send(&self, to: &Listed, text: &str) -> Result<(), MessengerError> {
        if to.socket.is_empty() {
            return Err(MessengerError::NoMessages(to.name.clone()));
        }
        let mut run = Command::new(env::claude()?);
        env::quiet(&mut run)
            .current_dir(self.state_dir)
            .args(["-p", &Self::prompt(to, text), "--name"])
            .arg(format!("PR Watch · to {}", to.name))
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
        let reply =
            process::run(run, "claude", Duration::from_secs(LIMIT)).map_err(|why| match why {
                Failed::TimedOut => MessengerError::TimedOut(LIMIT),
                Failed::Said(said) => MessengerError::Said(said),
            })?;
        Self::verdict(&reply.out)
    }
}
