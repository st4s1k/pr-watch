use prw_chat::card::Card;
use prw_chat::members::Members;
use prw_core::log::ACTIONS;
use prw_core::session::Tool;
use prw_reads::cardparts::CardParts;
use prw_reads::github::GitHubRead;
use prw_reads::jira::JiraRead;
use prw_sessions::owner::Owner;
use prw_store::store;
use prw_types::failure::{usage, Failure};
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::parts::ServeParts;
use crate::quit::Serve;

pub struct CardSources<'a> {
    state_dir: &'a StateDir,
    parts: &'a dyn ServeParts,
}

impl<'a> CardSources<'a> {
    pub fn of(state_dir: &'a StateDir, parts: &'a dyn ServeParts) -> Self {
        Self { state_dir, parts }
    }

    fn own(&self, path: &str) -> Result<Value, Failure> {
        let body = Serve::of(self.state_dir).read(path)?;
        serde_json::from_str(&body).map_err(|why| usage(format!("{path} answered no JSON ({why})")))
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

    fn my_prs(&self) -> Result<Value, Failure> {
        self.own("/api/my-prs")
    }

    fn queue(&self) -> Result<Value, Failure> {
        self.own("/api/queue")
    }

    fn sessions(&self, keys: &[String], prs: &[String]) -> Result<Vec<String>, Failure> {
        let conn = store::open(&self.state_dir.db()).map_err(|why| usage(why.to_string()))?;
        let card = Card {
            keys: keys.to_vec(),
            prs: prs.to_vec(),
            ids: Vec::new(),
        };
        let git = self.parts.git();
        let holder = keys.iter().find_map(|key| {
            let ticket: Option<prw_types::TicketKey> = key.parse().ok();
            Owner::of(key, ticket.as_ref(), "", git).holder(&conn, self.state_dir)
        });
        Ok(Members::with_yours(&conn, &card).states_holding(holder.as_ref()))
    }

    fn actions(&self) -> Vec<String> {
        std::fs::read_to_string(self.state_dir.log(ACTIONS))
            .map(|text| text.lines().map(String::from).collect())
            .unwrap_or_default()
    }
}
