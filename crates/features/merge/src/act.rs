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
        let ctx = &mut Ctx::of(round);
        let checks = Checks::of(parts.host);
        let done = Ask::run(ctx, parts.host)
            .and_then(|()| checks.rerun(ctx))
            .and_then(|()| Checks::sessions(ctx, &parts))
            .and_then(|()| Merge::of(parts.host).run(ctx, &unread));
        if let Err(why) = done {
            log::action(&format!("merge: {}", why.line));
        }
    }

    pub fn base(round: &mut Round, host: Option<&dyn GitHost>) {
        if let Some(host) = host {
            Checks::of(host).main(round);
        }
    }
}
