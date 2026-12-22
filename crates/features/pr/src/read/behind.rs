use std::collections::HashMap;

use crate::compare::KeptCompare;
use crate::picture::Picture;
use crate::rules::behind::BehindRule;
use crate::Error;
use prw_core::githost::remotepr::RemotePr;
use prw_core::githost::Keyed;
use prw_core::log;
use prw_types::commitsha::CommitSha;
use prw_types::prkey::PrNumber;

use super::ask::Ask;

pub(super) struct Behind<'a> {
    pictures: Vec<Picture>,
    kept: Option<&'a HashMap<String, KeptCompare>>,
}

impl<'a> Behind<'a> {
    pub fn of(pictures: Vec<Picture>) -> Behind<'a> {
        Behind {
            pictures,
            kept: None,
        }
    }

    #[must_use]
    pub fn with_kept(mut self, kept: &'a HashMap<String, KeptCompare>) -> Self {
        self.kept = Some(kept);
        self
    }

    pub fn ran(pull: &RemotePr) -> Vec<String> {
        pull.contexts()
            .iter()
            .map(|context| context.name().trim())
            .filter(|name| !name.is_empty())
            .map(String::from)
            .collect()
    }

    pub fn fill_missing(&mut self, ran: &[Option<Vec<String>>]) {
        BehindRule::fill_missing(&mut self.pictures, ran);
    }

    fn sibling_tip(&self, above: &Picture) -> Option<(CommitSha, PrNumber)> {
        BehindRule::sibling_tip(&self.pictures, above)
    }

    pub fn fill_tips(&mut self, main_tip: Option<(&str, &CommitSha)>, ask: &mut Ask<'_>) {
        let _part = tracing::info_span!(
            target: "spans",
            "check.part",
            step = "github",
            part = "base_tips"
        )
        .entered();
        let siblings: Vec<Option<(CommitSha, PrNumber)>> = self
            .pictures
            .iter()
            .map(|pic| self.sibling_tip(pic))
            .collect();
        for (pic, sibling) in self.pictures.iter_mut().zip(&siblings) {
            pic.base_pr = sibling
                .as_ref()
                .map_or(PrNumber::default(), |(_, number)| *number);
        }
        let tips = self.base_tips(&siblings, main_tip, ask);
        let (plans, tip_logs) =
            BehindRule::plan_compares(&mut self.pictures, siblings, main_tip, &tips, self.kept);
        for line in tip_logs {
            log::action(&line);
        }
        if ask.expired() {
            for plan in &plans {
                plan.keep_before(&mut self.pictures[plan.index]);
            }
            return;
        }
        let items: Vec<_> = plans
            .iter()
            .map(|plan| (plan.key.clone(), (plan.base.clone(), plan.head.clone())))
            .collect();
        let compared = ask.timed_bounded(items.len(), &items, |host, repo, (base, head), left| {
            host.behind(repo, base.as_str(), head, left)
        });
        for line in BehindRule::apply_compared(&mut self.pictures, &plans, &compared) {
            log::action(&line);
        }
    }

    fn base_tips(
        &self,
        siblings: &[Option<(CommitSha, PrNumber)>],
        main_tip: Option<(&str, &CommitSha)>,
        ask: &mut Ask<'_>,
    ) -> Result<Vec<Keyed<String, CommitSha>>, Error> {
        let names = BehindRule::missing_base_names(&self.pictures, siblings, main_tip);
        if names.is_empty() || ask.expired() {
            return Ok(Vec::new());
        }
        let name = format!("{} base", names.join(", "));
        ask.timed(name, "base", |host, repo, left| {
            host.branch_tips(repo, &names, left)
        })
    }

    pub fn into_pictures(self) -> Vec<Picture> {
        self.pictures
    }
}

#[cfg(test)]
#[path = "tests/behind.rs"]
mod tests;

#[cfg(test)]
#[path = "tests/kept.rs"]
mod kept_tests;
