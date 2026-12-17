use crate::MessengerError;

use prw_core::cli::provider::{Provider, MESSAGE_LIMIT};
use prw_core::process::Failed;
use prw_types::statedir::StateDir;

use crate::listed::Listed;

pub struct Messenger<'a> {
    state_dir: &'a StateDir,
    link: &'a dyn Provider,
}

impl<'a> Messenger<'a> {
    pub fn of(state_dir: &'a StateDir, link: &'a dyn Provider) -> Self {
        Self { state_dir, link }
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

    pub fn send(&self, to: &Listed, text: &str) -> Result<(), MessengerError> {
        if to.socket.is_empty() {
            return Err(MessengerError::NoMessages(to.name.clone()));
        }
        let name = format!("PR Watch · to {}", to.name);
        let reply = self
            .link
            .message(self.state_dir, &Self::prompt(to, text), &name)
            .map_err(|why| match why {
                Failed::TimedOut => MessengerError::TimedOut(MESSAGE_LIMIT),
                Failed::Halted(said) | Failed::Reach { why: said, .. } | Failed::Said(said) => {
                    MessengerError::Said(said)
                }
            })?;
        Self::verdict(&reply)
    }
}

#[cfg(test)]
#[path = "tests/messenger.rs"]
mod tests;
