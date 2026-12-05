use prw_chat::card::Card;
use prw_chat::members::Members;
use prw_core::branches::Branches;
use prw_core::git::Git;
use prw_core::gitcli::GitCli;
use prw_core::github::Github;
use prw_core::jira::Jira;
use prw_core::jirarest::JiraRest;
use prw_core::log::ACTIONS;
use prw_core::prreads::PrReads;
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
        let jira = Jira::open(self.state_dir);
        JiraRead {
            state_dir: self.state_dir,
            jira: jira.as_ref().map(|jira| jira as &dyn JiraRest),
        }
        .facts(key)
    }

    fn pr(&self, repo: &str, number: &str) -> Result<String, Failure> {
        let github = Github::find().map_err(|why| why.to_string());
        let git = GitCli::find().map_err(|why| why.to_string());
        GitHubRead {
            state_dir: self.state_dir,
            name: repo,
            reads: github
                .as_ref()
                .map(|gh| gh as &dyn PrReads)
                .map_err(String::as_str),
            branches: github
                .as_ref()
                .map(|gh| gh as &dyn Branches)
                .map_err(String::as_str),
            git: git
                .as_ref()
                .map(|git| git as &dyn Git)
                .map_err(String::as_str),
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
        let git = GitCli::find().ok();
        let git = git.as_ref().map(|git| git as &dyn Git);
        let holder = keys
            .iter()
            .find_map(|key| Owner::of(key, key, "", git).holder(&conn, self.state_dir));
        Ok(Members::with_yours(&conn, &card).states_holding(holder.as_ref()))
    }

    fn actions(&self) -> Vec<String> {
        std::fs::read_to_string(self.state_dir.log(ACTIONS))
            .map(|text| text.lines().map(String::from).collect())
            .unwrap_or_default()
    }
}
