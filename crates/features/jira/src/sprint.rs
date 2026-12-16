use prw_core::jira::ticket::Sprint;
use prw_core::jira::Fail;
use prw_core::ticketboard::TicketBoard;
use prw_types::failure::{refused, Reply};
use prw_types::TicketKey;

use crate::{failure, Word};

pub enum SprintError {
    Refused(String),
    Board(Fail),
}

pub struct SprintMove<'a> {
    pub key: &'a str,
    pub sprint: &'a str,
}

impl SprintMove<'_> {
    pub(crate) fn run(self, word: &Word) -> Reply {
        let board = word.open_board()?;
        let key: TicketKey = self.key.parse()?;
        let (id, name) =
            Self::resolve(board, key.project(), self.sprint).map_err(|err| match err {
                SprintError::Refused(why) => {
                    refused(format!("{} sprint not set: {why}.", self.key))
                }
                SprintError::Board(fail) => failure(fail),
            })?;
        board.set_sprint(&key, id).map_err(failure)?;
        Ok(format!("{} sprint: {name}\n", self.key))
    }

    pub fn resolve(
        board: &dyn TicketBoard,
        project: &str,
        wanted: &str,
    ) -> Result<(i64, String), SprintError> {
        let wanted = wanted.trim();
        if wanted.is_empty() {
            return Err(SprintError::Refused("sprint name or id is empty".into()));
        }
        if let Ok(id) = wanted.parse::<i64>() {
            return Ok((id, id.to_string()));
        }
        let sprints = board.project_sprints(project).map_err(SprintError::Board)?;
        let usable: Vec<&Sprint> = sprints.iter().filter(|one| one.id.is_some()).collect();
        if wanted.eq_ignore_ascii_case("active") {
            let active: Vec<&Sprint> = usable
                .into_iter()
                .filter(|one| one.state.eq_ignore_ascii_case("active"))
                .collect();
            return match active.as_slice() {
                [one] => Ok((one.id.unwrap_or_default(), one.name.clone())),
                [] => Err(SprintError::Refused(format!(
                    "{project} has no active sprint"
                ))),
                many => Err(SprintError::Refused(format!(
                    "{project} has {} active sprints: {}. Pass the sprint name or id",
                    many.len(),
                    Self::describe(many)
                ))),
            };
        }
        let matched: Vec<&Sprint> = usable
            .iter()
            .copied()
            .filter(|one| one.name.eq_ignore_ascii_case(wanted))
            .collect();
        match matched.as_slice() {
            [one] => Ok((one.id.unwrap_or_default(), one.name.clone())),
            [] => {
                let tail = if usable.is_empty() {
                    String::new()
                } else {
                    format!(". Available: {}", Self::describe(&usable))
                };
                Err(SprintError::Refused(format!(
                    "no sprint named '{wanted}' in {project}{tail}"
                )))
            }
            many => Err(SprintError::Refused(format!(
                "{project} has {} sprints named '{wanted}': {}. Pass the sprint id",
                many.len(),
                Self::describe(many)
            ))),
        }
    }

    fn describe(sprints: &[&Sprint]) -> String {
        sprints
            .iter()
            .filter_map(|one| one.id.map(|id| format!("{} ({id})", one.name)))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

#[cfg(test)]
#[path = "tests/sprint.rs"]
mod tests;
