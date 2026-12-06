use prw_core::account::Account;
use prw_core::branches::Branches;
use prw_core::check::Round;
use prw_core::claudelink::ClaudeLink;
use prw_core::git::Git;
use prw_core::log;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::prreads::PrReads;
use prw_core::prwrites::PrWrites;
use prw_core::sessions::Sessions;
use prw_core::ticketboard::TicketBoard;
use prw_pr::engine::Ctx;

use crate::ask::Ask;
use crate::checks::{CheckParts, Checks};
use crate::merge::Merge;

pub struct Act<'a> {
    pub reads: Option<&'a dyn PrReads>,
    pub writes: Option<&'a dyn PrWrites>,
    pub branches: Option<&'a dyn Branches>,
    pub account: Option<&'a dyn Account>,
    pub git: Option<&'a dyn Git>,
    pub sessions: &'a dyn Sessions,
    pub programs: &'a dyn Programs,
    pub claude: &'a dyn ClaudeLink,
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

    pub fn base(round: &mut Round, reads: Option<&dyn PrReads>, writes: Option<&dyn PrWrites>) {
        if let (Some(reads), Some(writes)) = (reads, writes) {
            Checks::of(reads, writes).main(round);
        }
    }
}
