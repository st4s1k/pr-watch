use prw_core::account::Account;
use prw_core::branches::Branches;
use prw_core::cli::provider::Provider;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::prwrites::PrWrites;
use prw_core::sessions::Sessions;
use prw_core::ticketboard::TicketBoard;
use prw_push::checkout::Checkout;
use prw_push::post::Post;
use prw_push::push::Push;
use prw_types::statedir::StateDir;

#[derive(Clone, Copy)]
pub struct Fixes<'a> {
    pub state_dir: &'a StateDir,
    pub git: &'a dyn Git,
    pub reads: &'a dyn GitHost,
    pub writes: &'a dyn PrWrites,
    pub branches: &'a dyn Branches,
    pub account: Option<&'a dyn Account>,
    pub sessions: &'a dyn Sessions,
    pub programs: &'a dyn Programs,
    pub claude: &'a dyn Provider,
    pub notifier: &'a dyn Notifier,
    pub jira: Option<&'a dyn TicketBoard>,
}

impl<'a> Fixes<'a> {
    pub(crate) fn post(&self) -> Post<'a> {
        Post::of(self.writes, self.reads).with_account(self.account)
    }

    pub(crate) fn push(&self) -> Push<'a> {
        Push::of(
            self.git,
            self.writes,
            self.reads,
            self.branches,
            self.sessions,
            self.programs,
            self.jira,
        )
        .with_account(self.account)
    }

    pub(crate) fn checkout(&self) -> Checkout<'a> {
        Checkout::of(self.state_dir, self.git, self.branches)
    }
}
