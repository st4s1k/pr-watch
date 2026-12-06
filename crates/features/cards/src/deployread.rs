use prw_core::branches::Branches;
use prw_core::check::Round;
use prw_core::config::Settings;
use prw_core::log;
use prw_core::prreads::PrReads;

use crate::card::Card;
use crate::deploys::{Deploys, Shown};
use crate::merged;

pub struct DeployRead;

impl DeployRead {
    pub fn run(round: &mut Round, reads: Option<&dyn PrReads>, branches: Option<&dyn Branches>) {
        let (Some(reads), Some(branches)) = (reads, branches) else {
            return;
        };
        let settings = Settings::of(round.state_dir);
        let cards = match Card::all_in(round.conn, round.registry, round.state_dir) {
            Ok(cards) => cards,
            Err(why) => {
                log::action(&format!("deploys: {}", why.line));
                return;
            }
        };
        let keep = settings.merged_keep();
        let shown: Vec<Shown> = merged::shown(&cards, round.now, keep)
            .into_iter()
            .filter(|card| card.pic.mine)
            .filter_map(|card| {
                let name = card.repo.parse().ok()?;
                Some(Shown {
                    key: card.key.clone(),
                    repo: settings.repo(&name)?,
                    merge: card
                        .pic
                        .merge_commit
                        .as_ref()
                        .map(|sha| sha.to_string())
                        .unwrap_or_default(),
                })
            })
            .collect();
        let mut deploys = Deploys::of(round.conn);
        let envs = |name: &prw_core::reponame::RepoName| settings.environments(name);
        deploys.refresh(&shown, &envs, reads, branches);
        if let Err(why) = deploys.keep(round.conn, round.now) {
            log::action(&format!("deploys: {}", why.line));
        }
    }
}
