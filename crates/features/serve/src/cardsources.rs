use prw_chat::card::Card;
use prw_chat::members::Members;
use prw_core::log::ACTIONS;
use prw_core::statedir::StateDir;
use prw_core::store;
use prw_core::wire::{usage, Failure};
use prw_reads::cardparts::CardParts;
use prw_reads::github::GitHubRead;
use prw_reads::jira::JiraRead;
use prw_sessions::owner::Owner;
use serde_json::Value;

use crate::quit::Serve;

pub struct CardSources<'a> {
    state_dir: &'a StateDir,
}

impl<'a> CardSources<'a> {
    pub fn of(state_dir: &'a StateDir) -> Self {
        Self { state_dir }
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
        }
        .facts(key)
    }

    fn pr(&self, repo: &str, number: &str) -> Result<String, Failure> {
        GitHubRead {
            state_dir: self.state_dir,
            name: repo,
        }
        .facts(number)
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
        let holder = keys
            .iter()
            .find_map(|key| Owner::of(key, key, "").holder(&conn, self.state_dir));
        Ok(Members::with_yours(&conn, &card).states_holding(holder.as_ref()))
    }

    fn actions(&self) -> Vec<String> {
        std::fs::read_to_string(self.state_dir.log(ACTIONS))
            .map(|text| text.lines().map(String::from).collect())
            .unwrap_or_default()
    }
}
