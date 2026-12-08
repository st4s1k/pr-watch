use serde_json::Value;

use super::client::Client;
use super::launch::Launch;
use super::relay::Relay;
use prw_core::session::start::{Job, Setup};
use prw_core::session::Attached;
use prw_core::session::{ClientError, StartError};
use prw_core::sessions::{Attaching, Sessions};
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

    fn attach(&self, id: &str, cols: u16, rows: u16) -> Attaching {
        let (state, id) = (self.state.clone(), id.to_string());
        Box::pin(async move {
            let (relay, out) = Relay::open(&state, &id, cols, rows).await?;
            Ok((Box::new(relay) as Box<dyn Attached>, out))
        })
    }
}

#[cfg(all(test, unix))]
#[path = "tests/sessionhost.rs"]
mod tests;
