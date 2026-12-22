use prw_core::cli::provider::Provider;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::sessions::Sessions;
use prw_core::ticketboard::signedout::SignedOut;
use prw_core::ticketboard::TicketBoard;
use prw_sessions::launch::Launcher;
use prw_types::statedir::StateDir;

use crate::closes::Close;
use crate::endpass::EndPass;
use crate::mine::PrivateReview;
use crate::press::Press;
use crate::readback::ReadBack;
use crate::session::SessionWords;
use crate::shortpost::ShortPost;
use crate::start::Start;

#[derive(Clone)]
pub struct ReviewParts<'a> {
    pub state_dir: &'a StateDir,
    pub host: Option<&'a dyn GitHost>,
    pub git: Option<&'a dyn Git>,
    pub board: Result<&'a dyn TicketBoard, SignedOut>,
    pub sessions: &'a dyn Sessions,
    pub programs: &'a dyn Programs,
    pub claude: &'a dyn Provider,
    pub notifier: &'a dyn Notifier,
    pub resolve_login: bool,
    pub include_mine: bool,
}

impl<'a> ReviewParts<'a> {
    pub(crate) fn account(&self) -> Option<&'a dyn GitHost> {
        self.resolve_login.then_some(self.host).flatten()
    }

    pub(crate) fn close(&self) -> Close<'a> {
        Close::of(self.state_dir, self.sessions, self.programs)
    }

    pub(crate) fn launcher(&self) -> Launcher<'a> {
        Launcher::of(
            self.state_dir,
            self.sessions,
            self.programs,
            self.claude,
            self.notifier,
        )
    }

    pub fn start(&self) -> Start<'a> {
        Start::of(self.clone())
    }

    pub fn press(&self) -> Press<'a> {
        Press::of(self.clone())
    }

    pub fn session_words<'c>(&self, host: &'c dyn GitHost, close: &'c Close<'c>) -> SessionWords<'c>
    where
        'a: 'c,
    {
        SessionWords {
            parts: self.clone(),
            host,
            close,
        }
    }

    pub fn end_pass<'c>(&self, host: &'c dyn GitHost, close: &'c Close<'c>) -> EndPass<'c>
    where
        'a: 'c,
    {
        EndPass {
            parts: self.clone(),
            host,
            close,
        }
    }

    pub fn private<'c>(&self, close: &'c Close<'c>) -> PrivateReview<'c>
    where
        'a: 'c,
    {
        PrivateReview {
            parts: self.clone(),
            close,
        }
    }

    pub fn short_post<'c>(&self, close: &'c Close<'c>) -> ShortPost<'c>
    where
        'a: 'c,
    {
        ShortPost {
            state_dir: self.state_dir,
            host: self.host,
            pause: &ReadBack::sleep,
            close,
        }
    }
}
