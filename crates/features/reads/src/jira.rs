use prw_core::config::Settings;
use prw_core::jira::ticket::Ticket;
use prw_core::ticketboard::{TicketBoard, TicketScope};
use prw_types::failure::{usage, Failure};
use prw_types::statedir::StateDir;
use prw_types::TicketKey;

pub struct JiraRead<'a> {
    pub state_dir: &'a StateDir,
    pub board: &'a dyn TicketBoard,
}

impl JiraRead<'_> {
    fn open(&self) -> Result<&dyn TicketBoard, Failure> {
        self.board.check_login().map_err(usage)?;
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
        let found = board.board_tickets(project, query, 50).map_err(usage)?;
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
            let line = format!("{} · {} · {} · {assignee}\n", one.key, one.summary, status);
            out.push_str(&line);
            out
        }))
    }

    pub(crate) fn key(key: &str) -> Result<TicketKey, Failure> {
        key.parse()
            .map_err(|_| usage(format!("{key:?} is not a ticket key")))
    }

    fn facts_of(key: &TicketKey, ticket: &Ticket) -> String {
        let mut out = format!(
            "{key} · {}\nstatus: {}\n\n{}\n",
            ticket.summary,
            ticket.status.name,
            ticket.description_text().trim()
        );
        out.push_str("\nsubtasks:\n");
        for sub in &ticket.subtasks {
            let line = format!("  {} · {}\n", sub.key, sub.summary);
            out.push_str(&line);
        }
        out.push_str("\nlinks:\n");
        for link in &ticket.links {
            let line = format!("  {} {}\n", link.relation, link.key);
            out.push_str(&line);
        }
        out
    }

    pub fn facts(&self, key: &str) -> Result<String, Failure> {
        let key = Self::key(key)?;
        let ticket = self
            .open()?
            .read_ticket(&key, TicketScope::Facts)
            .map_err(usage)?;
        Ok(Self::facts_of(&key, &ticket))
    }

    pub fn ticket(&self, key: &str) -> Result<String, Failure> {
        let key = Self::key(key)?;
        let ticket = self
            .open()?
            .read_ticket(&key, TicketScope::Details)
            .map_err(usage)?;
        let mut out = Self::facts_of(&key, &ticket);
        out.push_str("\ncomments:\n");
        for comment in &ticket.comments {
            let line = format!(
                "  {}: {}\n",
                comment.author.display_name,
                comment.text().trim()
            );
            out.push_str(&line);
        }
        Ok(out)
    }
}
