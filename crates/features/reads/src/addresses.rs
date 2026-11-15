//! `prw read list` and `prw read <address>`: every GET address `prw serve` gives, as the page reads it. The addresses
//! are the ones of a read; a POST address is refused. `fetch` asks the running prw serve.
use prw_core::wire::{usage, Failure};

use crate::cut::Cut;

/// (address, what it holds): the page's reads, each as JSON.
pub const ADDRESSES: [(&str, &str); 22] = [
    (
        "/api/summary",
        "the cards of My PRs and how many wait for you",
    ),
    ("/api/status", "the check loop's state and its power"),
    (
        "/api/check-steps",
        "the steps of the last check and how each went",
    ),
    ("/api/sessions", "PR Watch's sessions, live and ended"),
    (
        "/api/tickets",
        "My tickets: the groups, rows and the step of each",
    ),
    (
        "/api/tickets/groups",
        "the groups of the tickets named in ?keys=A-1,B-2",
    ),
    (
        "/api/tickets/comments",
        "the comments of the ticket named in ?key=",
    ),
    (
        "/api/tickets/instructions",
        "your instructions for the ticket sessions",
    ),
    (
        "/api/tickets/jiramoves",
        "which Jira status each point of a ticket's life moves to",
    ),
    ("/api/newticket/needed", "the tickets that sessions ask for"),
    ("/api/activity", "the Activity sheet: what PR Watch did"),
    ("/api/errors", "the Errors panel"),
    ("/api/health", "the checks of PR Watch's own health"),
    ("/api/logs", "the Logs sheet: the log files"),
    ("/api/runs", "the runs of the check"),
    ("/api/usage", "Claude usage against the week"),
    ("/api/config", "Settings as they are saved"),
    ("/api/presets", "the team presets"),
    ("/api/refs", "the reference repos and when each was fetched"),
    ("/api/phone", "the phone address and its state"),
    ("/api/config/undo", "what Undo last save would put back"),
    (
        "/api/later",
        "a part of the page loaded later, named in ?name=",
    ),
];

/// An address as a chat typed it.
pub struct Address<'a>(pub &'a str);

impl Address<'_> {
    /// The list, one address a line with what it holds.
    pub fn list() -> String {
        ADDRESSES
            .iter()
            .map(|(address, what)| format!("{address}  {what}\n"))
            .collect()
    }

    /// The address, checked: one of the list, with a query of plain characters only.
    pub fn checked(&self) -> Result<&str, Failure> {
        let address = self.0;
        let (path, query) = address.split_once('?').unwrap_or((address, ""));
        if !ADDRESSES.iter().any(|(known, _)| *known == path) {
            return Err(usage(format!(
                "{path} is not an address a chat reads; `prw read list` names them"
            )));
        }
        if !query
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "=&,-_.#".contains(c))
        {
            return Err(usage(
                "the query of an address takes letters, digits and = & , - _ . only",
            ));
        }
        Ok(address)
    }

    /// What the address gives, secrets cut.
    pub fn read(
        &self,
        fetch: impl FnOnce(&str) -> Result<String, Failure>,
    ) -> Result<String, Failure> {
        let body = fetch(self.checked()?)?;
        Ok(format!("{}\n", Cut(&body).body()))
    }
}
