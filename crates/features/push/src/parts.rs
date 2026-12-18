use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::programs::Programs;
use prw_core::sessions::Sessions;
use prw_store::checkouts::Checkouts;
use prw_types::statedir::StateDir;

use crate::fixes::Stage;
use crate::post::Post;
use crate::push::Push;
use crate::settleword::SessionsHear;

#[derive(Clone, Copy)]
pub struct PushParts<'a> {
    pub git: &'a dyn Git,
    pub host: &'a dyn GitHost,
    pub sessions: &'a dyn Sessions,
    pub programs: &'a dyn Programs,
    pub resolve_login: bool,
}

impl<'a> PushParts<'a> {
    pub(crate) fn account(&self) -> Option<&'a dyn GitHost> {
        self.resolve_login.then_some(self.host)
    }

    pub fn post(&self) -> Post<'a> {
        Post::of(self.host).with_resolve_login(self.resolve_login)
    }

    pub fn push(&self) -> Push<'a> {
        Push { parts: *self }
    }

    pub fn stage(&self) -> Stage<'a> {
        Stage { parts: *self }
    }

    pub(crate) fn hears(&self, state_dir: &'a StateDir) -> SessionsHear<'a> {
        SessionsHear {
            state_dir,
            parts: *self,
        }
    }

    pub(crate) fn checkouts(&self, state_dir: &'a StateDir) -> Checkouts<'a> {
        Checkouts::new(state_dir, self.git, self.host)
    }
}
