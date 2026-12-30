use std::io::BufRead;

use prw_action::action::GitCredential as Verb;
use prw_core::githost::GitHost;

pub struct GitCredential<'a> {
    host: Option<&'a dyn GitHost>,
}

impl<'a> GitCredential<'a> {
    pub fn new(host: Option<&'a dyn GitHost>) -> Self {
        Self { host }
    }

    pub fn run(&self, verb: Verb, input: impl BufRead) -> String {
        self.run_in(verb, input, prw_core::session::env::in_agent_session())
    }

    #[cfg(test)]
    pub(crate) fn run_with(
        &self,
        verb: Verb,
        input: impl BufRead,
        pid: u32,
        processes: &prw_core::session::env::Processes,
    ) -> String {
        self.run_in(
            verb,
            input,
            prw_core::session::env::in_agent_session_in(pid, processes),
        )
    }

    #[cfg(test)]
    pub(crate) fn run_for(
        &self,
        verb: Verb,
        input: impl BufRead,
        pid: u32,
        peers: &[u32],
        processes: &prw_core::session::env::Processes,
    ) -> String {
        self.run_in(
            verb,
            input,
            prw_core::session::env::in_agent_session_for(pid, peers, processes),
        )
    }

    pub(crate) fn run_in(&self, verb: Verb, input: impl BufRead, in_agent_session: bool) -> String {
        if in_agent_session || !matches!(verb, Verb::Get) {
            return String::new();
        }
        let mut protocol = None;
        let mut host = None;
        for line in input
            .lines()
            .map_while(Result::ok)
            .take_while(|line| !line.is_empty())
        {
            if let Some(value) = line.strip_prefix("protocol=") {
                protocol = Some(value.trim().to_string());
            } else if let Some(value) = line.strip_prefix("host=") {
                let value = value.trim();
                if !value.is_empty() {
                    host = Some(value.to_string());
                }
            }
        }
        if protocol.as_deref() != Some("https") {
            return String::new();
        }
        let Some(token) = host.and_then(|host| self.host?.credential(&host)) else {
            return String::new();
        };
        format!("username=x-access-token\npassword={token}\n")
    }
}

#[cfg(test)]
#[path = "tests/gitcredential.rs"]
mod tests;
