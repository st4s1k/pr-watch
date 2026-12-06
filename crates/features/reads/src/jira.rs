use prw_core::config::Settings;
use prw_core::jira::ticket::Ticket;
use prw_core::jira::Fail;
use prw_core::statedir::StateDir;
use prw_core::ticketboard::{TicketBoard, TicketScope};
use prw_core::wire::{usage, Failure};
use std::fmt::Write as _;

fn prw_jira_failure(fail: &Fail) -> Failure {
    usage(match fail {
        Fail::NoLogin(line) | Fail::Refused(line) | Fail::Failed { line, .. } => line.as_str(),
    })
}

pub struct JiraRead<'a> {
    pub state_dir: &'a StateDir,
    pub board: &'a dyn TicketBoard,
}

impl JiraRead<'_> {
    fn open(&self) -> Result<&dyn TicketBoard, Failure> {
        self.board
            .check_login()
            .map_err(|fail| prw_jira_failure(&fail))?;
        Ok(self.board)
    }

    pub fn board(&self, words: &[&str]) -> Result<String, Failure> {
        let board = self.open()?;
        let project = Settings::of(self.state_dir)
            .setting("jira_project")
            .as_str()
            .map(String::from)
            .filter(|project| !project.is_empty());
        let query = match words {
            [] | ["open"] => None,
            words => Some(words.join(" ")),
        };
        let found = board
            .board_tickets(project, query, 50)
            .map_err(|fail| prw_jira_failure(&fail))?;
        Ok(found.into_iter().fold(String::new(), |mut out, one| {
            let status = if one.status.name.is_empty() {
                "-"
            } else {
                one.status.name.as_str()
            };
            let assignee = one
                .assignee
                .as_ref()
                .map(|person| person.display_name.as_str())
                .filter(|name| !name.is_empty())
                .unwrap_or("-");
            let _ = writeln!(
                out,
                "{} · {} · {} · {assignee}",
                one.key, one.summary, status
            );
            out
        }))
    }

    pub(crate) fn key(key: &str) -> Result<&str, Failure> {
        if key.split_once('-').is_none_or(|(project, number)| {
            project.is_empty()
                || !project
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
                || number.is_empty()
                || !number.bytes().all(|b| b.is_ascii_digit())
        }) {
            return Err(usage(format!("{key:?} is not a ticket key")));
        }
        Ok(key)
    }

    fn facts_of(key: &str, ticket: &Ticket) -> String {
        let mut out = format!(
            "{key} · {}\nstatus: {}\n\n{}\n",
            ticket.summary,
            ticket.status.name,
            ticket.description_text().trim()
        );
        out.push_str("\nsubtasks:\n");
        for sub in &ticket.subtasks {
            let _ = writeln!(out, "  {} · {}", sub.key, sub.summary);
        }
        out.push_str("\nlinks:\n");
        for link in &ticket.links {
            let _ = writeln!(out, "  {} {}", link.relation, link.key);
        }
        out
    }

    pub fn facts(&self, key: &str) -> Result<String, Failure> {
        let key = Self::key(key)?;
        let ticket = self
            .open()?
            .read_ticket(key, TicketScope::Facts)
            .map_err(|fail| prw_jira_failure(&fail))?;
        Ok(Self::facts_of(key, &ticket))
    }

    pub fn ticket(&self, key: &str) -> Result<String, Failure> {
        let key = Self::key(key)?;
        let ticket = self
            .open()?
            .read_ticket(key, TicketScope::Details)
            .map_err(|fail| prw_jira_failure(&fail))?;
        let mut out = Self::facts_of(key, &ticket);
        out.push_str("\ncomments:\n");
        for comment in &ticket.comments {
            let _ = writeln!(
                out,
                "  {}: {}",
                comment.author.display_name,
                comment.text().trim()
            );
        }
        Ok(out)
    }
}
