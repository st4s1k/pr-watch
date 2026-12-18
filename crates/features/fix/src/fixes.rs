use prw_core::cli::provider::Provider;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::sessions::Sessions;
use prw_core::ticketboard::TicketBoard;
use prw_push::checkout::Checkout;
use prw_push::post::Post;
use prw_push::push::Push;
use prw_push::PushParts;
use prw_types::statedir::StateDir;

#[derive(Clone, Copy)]
pub struct Fixes<'a> {
    pub state_dir: &'a StateDir,
    pub git: &'a dyn Git,
    pub reads: &'a dyn GitHost,
    pub writes: &'a dyn GitHost,
    pub branches: &'a dyn GitHost,
    pub account: Option<&'a dyn GitHost>,
    pub sessions: &'a dyn Sessions,
    pub programs: &'a dyn Programs,
    pub claude: &'a dyn Provider,
    pub notifier: &'a dyn Notifier,
    pub jira: Option<&'a dyn TicketBoard>,
}

impl<'a> Fixes<'a> {
    pub fn post(&self) -> Post<'a> {
        Post::of(self.writes).with_resolve_login(self.account.is_some())
    }

    pub(crate) fn push(&self) -> Push<'a> {
        PushParts {
            git: self.git,
            host: self.writes,
            sessions: self.sessions,
            programs: self.programs,
            resolve_login: self.account.is_some(),
        }
        .push()
    }

    pub(crate) fn checkout(&self) -> Checkout<'a> {
        Checkout::of(self.state_dir, self.git, self.branches)
    }
}
