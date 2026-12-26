use serde_json::Value;

use super::client::Client;
use super::launch::Launch;
use super::localterm::LocalTerm;
use prw_core::session::start::{Job, Setup};
use prw_core::session::{ClientError, StartError, TermRun, TermSize};
use prw_core::sessions::Sessions;
use prw_types::sessionid::SessionId;
use prw_types::statedir::StateDir;

pub struct SessionHost {
    state: StateDir,
}

impl SessionHost {
    pub fn new(state: &StateDir) -> Self {
        Self {
            state: state.clone(),
        }
    }
}

impl Sessions for SessionHost {
    fn start<'a>(
        &self,
        id: &SessionId,
        job: &'a Job<'a>,
        setup: &Setup,
        command: &[String],
    ) -> Result<(), StartError> {
        Launch::new(&self.state).start(id, job, setup, command)
    }

    fn send(&self, id: &SessionId, text: &str) -> Result<(), ClientError> {
        Client::new(&self.state).send(id, text)
    }

    fn press(&self, id: &SessionId, keys: &[u8]) -> Result<(), ClientError> {
        Client::new(&self.state).press(id, keys)
    }

    fn screen(&self, id: &SessionId) -> Result<Value, ClientError> {
        Client::new(&self.state).screen(id)
    }

    fn screen_since(&self, id: &SessionId, since: &str) -> Result<Value, ClientError> {
        Client::new(&self.state).screen_with_history(id, since)
    }

    fn paint_screen(&self, ansi: &str, size: TermSize) -> Vec<Vec<TermRun>> {
        LocalTerm::paint_rows(ansi, size)
    }

    fn info(&self, id: &SessionId) -> Result<Value, ClientError> {
        Client::new(&self.state).info(id)
    }

    fn end(&self, id: &SessionId) -> Result<(), ClientError> {
        Client::new(&self.state).end(id)
    }

    fn list(&self) -> Vec<Value> {
        Client::new(&self.state).list()
    }

    fn resize(&self, id: &SessionId, cols: u16, rows: u16) -> Result<(u16, u16), ClientError> {
        Client::new(&self.state).resize(id, cols, rows)
    }
}

#[cfg(test)]
#[path = "tests/sessionhost.rs"]
mod tests;
