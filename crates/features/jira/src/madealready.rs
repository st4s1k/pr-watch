use prw_core::jira::Fail;
use prw_core::ticketboard::TicketBoard;
use prw_types::TicketKey;

pub struct MadeAlready<'a> {
    board: &'a dyn TicketBoard,
}

impl<'a> MadeAlready<'a> {
    pub fn new(board: &'a dyn TicketBoard) -> Self {
        MadeAlready { board }
    }

    pub fn find(
        &self,
        project: &str,
        parent: Option<&TicketKey>,
        summary: &str,
    ) -> Result<Option<TicketKey>, Fail> {
        let found = self.board.recent_created(project, parent.cloned())?;
        Ok(found
            .into_iter()
            .find(|one| {
                one.summary == summary
                    && parent
                        .is_none_or(|key| one.parent.as_ref().is_none_or(|got| &got.key == key))
            })
            .map(|one| one.key))
    }
}

#[cfg(test)]
#[path = "tests/madealready.rs"]
mod tests;
