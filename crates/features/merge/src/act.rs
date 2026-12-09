use prw_core::cli::provider::Provider;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::log;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::sessions::Sessions;
use prw_core::ticketboard::TicketBoard;
use prw_pr::engine::Ctx;
use prw_store::check::Round;

use crate::ask::Ask;
use crate::checks::{CheckParts, Checks};
use crate::merge::Merge;

pub struct Act<'a> {
    pub reads: Option<&'a dyn GitHost>,
    pub writes: Option<&'a dyn GitHost>,
    pub branches: Option<&'a dyn GitHost>,
    pub account: Option<&'a dyn GitHost>,
    pub git: Option<&'a dyn Git>,
    pub sessions: &'a dyn Sessions,
    pub programs: &'a dyn Programs,
    pub claude: &'a dyn Provider,
    pub notifier: &'a dyn Notifier,
    pub jira: Option<&'a dyn TicketBoard>,
}

impl Act<'_> {
    pub fn run(&self, round: &mut Round) {
        let (Some(reads), Some(writes), Some(account)) = (self.reads, self.writes, self.account)
        else {
            return;
        };
        let unread = round.unread();
        let ctx = &mut Ctx::of(round);
        let checks = Checks::of(reads, writes);
        let parts = CheckParts {
            git: self.git,
            branches: self.branches,
            sessions: self.sessions,
            programs: self.programs,
            claude: self.claude,
            notifier: self.notifier,
            jira: self.jira,
        };
        let done = Ask::run(ctx, writes, reads, Some(account))
            .and_then(|()| checks.rerun(ctx))
            .and_then(|()| Checks::sessions(ctx, &parts))
            .and_then(|()| Merge::of(writes, account).run(ctx, &unread));
        if let Err(why) = done {
            log::action(&format!("merge: {}", why.line));
        }
    }

    pub fn base(round: &mut Round, reads: Option<&dyn GitHost>, writes: Option<&dyn GitHost>) {
        if let (Some(reads), Some(writes)) = (reads, writes) {
            Checks::of(reads, writes).main(round);
        }
    }
}
