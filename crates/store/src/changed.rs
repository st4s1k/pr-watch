use serde_json::json;

use crate::caller::Caller;
use crate::chat::Chat;
use crate::store::Connection;
use prw_core::log::{self, Logs};
use prw_types::clock;
use prw_types::failure::{usage, Failure};
use prw_types::statedir::StateDir;

#[derive(Debug, PartialEq, Eq)]
pub struct Changed {
    pub text: String,
    pub undo: Option<String>,
}

impl Changed {
    pub fn show(
        self,
        conn: &mut Connection,
        state_dir: &StateDir,
        caller: &Caller,
    ) -> Result<(), Failure> {
        if let Caller::Chat(chat) = caller {
            let fields = json!({"undo": self.undo});
            Chat::add(
                conn,
                &chat.id,
                "app",
                "edited",
                &self.text,
                &fields,
                clock::now(),
            )
            .map_err(usage)?;
        }
        if !matches!(caller, Caller::Session(_)) {
            Logs::new(state_dir).line(log::ACTIONS, &caller.did(&self.text));
        }
        Ok(())
    }
}
