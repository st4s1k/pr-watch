use prw_core::githost::GitHost;
use prw_core::log;
use prw_pr::engine::Ctx;
use prw_store::check::Round;

use crate::ask::Ask;
use crate::checks::Checks;
use crate::merge::Merge;
use crate::parts::MergeParts;

pub struct Act<'a> {
    pub parts: Option<MergeParts<'a>>,
}

impl Act<'_> {
    pub fn run(&self, round: &mut Round) {
        let Some(parts) = self.parts else {
            return;
        };
        let unread = round.unread();
        let merge = Merge::of(parts.host).with_cut(round.cut_prs);
        let cut_prs = round.cut_prs;
        let ctx = &mut Ctx::of(round);
        let checks = Checks::of(parts.host);
        let asked = Ask::run(ctx, parts.host, |pr| {
            !cut_prs.contains(pr) && !unread.iter().any(|repo| repo == pr.repo())
        });
        log::part_ran("merge", "reviewers", asked);
        log::part_ran("merge", "re-runs", checks.rerun(ctx));
        log::part_ran("merge", "check sessions", Checks::sessions(ctx, &parts));
        let mut left_behind = Vec::new();
        let merged = merge.run(ctx, &unread).map(|left| left_behind = left);
        log::part_ran("merge", "merges", merged);
        round.left_behind = left_behind;
    }

    pub fn base(round: &mut Round, host: Option<&dyn GitHost>) {
        if let Some(host) = host {
            Checks::of(host).main(round);
        }
    }
}

#[cfg(test)]
#[path = "tests/act.rs"]
mod tests;
