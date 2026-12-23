use prw_answers::myprs::MyPrs;
use prw_answers::queue::QueueAnswer;
use prw_chat::card::Card;
use prw_chat::members::Members;
use prw_core::log::ACTIONS;
use prw_core::session::Tool;
use prw_reads::cardparts::CardParts;
use prw_reads::github::GitHubRead;
use prw_reads::jira::JiraRead;
use prw_sessions::owner::Owner;
use prw_store::registry::Registry;
use prw_store::store::Store;
use prw_types::clock;
use prw_types::failure::{usage, Failure};
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;

use crate::cards::CardRoutes;
use crate::checker::Checker;
use crate::parts::BackendParts;

pub struct CardSources<'a> {
    state_dir: &'a StateDir,
    parts: &'a dyn BackendParts,
    registry: Option<&'a Registry>,
}

impl<'a> CardSources<'a> {
    pub fn of(state_dir: &'a StateDir, parts: &'a dyn BackendParts) -> Self {
        Self {
            state_dir,
            parts,
            registry: None,
        }
    }

    #[must_use]
    pub fn with_registry(mut self, registry: &'a Registry) -> Self {
        self.registry = Some(registry);
        self
    }

    fn read_status(&self, conn: &prw_store::store::Db) -> Result<prw_cards::PageState, Failure> {
        let owned;
        let reg = if let Some(reg) = self.registry {
            reg
        } else {
            owned = Checker::default_registry();
            &owned
        };
        CardRoutes::read_state_without_window(self.state_dir, conn, reg, self.parts)
            .map_err(|why| usage(why.to_string()))
    }
}

impl CardParts for CardSources<'_> {
    fn ticket(&self, key: &str) -> Result<String, Failure> {
        JiraRead {
            state_dir: self.state_dir,
            board: self.parts.board(),
        }
        .facts(key)
    }

    fn pr(&self, pr: &PrKey) -> Result<String, Failure> {
        GitHubRead {
            state_dir: self.state_dir,
            name: pr.repo(),
            reads: self.parts.host_or(),
            branches: self.parts.host_or(),
            git: self.parts.git_or(),
            tool: Tool::TicketWorkflow,
        }
        .facts(&pr.number().to_string())
    }

    fn my_prs(&self) -> Result<MyPrs, Failure> {
        let conn = Store::open_read(&self.state_dir.db()).map_err(|why| usage(why.to_string()))?;
        let state = self.read_status(&conn)?;
        Ok(CardRoutes::my_prs_from(
            self.state_dir,
            &conn,
            self.parts.board(),
            &state.header,
            &state.repos,
            &state.my_prs,
            clock::now(),
        ))
    }

    fn queue(&self) -> Result<QueueAnswer, Failure> {
        let conn = Store::open_read(&self.state_dir.db()).map_err(|why| usage(why.to_string()))?;
        let state = self.read_status(&conn)?;
        Ok(prw_cards::reviewqueue::ReviewQueue::window_for(
            &state.header,
            &state.repos,
            &state.my_prs,
            clock::now(),
            cfg!(feature = "plus"),
        ))
    }

    fn sessions(&self, keys: &[String], prs: &[String]) -> Result<Vec<String>, Failure> {
        let conn = Store::open_read(&self.state_dir.db()).map_err(|why| usage(why.to_string()))?;
        let card = Card {
            keys: keys.to_vec(),
            prs: prs.to_vec(),
            ids: Vec::new(),
        };
        let git = self.parts.git();
        let holder = keys.iter().find_map(|key| {
            let ticket: Option<prw_types::TicketKey> = key.parse().ok();
            Owner::of(key, ticket.as_ref(), "", git)
                .holder(&conn, self.state_dir)
                .unwrap_or(None)
        });
        Ok(Members::with_yours(&conn, &card)?.states_holding(holder.as_ref()))
    }

    fn actions(&self) -> Vec<String> {
        std::fs::read_to_string(self.state_dir.log(ACTIONS))
            .map(|text| text.lines().map(String::from).collect())
            .unwrap_or_default()
    }
}

#[cfg(test)]
#[path = "tests/cardsources.rs"]
mod tests;
